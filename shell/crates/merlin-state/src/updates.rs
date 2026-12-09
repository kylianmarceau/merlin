//! Merlin's releases are GitHub Releases tagged "v0.2.0-beta.13"
//! (`lib/updates.ts`). These compare versions and pick the newest release a
//! channel offers. Pure: no network, no browser state.

use std::cmp::Ordering;

use serde::Deserialize;

const RELEASES: &str = "https://github.com/kylianmarceau/merlin/releases";

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Asset {
    pub name: String,
    pub state: String,
    pub browser_download_url: String,
}

/// A release as GitHub's API lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    pub prerelease: bool,
    pub draft: bool,
    #[serde(default)]
    pub assets: Option<Vec<Asset>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Beta,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    pub tag: String,
    pub version: String,
    pub url: String,
    pub name: String,
    /// Whether the release carries the arm64 disk image and its checksum,
    /// so it can install itself.
    pub installable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Number(u64),
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Version {
    core: [u64; 3],
    pre: Vec<Part>,
}

fn parse(text: &str) -> Option<Version> {
    let text = text.strip_prefix('v').unwrap_or(text);
    let (core, pre) = match text.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (text, None),
    };
    let mut numbers = core.split('.');
    let mut next = || -> Option<u64> {
        let part = numbers.next()?;
        (!part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())).then(|| part.parse().ok()).flatten()
    };
    let core = [next()?, next()?, next()?];
    if numbers.next().is_some() {
        return None;
    }
    let pre = match pre {
        None => Vec::new(),
        Some(pre) => {
            let mut parts = Vec::new();
            for part in pre.split('.') {
                if part.is_empty() || !part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                    return None;
                }
                parts.push(if part.bytes().all(|b| b.is_ascii_digit()) {
                    Part::Number(part.parse().ok()?)
                } else {
                    Part::Text(part.to_owned())
                });
            }
            parts
        }
    };
    Some(Version { core, pre })
}

/// Semantic-version order. Text that isn't a version compares equal.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let (Some(x), Some(y)) = (parse(a), parse(b)) else { return Ordering::Equal };
    x.core.cmp(&y.core).then_with(|| {
        // A release outranks its pre-releases: 1.0.0 > 1.0.0-beta.2.
        if x.pre.is_empty() || y.pre.is_empty() {
            return y.pre.len().cmp(&x.pre.len());
        }
        for i in 0..x.pre.len().max(y.pre.len()) {
            let order = match (x.pre.get(i), y.pre.get(i)) {
                (None, _) => Ordering::Less,
                (_, None) => Ordering::Greater,
                (Some(Part::Number(p)), Some(Part::Number(q))) => p.cmp(q),
                (Some(Part::Number(_)), Some(Part::Text(_))) => Ordering::Less,
                (Some(Part::Text(_)), Some(Part::Number(_))) => Ordering::Greater,
                (Some(Part::Text(p)), Some(Part::Text(q))) => p.cmp(q),
            };
            if order != Ordering::Equal {
                return order;
            }
        }
        Ordering::Equal
    })
}

pub fn is_prerelease(version: &str) -> bool {
    parse(version).is_some_and(|v| !v.pre.is_empty())
}

/// "Automatic" is Beta while the running build is a pre-release. `None` is
/// the automatic choice.
pub fn effective_channel(choice: Option<Channel>, current: Option<&str>) -> Channel {
    choice.unwrap_or(if current.is_some_and(is_prerelease) { Channel::Beta } else { Channel::Stable })
}

/// The newest release the channel offers that is newer than `current`, or
/// `None`. Stable ignores pre-releases; switching to it never offers an
/// older version than the one running.
pub fn newest_update(releases: &[Release], current: &str, channel: Channel) -> Option<Update> {
    let best = releases
        .iter()
        .filter(|r| !r.draft && parse(&r.tag_name).is_some())
        .filter(|r| channel == Channel::Beta || !(r.prerelease || is_prerelease(&r.tag_name)))
        .filter(|r| compare_versions(&r.tag_name, current) == Ordering::Greater)
        .reduce(|best, r| if compare_versions(&r.tag_name, &best.tag_name) == Ordering::Greater { r } else { best })?;
    let tag = best.tag_name.clone();
    let version = tag.strip_prefix('v').unwrap_or(&tag).to_owned();
    let image = format!("Merlin-{version}-arm64.dmg");
    let assets = best.assets.as_deref().unwrap_or_default();
    let installable = [image.clone(), format!("{image}.sha256")].iter().all(|name| {
        assets.iter().any(|asset| {
            asset.name == *name
                && asset.state == "uploaded"
                && asset.browser_download_url == format!("{RELEASES}/download/{tag}/{name}")
        })
    });
    Some(Update {
        url: format!("{RELEASES}/tag/{tag}"),
        name: best.name.clone().filter(|name| !name.is_empty()).unwrap_or_else(|| format!("Merlin {version}")),
        tag,
        version,
        installable,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, prerelease: bool, draft: bool) -> Release {
        Release { tag_name: tag.into(), prerelease, draft, ..Default::default() }
    }

    fn auto(tag: &str) -> Release {
        release(tag, tag.contains('-'), false)
    }

    #[test]
    fn versions_order_as_semantic_versions_betas_before_their_release() {
        assert_eq!(compare_versions("0.2.0-beta.13", "0.2.0-beta.9"), Ordering::Greater);
        assert_eq!(compare_versions("0.2.0", "0.2.0-beta.13"), Ordering::Greater);
        assert_eq!(compare_versions("v0.10.0", "0.9.9"), Ordering::Greater);
        assert_eq!(compare_versions("v0.2.0-beta.4", "0.2.0-beta.4"), Ordering::Equal);
    }

    #[test]
    fn a_channel_offers_only_newer_releases_it_includes() {
        let list = vec![auto("v0.2.0-beta.12"), auto("v0.2.0-beta.14"), release("v0.2.0-beta.15", true, true), auto("v0.1.0")];
        let version = |update: Option<Update>| update.map(|u| u.version);
        assert_eq!(version(newest_update(&list, "0.2.0-beta.13", Channel::Beta)).as_deref(), Some("0.2.0-beta.14"));
        assert_eq!(newest_update(&list, "0.2.0-beta.13", Channel::Stable), None);
        let with_stable = [list.clone(), vec![auto("v0.2.0")]].concat();
        assert_eq!(version(newest_update(&with_stable, "0.2.0-beta.13", Channel::Stable)).as_deref(), Some("0.2.0"));
        assert_eq!(newest_update(&list, "0.2.0-beta.14", Channel::Beta), None);
    }

    #[test]
    fn the_automatic_channel_follows_the_running_build() {
        assert_eq!(effective_channel(None, Some("0.2.0-beta.13")), Channel::Beta);
        assert_eq!(effective_channel(None, Some("0.2.0")), Channel::Stable);
        assert_eq!(effective_channel(Some(Channel::Stable), Some("0.2.0-beta.13")), Channel::Stable);
    }

    #[test]
    fn in_app_updates_require_the_arm64_dmg_and_checksum_from_the_selected_release() {
        let tag = "v0.2.0";
        let url = format!("{RELEASES}/download/{tag}");
        let image = "Merlin-0.2.0-arm64.dmg";
        let assets: Vec<Asset> = [image.to_owned(), format!("{image}.sha256")]
            .into_iter()
            .map(|name| Asset { browser_download_url: format!("{url}/{name}"), name, state: "uploaded".into() })
            .collect();
        let find =
            |assets: Option<Vec<Asset>>| newest_update(&[Release { assets, ..auto(tag) }], "0.1.0", Channel::Stable).unwrap();
        assert!(find(Some(assets.clone())).installable);
        assert!(!find(Some(assets[..1].to_vec())).installable);
        assert!(!find(Some(vec![Asset { state: "new".into(), ..assets[0].clone() }, assets[1].clone()])).installable);
        let elsewhere = Asset { browser_download_url: "https://example.org/update.dmg".into(), ..assets[0].clone() };
        assert!(!find(Some(vec![elsewhere, assets[1].clone()])).installable);
        assert_eq!(find(None).url, "https://github.com/kylianmarceau/merlin/releases/tag/v0.2.0");
    }

    #[test]
    fn releases_parse_from_githubs_json() {
        let json = r#"[{"tag_name":"v0.3.0","name":null,"prerelease":false,"draft":false,"assets":[]}]"#;
        let releases: Vec<Release> = serde_json::from_str(json).unwrap();
        assert_eq!(newest_update(&releases, "0.2.0", Channel::Stable).unwrap().name, "Merlin 0.3.0");
    }
}

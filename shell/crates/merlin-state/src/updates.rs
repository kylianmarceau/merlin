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

/// The page of `version`'s release.
pub fn release_page(version: &str) -> String {
    format!("{RELEASES}/tag/v{version}")
}

/// Whether this is the first start of `now` after an update. `last` is the
/// version started before, which Merlin keeps since 0.6.26; without one,
/// whoever had `used` it comes from an older one.
pub fn first_start(last: Option<&str>, now: &str, used: bool) -> bool {
    last.map_or(used, |last| compare_versions(last, now) == Ordering::Less)
}

/// What is said then.
pub fn arrived_text(version: &str) -> String {
    format!("Merlin {version} is here")
}

/// How often automatic checks run while Merlin is open.
pub const CHECK_EVERY_MS: u64 = 8 * 60 * 60 * 1000;

/// Where checking and installing are (`state/updates.ts`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    Current,
    Available,
    Failed,
    Installing,
}

/// Settings › General › Updates, shared by every window. Automatic checks
/// are opt-in; installing always starts from the button.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UpdateState {
    /// The running release, or `None` for a build not packaged as one.
    pub version: Option<String>,
    pub status: Status,
    pub can_install: bool,
    pub update: Option<Update>,
    /// How much of the update being installed is here, in percent.
    pub received: u32,
    /// Milliseconds since the epoch of the last finished check, or 0.
    pub last_check: u64,
    pub error: Option<String>,
    pub install_error: Option<String>,
}

/// What the one button for updates does, or is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Check,
    Checking,
    Install,
    /// It fetches this version.
    Getting(String),
    /// All of it is here: Merlin puts it in place and restarts.
    Restarting,
}

/// What GitHub's answer to the release list says: the update a channel
/// offers, or why the check failed.
pub fn read_releases(status: u16, body: &str, current: &str, channel: Channel) -> Result<Option<Update>, String> {
    if !(200..300).contains(&status) {
        return Err(if status == 404 {
            "No releases are published yet.".to_owned()
        } else {
            format!("GitHub answered {status}.")
        });
    }
    let releases: Vec<Release> = serde_json::from_str(body).map_err(|_| "GitHub's answer couldn't be read.".to_owned())?;
    Ok(newest_update(&releases, current, channel))
}

impl UpdateState {
    pub fn new(version: Option<String>, can_install: bool) -> Self {
        let can_install = version.is_some() && can_install;
        Self { version, can_install, ..Self::default() }
    }

    pub fn busy(&self) -> bool {
        matches!(self.status, Status::Checking | Status::Installing)
    }

    /// Starts a check; false when one can't start (a development build, or
    /// already checking or installing).
    pub fn begin_check(&mut self) -> bool {
        if self.version.is_none() || self.busy() {
            return false;
        }
        self.status = Status::Checking;
        self.update = None;
        self.error = None;
        self.install_error = None;
        true
    }

    pub fn finish_check(&mut self, found: Result<Option<Update>, String>, now: u64) {
        self.last_check = now;
        match found {
            Ok(update) => {
                self.status = if update.is_some() { Status::Available } else { Status::Current };
                self.update = update;
            }
            Err(error) => {
                self.status = Status::Failed;
                self.error = Some(error);
            }
        }
    }

    /// The update the button can install, as (tag, running version).
    pub fn installable(&self) -> Option<(String, String)> {
        let update = self.update.as_ref().filter(|u| u.installable)?;
        (self.status == Status::Available && self.can_install)
            .then(|| (update.tag.clone(), self.version.clone().unwrap_or_default()))
    }

    /// Starts installing; the tag and running version when it can.
    pub fn begin_install(&mut self) -> Option<(String, String)> {
        let target = self.installable()?;
        self.status = Status::Installing;
        self.install_error = None;
        self.received = 0;
        Some(target)
    }

    /// So much of it is here, 0 to 1; false when that says nothing new.
    pub fn install_came(&mut self, share: f64) -> bool {
        let percent = (share.clamp(0.0, 1.0) * 100.0).round() as u32;
        if self.status != Status::Installing || percent <= self.received {
            return false;
        }
        self.received = percent;
        true
    }

    /// What the button for updates is at.
    pub fn step(&self) -> Step {
        match self.status {
            Status::Checking => Step::Checking,
            Status::Installing if self.received >= 100 => Step::Restarting,
            Status::Installing => Step::Getting(self.update.as_ref().map(|update| update.version.clone()).unwrap_or_default()),
            _ if self.installable().is_some() => Step::Install,
            _ => Step::Check,
        }
    }

    pub fn install_failed(&mut self, error: String) {
        self.status = Status::Available;
        self.install_error = Some(error);
    }

    /// A new channel forgets what the old one found.
    pub fn channel_changed(&mut self) {
        if !self.busy() {
            self.status = Status::Idle;
            self.update = None;
            self.error = None;
            self.install_error = None;
        }
    }

    /// An automatic check is due: the last was over eight hours ago.
    pub fn due(&self, now: u64) -> bool {
        now.saturating_sub(self.last_check) > CHECK_EVERY_MS
    }

    /// The row's title.
    pub fn title(&self) -> String {
        match &self.version {
            Some(_) if self.status == Status::Current => "Merlin is up to date".to_owned(),
            Some(version) => format!("Merlin {version}"),
            None => "Merlin".to_owned(),
        }
    }

    /// The row's detail; `when` writes a time as a date and time.
    pub fn detail(&self, when: impl Fn(u64) -> String) -> String {
        if self.version.is_none() {
            return "Development build".to_owned();
        }
        match (self.status, &self.update) {
            (Status::Current, _) if self.last_check > 0 => format!("Checked {}.", when(self.last_check)),
            (Status::Installing, _) => "Preparing the update. Merlin will restart when it’s ready.".to_owned(),
            (Status::Checking, _) => "Looking for a newer version…".to_owned(),
            (Status::Available, Some(update)) => format!("{} is available.", update.name),
            (Status::Current, _) => "Merlin is up to date.".to_owned(),
            (Status::Failed, _) => format!("Couldn’t check: {}", self.error.as_deref().unwrap_or_default()),
            _ if self.last_check > 0 => format!("Last checked {}.", when(self.last_check)),
            _ => "Not checked yet.".to_owned(),
        }
    }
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
    fn only_the_first_start_after_an_update_is_one() {
        assert!(first_start(Some("0.6.25"), "0.6.26", true));
        assert!(first_start(Some("0.6.26-beta.1"), "0.6.26", true));
        assert!(!first_start(Some("0.6.26"), "0.6.26", true));
        assert!(!first_start(Some("0.6.27"), "0.6.26", true), "going back to an older one");
        assert!(first_start(None, "0.6.26", true), "from one that kept no version");
        assert!(!first_start(None, "0.6.26", false), "somebody new");
        assert_eq!(release_page("0.6.26"), "https://github.com/kylianmarceau/merlin/releases/tag/v0.6.26");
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

    fn update(installable: bool) -> Update {
        Update { tag: "v1.1.0".into(), version: "1.1.0".into(), url: String::new(), name: "Merlin 1.1.0".into(), installable }
    }

    #[test]
    fn a_check_reads_github_and_says_what_it_found() {
        let mut state = UpdateState::new(Some("1.0.0".into()), true);
        let when = |ms: u64| format!("at {ms}");
        assert_eq!(state.detail(when), "Not checked yet.");
        assert!(state.begin_check());
        assert!(!state.begin_check(), "one check at a time");
        assert_eq!(state.detail(when), "Looking for a newer version…");
        state.finish_check(Ok(Some(update(true))), 5);
        assert_eq!(state.status, Status::Available);
        assert_eq!(state.detail(when), "Merlin 1.1.0 is available.");
        assert_eq!(state.installable(), Some(("v1.1.0".into(), "1.0.0".into())));
        assert_eq!(state.begin_install(), Some(("v1.1.0".into(), "1.0.0".into())));
        assert!(!state.begin_check(), "no check while installing");
        state.install_failed("No room".into());
        assert_eq!((state.status, state.install_error.as_deref()), (Status::Available, Some("No room")));
        assert!(state.begin_check());
        state.finish_check(Ok(None), 9);
        assert_eq!((state.title(), state.detail(when)), ("Merlin is up to date".into(), "Checked at 9.".into()));
        assert!(state.begin_check());
        state.finish_check(Err("GitHub answered 500.".into()), 12);
        assert_eq!(state.detail(when), "Couldn’t check: GitHub answered 500.");
        state.channel_changed();
        assert_eq!((state.status, state.detail(when)), (Status::Idle, "Last checked at 12.".into()));
    }

    #[test]
    fn a_development_build_neither_checks_nor_installs() {
        let mut state = UpdateState::new(None, true);
        assert!(!state.can_install);
        assert!(!state.begin_check());
        assert_eq!((state.title(), state.detail(|_| String::new())), ("Merlin".into(), "Development build".into()));
        let mut unsigned = UpdateState::new(Some("1.0.0".into()), false);
        unsigned.finish_check(Ok(Some(update(true))), 1);
        assert_eq!(unsigned.installable(), None);
        let mut missing = UpdateState::new(Some("1.0.0".into()), true);
        missing.finish_check(Ok(Some(update(false))), 1);
        assert_eq!(missing.installable(), None);
    }

    #[test]
    fn github_answers_become_updates_or_reasons() {
        let body = r#"[{"tag_name":"v1.1.0","prerelease":false,"draft":false},{"tag_name":"v1.2.0-beta.1","prerelease":true,"draft":false}]"#;
        assert_eq!(read_releases(200, body, "1.0.0", Channel::Stable).unwrap().map(|u| u.tag), Some("v1.1.0".into()));
        assert_eq!(read_releases(200, body, "1.0.0", Channel::Beta).unwrap().map(|u| u.tag), Some("v1.2.0-beta.1".into()));
        assert_eq!(read_releases(200, "[]", "1.0.0", Channel::Stable), Ok(None));
        assert_eq!(read_releases(404, "", "1.0.0", Channel::Stable), Err("No releases are published yet.".into()));
        assert_eq!(read_releases(503, "", "1.0.0", Channel::Stable), Err("GitHub answered 503.".into()));
        assert!(read_releases(200, "<html>", "1.0.0", Channel::Stable).is_err());
        let mut state = UpdateState::new(Some("1.0.0".into()), true);
        state.last_check = 1;
        assert!(state.due(CHECK_EVERY_MS + 2));
        assert!(!state.due(CHECK_EVERY_MS));
    }

    #[test]
    fn the_button_says_each_step_and_fills_only_forwards() {
        let mut state = UpdateState::new(Some("1.0.0".into()), true);
        assert_eq!(state.step(), Step::Check);
        assert!(!state.install_came(0.5), "nothing is being fetched");
        state.begin_check();
        assert_eq!(state.step(), Step::Checking);
        let found =
            Update { tag: "v1.1.0".into(), version: "1.1.0".into(), installable: true, url: String::new(), name: String::new() };
        state.finish_check(Ok(Some(found)), 1);
        assert_eq!(state.step(), Step::Install);
        state.begin_install();
        assert!(state.install_came(0.4) && !state.install_came(0.401) && !state.install_came(0.2));
        assert_eq!((state.step(), state.received), (Step::Getting("1.1.0".into()), 40));
        state.install_came(1.0);
        assert_eq!(state.step(), Step::Restarting);
        state.install_failed("Merlin stayed open.".into());
        assert_eq!(state.step(), Step::Install, "it can be tried again");
        state.begin_install();
        assert_eq!(state.received, 0);
    }
}

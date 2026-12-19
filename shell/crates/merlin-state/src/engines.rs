//! Which engine shows a site (`lib/engines.ts`). Chromium shows everything,
//! except sites whose video Chromium can't play: Merlin's Chromium has no
//! Widevine, so DRM-only services refuse it, and WebKit plays them with
//! FairPlay. A site the person moved by hand keeps that choice.

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// `PageEngine`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageEngine {
    Chromium,
    Webkit,
}

/// Sites the person moved to the other engine, by origin.
pub type SiteEngines = BTreeMap<String, PageEngine>;

/// `EnginePrefs`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnginePrefs {
    pub protected_video_in_webkit: bool,
    pub site_engines: SiteEngines,
}

/// Services that play only DRM-protected video or music. Subdomains count.
pub const PROTECTED_VIDEO_SITES: &[&str] = &[
    "netflix.com",
    "disneyplus.com",
    "max.com",
    "hbomax.com",
    "primevideo.com",
    "hulu.com",
    "tv.apple.com",
    "music.apple.com",
    "open.spotify.com",
    "peacocktv.com",
    "paramountplus.com",
    "crunchyroll.com",
    "hotstar.com",
    "jiohotstar.com",
    "canalplus.com",
    "nowtv.com",
    "showmax.com",
];

/// The page's origin for http and https pages, lowercased.
pub fn site_of(url: &str) -> Option<String> {
    origin(url).map(Cow::into_owned)
}

// Chromium sends canonical origins. Borrow the URL prefix for those
// instead of building three strings for every tab on every update.
fn origin(url: &str) -> Option<Cow<'_, str>> {
    let colon = url.find("://")?;
    let scheme = &url[..colon];
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let rest = &url[colon + 3..];
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.is_empty() {
        return None;
    }
    let raw = &url[..colon + 3 + end];
    if raw.is_ascii() && !raw.bytes().any(|b| b.is_ascii_uppercase() || b == b'@') {
        return Some(Cow::Borrowed(raw));
    }
    // `[^@]*@`: everything up to the first @ is credentials.
    let host = match authority.find('@') {
        Some(at) => &authority[at + 1..],
        None => authority,
    };
    (!host.is_empty()).then(|| Cow::Owned(format!("{}://{}", scheme.to_ascii_lowercase(), host.to_lowercase())))
}

/// The host without "www." and port, for messages: "netflix.com".
pub fn host_label(url: &str) -> String {
    let Some(site) = site_of(url) else { return String::new() };
    let host = site.split_once("://").map_or(site.as_str(), |(_, host)| host);
    let host = strip_port(host);
    host.strip_prefix("www.").unwrap_or(host).to_owned()
}

fn strip_port(host: &str) -> &str {
    match host.rfind(':') {
        Some(colon) if colon + 1 < host.len() && host[colon + 1..].bytes().all(|b| b.is_ascii_digit()) => &host[..colon],
        _ => host,
    }
}

/// A site only WebKit can play.
pub fn protected_video_site(url: &str) -> bool {
    origin(url).is_some_and(|site| protected_origin(&site))
}

fn protected_origin(site: &str) -> bool {
    let Some(host) = site.strip_prefix("https://") else { return false };
    let host = strip_port(host);
    PROTECTED_VIDEO_SITES
        .iter()
        .any(|domain| host == *domain || host.strip_suffix(domain).is_some_and(|rest| rest.ends_with('.')))
}

/// Whether WebKit can show the page at all: web pages only.
pub fn can_use_webkit(url: &str) -> bool {
    site_of(url).is_some()
}

/// The engine that shows `url`.
pub fn engine_for(url: &str, prefs: &EnginePrefs) -> PageEngine {
    engine_for_sites(url, &prefs.site_engines, prefs.protected_video_in_webkit)
}

/// Route a batch of tabs against the same borrowed preference map.
pub fn engine_for_sites(url: &str, sites: &SiteEngines, protected: bool) -> PageEngine {
    if !protected && sites.is_empty() {
        return PageEngine::Chromium;
    }
    let Some(site) = origin(url) else { return PageEngine::Chromium };
    if let Some(chosen) = sites.get(site.as_ref()) {
        return *chosen;
    }
    if protected && protected_origin(&site) { PageEngine::Webkit } else { PageEngine::Chromium }
}

/// Reads saved site choices, dropping anything that isn't one.
pub fn parse_site_engines(text: Option<&str>) -> SiteEngines {
    let Some(text) = text.filter(|t| !t.is_empty()) else { return SiteEngines::new() };
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(text) else {
        return SiteEngines::new();
    };
    map.into_iter()
        .filter_map(|(site, engine)| {
            let engine = match engine.as_str()? {
                "webkit" => PageEngine::Webkit,
                "chromium" => PageEngine::Chromium,
                _ => return None,
            };
            (site_of(&site).as_deref() == Some(site.as_str())).then_some((site, engine))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> EnginePrefs {
        EnginePrefs { protected_video_in_webkit: true, site_engines: SiteEngines::new() }
    }

    #[test]
    fn protected_video_sites_and_their_subdomains_open_in_webkit() {
        for url in [
            "https://www.netflix.com/browse",
            "https://netflix.com/",
            "https://open.spotify.com/track/1",
            "https://www.disneyplus.com/en-gb",
        ] {
            assert_eq!(engine_for(url, &defaults()), PageEngine::Webkit, "{url}");
        }
    }

    #[test]
    fn everything_else_stays_in_chromium() {
        for url in [
            "https://notnetflix.com/",
            "https://netflix.com.evil.example/",
            "https://spotify.com/",
            "http://www.netflix.com/",
            "chrome://settings",
            "about:blank",
            "",
        ] {
            assert_eq!(engine_for(url, &defaults()), PageEngine::Chromium, "{url}");
        }
    }

    #[test]
    fn the_setting_turns_the_built_in_list_off_and_site_choices_win_either_way() {
        let off = EnginePrefs { protected_video_in_webkit: false, ..defaults() };
        assert_eq!(engine_for("https://www.netflix.com/", &off), PageEngine::Chromium);
        let mut chosen = defaults();
        chosen.site_engines.insert("https://www.netflix.com".into(), PageEngine::Chromium);
        assert_eq!(engine_for("https://www.netflix.com/", &chosen), PageEngine::Chromium);
        let mut webkit = off;
        webkit.site_engines.insert("https://example.com".into(), PageEngine::Webkit);
        assert_eq!(engine_for("https://example.com/a", &webkit), PageEngine::Webkit);
    }

    #[test]
    fn sites_are_lowercased_origins_without_credentials() {
        assert_eq!(site_of("HTTPS://User:pw@WWW.Netflix.com:443/x?y#z").as_deref(), Some("https://www.netflix.com:443"));
        assert_eq!(site_of("ftp://example.com"), None);
        assert!(protected_video_site("https://www.netflix.com:443/"));
        assert_eq!(host_label("https://www.netflix.com/browse"), "netflix.com");
    }

    #[test]
    fn routing_borrows_canonical_origins_and_normalizes_the_rest() {
        assert!(matches!(origin("https://a.test/p?@"), Some(Cow::Borrowed("https://a.test"))));
        let sites = SiteEngines::from([("https://a.test".into(), PageEngine::Webkit)]);
        for url in ["https://a.test", "https://a.test#frag", "HTTPS://User@A.Test/p"] {
            assert_eq!(engine_for_sites(url, &sites, false), PageEngine::Webkit);
        }
        assert_eq!(site_of("https://AÉ.test/").as_deref(), Some("https://aé.test"));
        assert_eq!(site_of("http://user@/"), None);
    }

    #[test]
    fn saved_site_choices_are_checked() {
        let parsed = parse_site_engines(Some(
            r#"{"https://a.com":"webkit","https://b.com":"gecko","nope":"webkit","https://c.com/x":"chromium"}"#,
        ));
        assert_eq!(parsed, SiteEngines::from([("https://a.com".to_owned(), PageEngine::Webkit)]));
        assert!(parse_site_engines(Some("[1]")).is_empty());
        assert!(parse_site_engines(Some("not json")).is_empty());
        assert!(parse_site_engines(None).is_empty());
    }
}

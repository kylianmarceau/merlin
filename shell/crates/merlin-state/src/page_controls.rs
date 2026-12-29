//! What the page controls say about the page: whether ads are blocked on
//! its site, what was hidden there, and which Space its links open in.

use merlin_protocol::types::{Adblock, HiddenBlock};
use url::Url;

use crate::link_rules::{LinkPlace, LinkRule, LinkSource, MAX_RULES, next_key};

/// The page's host, for an http or https page.
pub fn web_host(url: &str) -> Option<String> {
    let url = Url::parse(url).ok().filter(|url| matches!(url.scheme(), "http" | "https"))?;
    url.host_str().filter(|host| !host.is_empty()).map(str::to_owned)
}

/// The host as people say it, which a site's rules are kept under.
pub fn plain_host(host: &str) -> &str {
    host.strip_prefix("www.").filter(|rest| !rest.is_empty()).unwrap_or(host)
}

/// Ad blocking on one site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocking {
    On,
    /// The person turned it off for this site.
    OffHere,
    /// Off in Settings, for every site.
    Off,
    /// Not in this build.
    Missing,
}

impl Blocking {
    pub fn on(adblock: &Adblock, host: &str) -> Self {
        if !adblock.available {
            Self::Missing
        } else if !adblock.enabled {
            Self::Off
        } else if adblock.exceptions.iter().any(|exception| exception == host) {
            Self::OffHere
        } else {
            Self::On
        }
    }

    pub const fn words(self) -> &'static str {
        match self {
            Self::On => "On",
            Self::OffHere => "Off here",
            Self::Off => "Off",
            Self::Missing => "Not available",
        }
    }
}

/// What the person hid on the host's site, which is kept without "www.".
pub fn hidden_on<'a>(hidden: &'a [HiddenBlock], host: &str) -> Vec<&'a HiddenBlock> {
    hidden.iter().filter(|block| block.site == plain_host(host)).collect()
}

/// How many parts are hidden, in words.
pub fn hidden_words(count: u32) -> String {
    if count == 0 { "None hidden".to_owned() } else { format!("{count} hidden") }
}

/// The host's own rule for where its links open.
fn is_for(rule: &LinkRule, host: &str) -> bool {
    matches!(&rule.from, LinkSource::Site(site) if plain_host(site.trim().trim_end_matches('/')).eq_ignore_ascii_case(plain_host(host)))
}

/// Where the host's links open, if they have a rule of their own.
pub fn place_of_links<'a>(rules: &'a [LinkRule], host: &str) -> Option<&'a LinkPlace> {
    rules.iter().find(|rule| is_for(rule, host)).map(|rule| &rule.to)
}

/// The rules with the host's links opening in `space`, or in none. A new
/// rule comes first, so it wins; one the host has already keeps its place.
/// `None` when there is no room for another.
pub fn links_open_in(rules: &[LinkRule], host: &str, space: Option<&str>) -> Option<Vec<LinkRule>> {
    let mut rules = rules.to_vec();
    let Some(space) = space else {
        rules.retain(|rule| !is_for(rule, host));
        return Some(rules);
    };
    let to = LinkPlace::Space(space.to_owned());
    if let Some(rule) = rules.iter_mut().find(|rule| is_for(rule, host)) {
        rule.to = to;
        return Some(rules);
    }
    if rules.len() >= MAX_RULES {
        return None;
    }
    let key = next_key(&rules);
    rules.insert(0, LinkRule { key, from: LinkSource::Site(plain_host(host).to_owned()), to });
    Some(rules)
}

/// Chromium's page with everything it keeps for the page's site.
pub fn site_settings_url(url: &str) -> Option<String> {
    let origin = crate::engines::site_of(url)?;
    let site: String = url::form_urlencoded::byte_serialize(origin.as_bytes()).collect();
    Some(format!("chrome://settings/content/siteDetails?site={site}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adblock() -> Adblock {
        Adblock {
            available: true,
            enabled: true,
            automatic: true,
            private: true,
            status: String::new(),
            update_status: String::new(),
            last_update: 0.0,
            groups: vec![],
            exceptions: vec!["news.example.com".into()],
            rules: vec![],
            own_lists: vec![],
            hidden: vec![],
        }
    }

    #[test]
    fn only_web_pages_have_a_host() {
        assert_eq!(web_host("https://www.Example.com/a?b").as_deref(), Some("www.example.com"));
        assert_eq!(web_host("http://localhost:3000/").as_deref(), Some("localhost"));
        for other in ["about:blank", "chrome://settings/", "file:///tmp/a.html", "", "example.com"] {
            assert_eq!(web_host(other), None, "{other}");
        }
        assert_eq!((plain_host("www.example.com"), plain_host("www.")), ("example.com", "www."));
    }

    #[test]
    fn blocking_says_where_it_is_off() {
        assert_eq!(Blocking::on(&adblock(), "example.com"), Blocking::On);
        // Chromium keeps the exact host.
        assert_eq!(Blocking::on(&adblock(), "news.example.com"), Blocking::OffHere);
        assert_eq!(Blocking::on(&Adblock { enabled: false, ..adblock() }, "news.example.com"), Blocking::Off);
        assert_eq!(Blocking::on(&Adblock { available: false, ..adblock() }, "example.com"), Blocking::Missing);
    }

    #[test]
    fn hidden_parts_are_those_of_the_site() {
        let block = |site: &str| HiddenBlock { site: site.into(), selector: "#a".into(), label: "A".into() };
        let hidden = [block("example.com"), block("other.com")];
        assert_eq!(hidden_on(&hidden, "www.example.com"), [&hidden[0]]);
        assert!(hidden_on(&hidden, "news.example.com").is_empty());
        assert_eq!((hidden_words(0).as_str(), hidden_words(3).as_str()), ("None hidden", "3 hidden"));
    }

    #[test]
    fn a_sites_links_open_in_one_space() {
        let app = LinkRule {
            key: 4,
            from: LinkSource::App { id: "com.apple.mail".into(), name: "Mail".into() },
            to: LinkPlace::Compact,
        };
        let rules = links_open_in(std::slice::from_ref(&app), "www.example.com", Some("work")).unwrap();
        let space = |id: &str| LinkPlace::Space(id.to_owned());
        assert_eq!(place_of_links(&rules, "example.com"), Some(&space("work")));
        assert_eq!((rules[0].key, &rules[1]), (5, &app));
        // Changing it keeps one rule, and none takes it away.
        let rules = links_open_in(&rules, "example.com", Some("home")).unwrap();
        assert_eq!((rules.len(), place_of_links(&rules, "www.example.com")), (2, Some(&space("home"))));
        assert_eq!(links_open_in(&rules, "example.com", None).unwrap(), [app]);
        assert_eq!(place_of_links(&rules, "other.com"), None);
        // One for a part of the site is the person's own.
        let part = LinkRule { key: 1, from: LinkSource::Site("example.com/docs".into()), to: LinkPlace::Tab };
        assert_eq!(links_open_in(std::slice::from_ref(&part), "example.com", None).unwrap(), std::slice::from_ref(&part));
        assert!(links_open_in(&vec![part; MAX_RULES], "example.com", Some("work")).is_none());
    }

    #[test]
    fn site_settings_are_for_the_origin() {
        assert_eq!(
            site_settings_url("https://example.com:8443/a/b?c").as_deref(),
            Some("chrome://settings/content/siteDetails?site=https%3A%2F%2Fexample.com%3A8443")
        );
        assert_eq!(site_settings_url("about:blank"), None);
    }
}

//! Where links open, by the person's rules (Settings › General): links from
//! an app, or to a site, in a new tab, a compact window or a space. The
//! first rule that fits is used. Chromium asks for every link another app
//! sends, and for links on pages too once the rules count inside Merlin.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::Url;

use crate::spaces::{Space, data_of};

/// The most rules Merlin keeps.
pub const MAX_RULES: usize = 50;

/// Where a link opens: saved as "tab", "compact" or "space:ID".
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum LinkPlace {
    #[default]
    Tab,
    Compact,
    Space(String),
}

impl LinkPlace {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "tab" => Some(Self::Tab),
            "compact" => Some(Self::Compact),
            _ => text.strip_prefix("space:").filter(|id| !id.is_empty()).map(|id| Self::Space(id.to_owned())),
        }
    }

    pub fn encode(&self) -> String {
        match self {
            Self::Tab => "tab".into(),
            Self::Compact => "compact".into(),
            Self::Space(id) => format!("space:{id}"),
        }
    }

    /// The place as it can be used now: a space that is gone is a new tab.
    pub fn now(&self, spaces: &[Space]) -> Self {
        match self {
            Self::Space(id) if open_space(spaces, id).is_none() => Self::Tab,
            other => other.clone(),
        }
    }

    /// "A new tab", "A compact window", or the space's name.
    pub fn name(&self, spaces: &[Space]) -> String {
        match self.now(spaces) {
            Self::Tab => "A new tab".into(),
            Self::Compact => "A compact window".into(),
            Self::Space(id) => open_space(spaces, &id).map_or_else(String::new, |space| space.name.clone()),
        }
    }

    /// The same within a sentence: "Opens in a new tab".
    pub fn spoken(&self, spaces: &[Space]) -> String {
        match self.now(spaces) {
            Self::Tab => "a new tab".into(),
            Self::Compact => "a compact window".into(),
            place @ Self::Space(_) => place.name(spaces),
        }
    }
}

impl From<String> for LinkPlace {
    fn from(text: String) -> Self {
        Self::parse(&text).unwrap_or_default()
    }
}

impl From<LinkPlace> for String {
    fn from(place: LinkPlace) -> Self {
        place.encode()
    }
}

fn open_space<'a>(spaces: &'a [Space], id: &str) -> Option<&'a Space> {
    spaces.iter().find(|space| space.id == id && !space.deleting && !space.closed)
}

/// Which links a rule is for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkSource {
    /// Sent by an app: its bundle ID and name.
    App { id: String, name: String },
    /// To a site and what is under it, as typed.
    Site(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkRule {
    /// Keeps a row its own while the rules are reordered. Not saved.
    #[serde(skip)]
    pub key: u64,
    pub from: LinkSource,
    pub to: LinkPlace,
}

/// The rules as saved; ones this version can't read are left out.
pub fn parse_rules(raw: Option<&str>) -> Vec<LinkRule> {
    let saved: Vec<Value> = raw.and_then(|raw| serde_json::from_str(raw).ok()).unwrap_or_default();
    let rules = saved.into_iter().filter_map(|rule| serde_json::from_value::<LinkRule>(rule).ok()).take(MAX_RULES);
    rules.enumerate().map(|(index, rule)| LinkRule { key: index as u64 + 1, ..rule }).collect()
}

/// `None` for no rules, which saves nothing. A site not typed yet isn't kept.
pub fn encode_rules(rules: &[LinkRule]) -> Option<String> {
    let kept: Vec<_> = rules.iter().filter(|r| !matches!(&r.from, LinkSource::Site(site) if site.trim().is_empty())).collect();
    (!kept.is_empty()).then(|| serde_json::to_string(&kept).unwrap_or_default())
}

/// A key no rule has.
pub fn next_key(rules: &[LinkRule]) -> u64 {
    rules.iter().map(|rule| rule.key).max().unwrap_or(0) + 1
}

/// An address taken apart: its host without "www.", its port if it isn't the
/// usual one, and its path without the last slash.
struct Site {
    host: String,
    port: Option<u16>,
    path: String,
}

impl Site {
    /// It as someone would write it.
    fn name(&self) -> String {
        let port = self.port.map_or_else(String::new, |port| format!(":{port}"));
        format!("{}{port}{}", self.host, self.path)
    }
}

/// A typed address, with or without its scheme.
fn site(text: &str) -> Option<Site> {
    let text = text.trim();
    let full = if text.contains("://") { text.to_owned() } else { format!("https://{text}") };
    let url = Url::parse(&full).ok()?;
    let host = url.host_str()?.trim_end_matches('.');
    // While it is being typed "git" is no site yet.
    if !host.contains('.') && host != "localhost" {
        return None;
    }
    let host = host.strip_prefix("www.").unwrap_or(host).to_owned();
    Some(Site { host, port: url.port(), path: url.path().trim_end_matches('/').to_owned() })
}

/// Something typed that names a site.
pub fn is_site(text: &str) -> bool {
    site(text).is_some()
}

/// `url` is the site `rule`, a part of it, or on a site below it. A rule
/// that names no port is for all of them.
fn is_under(rule: &str, url: &str) -> bool {
    let (Some(rule), Some(url)) = (site(rule), site(url)) else { return false };
    let on_site = url.host == rule.host || url.host.strip_suffix(&rule.host).is_some_and(|rest| rest.ends_with('.'));
    let on_port = rule.port.is_none() || rule.port == url.port;
    on_site && on_port && url.path.strip_prefix(&rule.path).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A link, as the rules see it.
#[derive(Clone, Copy, Debug)]
pub struct Link<'a> {
    pub url: &'a str,
    /// The bundle ID of the app it comes from, unless it was clicked in Merlin.
    pub app: Option<&'a str>,
}

/// The first rule that fits.
pub fn first_match(rules: &[LinkRule], link: Link<'_>) -> Option<usize> {
    rules.iter().position(|rule| match &rule.from {
        LinkSource::App { id, .. } => link.app.is_some_and(|app| app.eq_ignore_ascii_case(id)),
        LinkSource::Site(site) => is_under(site, link.url),
    })
}

/// Chromium's question, and what is saved.
#[derive(Debug, Default)]
pub struct Routing<'a> {
    pub rules: &'a [LinkRule],
    /// Where links no rule is for open.
    pub rest: LinkPlace,
    /// The rules count for links on pages too.
    pub inside: bool,
    pub spaces: &'a [Space],
    /// The link was clicked in a pinned tab that keeps its page
    /// (`pinned::link_leaves`).
    pub leaves_pin: bool,
}

/// Answers `MerlinShellAPI.route_link`: `{}` to carry on as usual.
pub fn route(question: &Value, routing: &Routing<'_>) -> Value {
    let answer = by_rule(question, routing);
    // No rule moves it, so it opens beside the pinned tab.
    if routing.leaves_pin && answer.get("place").is_none() { json!({ "place": "beside" }) } else { answer }
}

fn by_rule(question: &Value, routing: &Routing<'_>) -> Value {
    let word = |key| question.get(key).and_then(Value::as_str).unwrap_or_default();
    let inside = question.get("inside").and_then(Value::as_bool).unwrap_or(false);
    let redirected = question.get("redirected").and_then(Value::as_bool).unwrap_or(false);
    if inside && (!routing.inside || redirected) {
        return json!({});
    }
    let app = (!inside).then(|| word("app")).filter(|app| !app.is_empty());
    let rule = first_match(routing.rules, Link { url: word("url"), app }).map(|index| &routing.rules[index]);
    let to = match rule {
        Some(rule) => rule.to.now(routing.spaces),
        None if inside => return json!({}),
        None => routing.rest.now(routing.spaces),
    };
    let mut answer = match &to {
        // Without a rule that is what happens anyway.
        LinkPlace::Tab if rule.is_none() => return json!({}),
        LinkPlace::Tab => json!({ "place": "tab" }),
        LinkPlace::Compact => json!({ "place": "compact" }),
        // Clicked in the space it would go to.
        LinkPlace::Space(id) if inside && id == word("space") => return json!({}),
        LinkPlace::Space(id) => {
            let Some(space) = open_space(routing.spaces, id) else { return json!({}) };
            json!({ "place": "space", "space": id, "data": data_of(space) })
        }
    };
    if let Some(rule) = rule {
        let from = match &rule.from {
            LinkSource::App { name, .. } => name.clone(),
            LinkSource::Site(typed) => site(typed).map_or_else(|| typed.clone(), |site| site.name()),
        };
        answer["note"] = json!({ "place": to.spoken(routing.spaces), "rule": from });
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str, to: LinkPlace) -> LinkRule {
        LinkRule { key: 0, from: LinkSource::App { id: id.into(), name: name.into() }, to }
    }
    fn to_site(site: &str, to: LinkPlace) -> LinkRule {
        LinkRule { key: 0, from: LinkSource::Site(site.into()), to }
    }
    fn spaces() -> Vec<Space> {
        let own = Space { data: Some("space-1".into()), ..Space::new("work", "Work", "briefcase") };
        vec![Space::new("home", "Home", "house"), own]
    }
    fn space(id: &str) -> LinkPlace {
        LinkPlace::Space(id.into())
    }

    #[test]
    fn a_site_covers_its_pages_and_the_sites_below_it() {
        for (rule, url, fits) in [
            ("code.example", "https://code.example/team/app", true),
            ("code.example", "http://www.code.example", true),
            ("https://www.code.example/", "https://code.example/a", true),
            ("code.example", "https://api.code.example/", true),
            ("code.example", "https://barcode.example/", false),
            ("code.example/team", "https://code.example/team", true),
            ("code.example/team", "https://code.example/team/app?x=1#y", true),
            ("code.example/team/", "https://code.example/teams", false),
            ("code.example/team", "https://code.example/", false),
            ("CODE.example", "https://code.example/", true),
            ("localhost:8000", "http://localhost:8000/a", true),
            ("localhost:8000", "http://localhost:9000/a", false),
            ("localhost", "http://localhost:9000/a", true),
            ("code.example/team", "https://code.example:8443/team/app", true),
            ("co", "https://co.example/", false),
            ("", "https://code.example/", false),
        ] {
            assert_eq!(is_under(rule, url), fits, "{rule} for {url}");
        }
    }

    #[test]
    fn the_first_rule_that_fits_is_used() {
        let rules = [to_site("docs.example", LinkPlace::Compact), app("com.chat", "Chat", space("work"))];
        let link = |url, app| first_match(&rules, Link { url, app });
        assert_eq!(link("https://docs.example/a", Some("com.chat")), Some(0));
        assert_eq!(link("https://other.example/", Some("COM.chat")), Some(1));
        assert_eq!(link("https://other.example/", Some("com.mail")), None);
        assert_eq!(link("https://other.example/", None), None);
    }

    fn ask(question: Value, rules: &[LinkRule], rest: LinkPlace, inside: bool) -> Value {
        route(&question, &Routing { rules, rest, inside, spaces: &spaces(), leaves_pin: false })
    }

    #[test]
    fn a_link_leaving_a_pinned_tab_opens_beside_it_unless_a_rule_moves_it() {
        let rules = [to_site("docs.example", space("work"))];
        let spaces = spaces();
        let ask = |url: &str, space: &str, redirected: bool| {
            let question = json!({ "url": url, "inside": true, "space": space, "tab": "1", "redirected": redirected });
            let routing = Routing { rules: &rules, inside: true, spaces: &spaces, leaves_pin: true, ..Routing::default() };
            route(&question, &routing)["place"].clone()
        };
        assert_eq!(ask("https://x.example/", "home", false), "beside");
        assert_eq!(ask("https://docs.example/", "home", false), "space");
        // Already in that space, or only found on the way: beside it still.
        assert_eq!(ask("https://docs.example/", "work", false), "beside");
        assert_eq!(ask("https://docs.example/", "home", true), "beside");
    }

    #[test]
    fn a_link_from_an_app_goes_where_its_rule_says_and_says_why() {
        let rules = [app("com.chat", "Chat", space("work"))];
        let from = |app: &str| json!({ "url": "https://a.example/", "inside": false, "app": app });
        assert_eq!(
            ask(from("com.chat"), &rules, LinkPlace::Tab, false),
            json!({ "place": "space", "space": "work", "data": "space-1", "note": { "place": "Work", "rule": "Chat" } })
        );
        assert_eq!(ask(from("com.mail"), &rules, LinkPlace::Tab, false), json!({}));
        assert_eq!(ask(from("com.mail"), &rules, LinkPlace::Compact, false), json!({ "place": "compact" }));
        assert_eq!(
            ask(from("com.mail"), &rules, space("home"), false),
            json!({ "place": "space", "space": "home", "data": "Default" })
        );
    }

    #[test]
    fn a_rule_for_a_space_that_is_gone_opens_a_new_tab() {
        let rules = [app("com.chat", "Chat", space("gone"))];
        let answer = ask(json!({ "url": "https://a.example/", "app": "com.chat" }), &rules, space("gone"), false);
        assert_eq!(answer, json!({ "place": "tab", "note": { "place": "a new tab", "rule": "Chat" } }));
        assert_eq!(ask(json!({ "url": "https://a.example/" }), &rules, space("gone"), false), json!({}));
        assert_eq!(space("gone").name(&spaces()), "A new tab");
    }

    #[test]
    fn links_on_pages_follow_only_site_rules_and_only_when_asked_to() {
        let rules = [app("com.chat", "Chat", space("home")), to_site("www.docs.example/", space("work"))];
        let click = |space: &str| json!({ "url": "https://docs.example/a", "inside": true, "space": space, "app": "com.chat" });
        assert_eq!(ask(click("home"), &rules, LinkPlace::Compact, false), json!({}));
        let answer = ask(click("home"), &rules, LinkPlace::Compact, true);
        assert_eq!((&answer["space"], &answer["note"]["rule"]), (&json!("work"), &json!("docs.example")));
        // Already there, or no rule's: the link opens as links do.
        assert_eq!(ask(click("work"), &rules, LinkPlace::Compact, true), json!({}));
        let other = json!({ "url": "https://x.example/", "inside": true, "space": "home" });
        assert_eq!(ask(other, &rules, LinkPlace::Compact, true), json!({}));
    }

    #[test]
    fn rules_are_saved_and_read_back_and_a_broken_one_is_left_out() {
        let rules =
            vec![app("com.chat", "Chat", space("work")), to_site("a.example", LinkPlace::Tab), to_site(" ", LinkPlace::Tab)];
        let saved = encode_rules(&rules).unwrap();
        assert_eq!(
            saved,
            r#"[{"from":{"app":{"id":"com.chat","name":"Chat"}},"to":"space:work"},{"from":{"site":"a.example"},"to":"tab"}]"#
        );
        let read = parse_rules(Some(&saved));
        assert_eq!(read.iter().map(|r| r.key).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(read[0].from, rules[0].from);
        assert_eq!(next_key(&read), 3);
        assert_eq!(parse_rules(Some(r#"[{"from":{"moon":1},"to":"tab"},{"from":{"site":"b.example"},"to":"?"}]"#)).len(), 1);
        assert_eq!((parse_rules(Some("{")), encode_rules(&[])), (vec![], None));
    }
}

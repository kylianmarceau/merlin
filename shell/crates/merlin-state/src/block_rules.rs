//! The person's own blocking rules (Settings › Blocking), in uBlock
//! Origin's format, said in plain words as they are typed. Chromium's
//! blocker has the last word on whether a rule can work.

use merlin_protocol::types::OwnList;

use crate::format::grouped;

/// What a rule does, or why it can't.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Meaning {
    /// Nothing typed.
    Empty,
    Does(String),
    Wrong(String),
}

/// The most rules Settings adds.
pub const MAX_RULES: usize = 500;

/// Plain text shorter than this is in almost every address.
const SHORTEST: usize = 3;

fn does(text: impl Into<String>) -> Meaning {
    Meaning::Does(text.into())
}
fn wrong(text: impl Into<String>) -> Meaning {
    Meaning::Wrong(text.into())
}

/// "a", "a and b", "a, b and c".
fn list(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// "a.example, but not b.a.example" from "a.example" and "~b.a.example".
fn sites(names: &str, by: char) -> String {
    let (not, on): (Vec<&str>, Vec<&str>) =
        names.split(by).map(str::trim).filter(|name| !name.is_empty()).partition(|name| name.starts_with('~'));
    let not: Vec<&str> = not.iter().map(|name| &name[1..]).collect();
    match (on.is_empty(), not.is_empty()) {
        (true, true) => "every site".into(),
        (true, false) => format!("every site but {}", list(&not)),
        (false, true) => list(&on),
        (false, false) => format!("{}, but not {}", list(&on), list(&not)),
    }
}

/// The brackets and quotes of a selector close.
fn closes(selector: &str) -> bool {
    let mut open = Vec::new();
    let mut quote = None;
    let mut escaped = false;
    for c in selector.chars() {
        if std::mem::take(&mut escaped) {
            continue;
        }
        match (c, quote) {
            ('\\', _) => escaped = true,
            (c, Some(q)) => {
                if c == q {
                    quote = None;
                }
            }
            ('"' | '\'', None) => quote = Some(c),
            ('(' | '[', None) => open.push(c),
            (')', None) if open.pop() != Some('(') => return false,
            (']', None) if open.pop() != Some('[') => return false,
            _ => {}
        }
    }
    open.is_empty() && quote.is_none()
}

/// A rule about parts of pages: `sites##selector`.
fn on_pages(rule: &str) -> Option<Meaning> {
    let at = rule.find('#')?;
    let (names, rest) = rule.split_at(at);
    let (mark, what) = ["#@#", "#@?#", "#?#", "#$#", "##"].iter().find_map(|mark| rest.strip_prefix(mark).map(|w| (*mark, w)))?;
    let (what, on) = (what.trim(), sites(names, ','));
    if what.is_empty() {
        return Some(wrong("Say what to hide after ##"));
    }
    let undone = mark.contains('@');
    if let Some(script) = what.strip_prefix("+js(") {
        let name = script.trim_end_matches(')').split(',').next().unwrap_or_default().trim().to_owned();
        return Some(match (undone, name.is_empty()) {
            (true, true) => does(format!("Runs no fixes on {on}")),
            (true, false) => does(format!("Never runs the fix “{name}” on {on}")),
            (false, true) => wrong("Say which fix to run, inside +js( )"),
            (false, false) if names.is_empty() => wrong("Say which site the fix is for, before ##"),
            (false, false) => does(format!("Runs the fix “{name}” on {on}")),
        });
    }
    if mark == "#$#" {
        return Some(does(format!("Changes how {on} looks")));
    }
    if !closes(what) {
        return Some(wrong("A bracket or quote is left open"));
    }
    Some(does(if undone { format!("Never hides {what} on {on}") } else { format!("Hides {what} on {on}") }))
}

/// `$third-party,script,domain=a.example`: what kinds of thing, where, and
/// whether not on the site itself.
#[derive(Default)]
struct Options<'a> {
    kinds: Vec<&'static str>,
    only_on: Option<&'a str>,
    elsewhere: bool,
    own_site_only: bool,
}

fn options(text: &str) -> Options<'_> {
    let mut found = Options::default();
    for option in text.split(',').map(str::trim) {
        match option {
            "third-party" | "3p" | "~first-party" | "~1p" => found.elsewhere = true,
            "first-party" | "1p" | "~third-party" | "~3p" => found.own_site_only = true,
            "script" => found.kinds.push("scripts"),
            "image" => found.kinds.push("pictures"),
            "stylesheet" | "css" => found.kinds.push("styles"),
            "media" => found.kinds.push("video and sound"),
            "font" => found.kinds.push("fonts"),
            "subdocument" | "frame" => found.kinds.push("frames"),
            "xmlhttprequest" | "xhr" => found.kinds.push("background requests"),
            "websocket" => found.kinds.push("live connections"),
            "ping" | "beacon" => found.kinds.push("pings"),
            "document" | "doc" | "all" => found.kinds.push("whole pages"),
            "popup" | "popunder" => found.kinds.push("pop-ups"),
            _ => {
                if let Some(names) = option.strip_prefix("domain=").or_else(|| option.strip_prefix("from=")) {
                    found.only_on = Some(names);
                }
            }
        }
    }
    found.kinds.dedup();
    found
}

/// Where the options start: the last `$` with something like options after it.
fn split_options(rule: &str) -> (&str, &str) {
    match rule.rfind('$') {
        Some(at) if rule[at + 1..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '~' || c == '_') => {
            (&rule[..at], &rule[at + 1..])
        }
        _ => (rule, ""),
    }
}

fn is_host(text: &str) -> bool {
    !text.is_empty()
        && text.split('.').all(|part| !part.is_empty() && part.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_'))
}

/// A rule about addresses.
fn on_addresses(rule: &str) -> Meaning {
    let (allow, rule) = rule.strip_prefix("@@").map_or((false, rule), |rest| (true, rest));
    let (pattern, opts) = split_options(rule);
    let options = options(opts);
    if pattern.chars().any(char::is_whitespace) {
        return wrong("A rule can’t have spaces");
    }
    let kinds = if options.kinds.is_empty() { None } else { Some(list(&options.kinds)) };
    let from = |all: &str, some: &str, whose: &str| match &kinds {
        Some(kinds) => format!("{kinds} {some} {whose}"),
        None => format!("{all} {some} {whose}"),
    };
    let what = if let Some(rest) = pattern.strip_prefix("||") {
        let at = rest.find(['/', '^', '*', '?', ':']).unwrap_or(rest.len());
        let (host, path) = rest.split_at(at);
        if !is_host(host.trim_start_matches("*.")) {
            return wrong("Name a site after ||, like ||ads.example^");
        }
        let path = path.trim_end_matches(['^', '*', '|']);
        if path.is_empty() || path == "/" {
            from("everything", "from", host)
        } else {
            from("anything", "at", &format!("{host}{path}"))
        }
    } else if pattern.len() > 2 && pattern.starts_with('/') && pattern.ends_with('/') {
        from("addresses", "that match", &format!("the pattern {pattern}"))
    } else if let Some(start) = pattern.strip_prefix('|') {
        from("addresses", "that start with", start.trim_end_matches(['^', '*', '|']))
    } else {
        let plain = pattern.trim_matches(['*', '^', '|']);
        if plain.is_empty() {
            if opts.is_empty() {
                return wrong("Start with a site, like ||ads.example^");
            }
            kinds.clone().unwrap_or_else(|| "everything".into())
        } else if plain.chars().count() < SHORTEST {
            return wrong("That is in almost every address");
        } else {
            from("addresses", "with", &format!("“{plain}” in them"))
        }
    };
    let mut said = format!("{} {what}", if allow { "Never blocks" } else { "Blocks" });
    if let Some(names) = options.only_on {
        said.push_str(&format!(" on {}", sites(names, '|')));
    }
    if options.elsewhere {
        said.push_str(", except on its own site");
    } else if options.own_site_only {
        said.push_str(", only on its own site");
    }
    does(said)
}

/// What `rule` does, in plain words.
pub fn explain(rule: &str) -> Meaning {
    let rule = rule.trim();
    if rule.is_empty() {
        return Meaning::Empty;
    }
    if rule.starts_with('!') || rule.starts_with('[') {
        return does("A note. It does nothing");
    }
    on_pages(rule).unwrap_or_else(|| on_addresses(rule))
}

/// [`explain`], once Chromium's blocker has said whether it can use the
/// rule: `problem` is empty when it can.
pub fn verdict(rule: &str, problem: Option<&str>) -> Meaning {
    match (explain(rule), problem) {
        (Meaning::Does(_), Some(problem)) if !problem.is_empty() => wrong("Merlin can’t use this rule"),
        (meaning, _) => meaning,
    }
}

/// The rules as edited, with an empty one at the end to type the next in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuleRows {
    pub rows: Vec<RuleRow>,
    /// What Chromium has.
    saved: Vec<String>,
    next: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuleRow {
    /// Keeps a row its own while others come and go.
    pub key: u64,
    pub text: String,
    /// Chromium's word on it, for the text it was asked about.
    pub checked: Option<(String, String)>,
}

impl RuleRows {
    pub fn new(saved: &[String]) -> Self {
        let mut rows = Self { saved: saved.to_vec(), ..Self::default() };
        for text in saved {
            rows.push(text.clone());
        }
        rows.push(String::new());
        rows
    }

    fn push(&mut self, text: String) {
        self.next += 1;
        self.rows.push(RuleRow { key: self.next, text, checked: None });
    }

    pub fn edit(&mut self, key: u64, text: &str) {
        if let Some(row) = self.rows.iter_mut().find(|row| row.key == key) {
            text.clone_into(&mut row.text);
        }
        if self.rows.last().is_none_or(|row| !row.text.trim().is_empty()) && self.rows.len() <= MAX_RULES {
            self.push(String::new());
        }
    }

    pub fn remove(&mut self, key: u64) {
        self.rows.retain(|row| row.key != key);
        if self.rows.is_empty() {
            self.push(String::new());
        }
    }

    /// Rules pasted together become one row each. True when there were several.
    pub fn split(&mut self, key: u64) -> bool {
        let Some(at) = self.rows.iter().position(|row| row.key == key) else { return false };
        let lines: Vec<String> = self.rows[at].text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
        if lines.len() < 2 {
            return false;
        }
        self.rows.remove(at);
        for (offset, text) in lines.into_iter().enumerate() {
            self.next += 1;
            self.rows.insert(at + offset, RuleRow { key: self.next, text, checked: None });
        }
        if self.rows.last().is_none_or(|row| !row.text.is_empty()) {
            self.push(String::new());
        }
        true
    }

    /// What there is to save, once.
    pub fn take_unsaved(&mut self) -> Option<Vec<String>> {
        let now: Vec<String> = self.rows.iter().map(|row| row.text.trim().to_owned()).filter(|text| !text.is_empty()).collect();
        (now != self.saved).then(|| {
            self.saved.clone_from(&now);
            now
        })
    }

    /// The key of the row under `key`'s, for Return to move to.
    pub fn below(&self, key: u64) -> Option<u64> {
        let at = self.rows.iter().position(|row| row.key == key)?;
        self.rows.get(at + 1).map(|row| row.key)
    }
}

/// A list added by its address: where it is from, and how it is. `updated`
/// is the day it was last fetched, in words.
pub fn about_list(list: &OwnList, updated: Option<&str>) -> String {
    let address = list.url.split_once("://").map_or(list.url.as_str(), |(_, rest)| rest);
    if !list.error.is_empty() {
        return format!("{address}. {}. Its last copy still works.", list.error);
    }
    let count = grouped(list.rules as u64);
    let rules = if list.rules == 1.0 { "1 rule".to_owned() } else { format!("{count} rules") };
    match updated {
        Some(day) => format!("{address}. {rules}, updated {day}."),
        None => format!("{address}. {rules}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(rule: &str) -> String {
        match explain(rule) {
            Meaning::Does(text) => text,
            other => panic!("{rule}: {other:?}"),
        }
    }
    fn refused(rule: &str) -> String {
        match explain(rule) {
            Meaning::Wrong(text) => text,
            other => panic!("{rule}: {other:?}"),
        }
    }

    #[test]
    fn rules_about_addresses_are_said_in_plain_words() {
        for (rule, words) in [
            ("||ads.example^", "Blocks everything from ads.example"),
            ("||ads.example^$third-party", "Blocks everything from ads.example, except on its own site"),
            ("@@||cdn.example^", "Never blocks everything from cdn.example"),
            ("||cdn.example/promo/", "Blocks anything at cdn.example/promo/"),
            ("||cdn.example^$script,image", "Blocks scripts and pictures from cdn.example"),
            (
                "||cdn.example^$script,domain=a.example|~b.a.example",
                "Blocks scripts from cdn.example on a.example, but not b.a.example",
            ),
            ("/banner/*", "Blocks addresses with “/banner/” in them"),
            ("|https://x.example/a", "Blocks addresses that start with https://x.example/a"),
            ("/ad[0-9]+/", "Blocks addresses that match the pattern /ad[0-9]+/"),
            ("*$popup,domain=a.example", "Blocks pop-ups on a.example"),
        ] {
            assert_eq!(said(rule), words);
        }
    }

    #[test]
    fn rules_about_pages_are_said_in_plain_words() {
        for (rule, words) in [
            ("news.example##.newsletter", "Hides .newsletter on news.example"),
            ("a.example,b.example###promo", "Hides #promo on a.example and b.example"),
            ("##.ad", "Hides .ad on every site"),
            ("~a.example##.ad", "Hides .ad on every site but a.example"),
            ("a.example#@#.ad", "Never hides .ad on a.example"),
            ("a.example##div:has(> a[href=\"x)\"])", "Hides div:has(> a[href=\"x)\"]) on a.example"),
            ("a.example##+js(set, x, 1)", "Runs the fix “set” on a.example"),
            ("! mine", "A note. It does nothing"),
        ] {
            assert_eq!(said(rule), words);
        }
    }

    #[test]
    fn mistakes_say_what_to_do() {
        assert_eq!(refused("a.example##"), "Say what to hide after ##");
        assert_eq!(refused("a.example##div[x"), "A bracket or quote is left open");
        assert_eq!(refused("block ads please"), "A rule can’t have spaces");
        assert_eq!(refused("||"), "Name a site after ||, like ||ads.example^");
        assert_eq!(refused("||ads..example^"), "Name a site after ||, like ||ads.example^");
        assert_eq!(refused("ad"), "That is in almost every address");
        assert_eq!(refused("*"), "Start with a site, like ||ads.example^");
        assert_eq!(explain("  "), Meaning::Empty);
    }

    #[test]
    fn the_blocker_has_the_last_word() {
        assert_eq!(verdict("||a.example^$nonsense", Some("unknown")), wrong("Merlin can’t use this rule"));
        assert_eq!(verdict("||a.example^", Some("")), explain("||a.example^"));
        assert_eq!(verdict("a b", Some("x")), wrong("A rule can’t have spaces"));
    }

    #[test]
    fn there_is_always_an_empty_rule_to_type_in() {
        let mut rules = RuleRows::new(&["||a.example^".into()]);
        assert_eq!(rules.rows.len(), 2);
        assert_eq!(rules.take_unsaved(), None);
        let last = rules.rows[1].key;
        rules.edit(last, "b.example##.x");
        assert_eq!((rules.rows.len(), rules.rows[2].text.as_str()), (3, ""));
        assert_eq!(rules.below(last), Some(rules.rows[2].key));
        assert_eq!(rules.take_unsaved().unwrap(), ["||a.example^", "b.example##.x"]);
        assert_eq!(rules.take_unsaved(), None);
        let first = rules.rows[0].key;
        rules.remove(first);
        assert_eq!(rules.take_unsaved().unwrap(), ["b.example##.x"]);
    }

    #[test]
    fn rules_pasted_together_become_rows() {
        let mut rules = RuleRows::new(&[]);
        let key = rules.rows[0].key;
        rules.edit(key, "||a.example^\n\n ||b.example^\n");
        assert!(rules.split(key));
        assert_eq!(rules.rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["||a.example^", "||b.example^", ""]);
        assert!(!rules.split(rules.rows[0].key));
    }

    #[test]
    fn a_list_says_where_it_is_from_and_how_it_is() {
        let list = OwnList { url: "https://lists.example/a.txt".into(), rules: 1234.0, ..OwnList::default() };
        assert_eq!(about_list(&list, None), "lists.example/a.txt. 1,234 rules.");
        assert_eq!(about_list(&list, Some("26 December")), "lists.example/a.txt. 1,234 rules, updated 26 December.");
        assert_eq!(about_list(&OwnList { rules: 1.0, ..list.clone() }, None), "lists.example/a.txt. 1 rule.");
        let failed = OwnList { error: "Merlin couldn’t download that list".into(), ..list };
        assert_eq!(
            about_list(&failed, None),
            "lists.example/a.txt. Merlin couldn’t download that list. Its last copy still works."
        );
    }
}

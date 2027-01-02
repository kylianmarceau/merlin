//! A link dropped on the sidebar opens behind the page as the last tab of
//! the list. Chromium puts a background tab beside the one it was opened
//! from, in that one's group, so the last open tab opens it and the new one
//! is then taken out of any group it was put in.

use std::collections::HashSet;

use merlin_protocol::{Call, Snapshot, Tab};

/// The web address a drag from outside carries, if any.
pub fn dropped_link<'a>(urls: &'a [String], text: Option<&'a str>) -> Option<&'a str> {
    urls.iter().map(String::as_str).chain(text).map(str::trim).find(|link| {
        let web = ["https://", "http://"].iter().any(|scheme| {
            link.get(..scheme.len()).is_some_and(|start| start.eq_ignore_ascii_case(scheme)) && link.len() > scheme.len()
        });
        web && !link.contains(char::is_whitespace)
    })
}

/// A dropped link on its way to the end of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkDrop {
    /// The tab it was opened from, when that one had no group.
    loose: Option<String>,
    known: HashSet<String>,
}

impl LinkDrop {
    /// Opens `url`: the call to make, and what to follow it with.
    pub fn open(url: &str, snapshot: &Snapshot) -> (Call, Self) {
        let last = snapshot.tabs.iter().rfind(|tab| !tab.pinned).or(snapshot.tabs.last());
        let call =
            Call::TabsCreate { url: Some(url.to_owned()), opener: last.map(|tab| tab.id.clone()), peek: None, background: None };
        let loose = last.filter(|tab| tab.group.is_none()).map(|tab| tab.id.clone());
        (call, Self { loose, known: snapshot.tabs.iter().map(|tab| tab.id.clone()).collect() })
    }

    /// Once the new tab is in the list, the calls that leave it at the end
    /// of it on its own; `None` while it isn't there yet.
    pub fn settle(&self, snapshot: &Snapshot) -> Option<Vec<Call>> {
        let new = snapshot.tabs.iter().find(|tab| !self.known.contains(&tab.id))?;
        let grouped = |id: &str| snapshot.tabs.iter().any(|tab: &std::sync::Arc<Tab>| tab.id == id && tab.group.is_some());
        let mut calls: Vec<Call> = [Some(&new.id), self.loose.as_ref()]
            .into_iter()
            .flatten()
            .filter(|id| grouped(id))
            .map(|id| Call::TabsUngroup { tab_id: id.clone() })
            .collect();
        if snapshot.tabs.last().is_some_and(|last| last.id != new.id) {
            calls.push(Call::TabsMove { tab_id: new.id.clone(), before_id: None });
        }
        Some(calls)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::testing;

    fn tab(id: &str, group: Option<&str>) -> Arc<Tab> {
        Arc::new(Tab { group: group.map(str::to_owned), ..testing::tab(id) })
    }

    fn snapshot(tabs: Vec<Arc<Tab>>) -> Snapshot {
        Snapshot { tabs, ..testing::snapshot_value() }
    }

    #[test]
    fn only_a_web_address_is_a_link() {
        let link = |url: &str, text: &str| dropped_link(&[url.to_owned()], Some(text)).map(str::to_owned);
        assert_eq!(link("https://example.com/a", "A page").as_deref(), Some("https://example.com/a"));
        assert_eq!(link("", " HTTP://example.com ").as_deref(), Some("HTTP://example.com"));
        assert_eq!(link("", "see https://example.com"), None);
        assert_eq!(link("", "https://example.com and more"), None);
        assert_eq!(link("javascript:alert(1)", "file:///etc/hosts"), None);
        assert_eq!(link("https://", ""), None);
    }

    #[test]
    fn it_opens_after_the_last_tab_and_stays_out_of_its_group() {
        let before = snapshot(vec![tab("a", None), tab("b", Some("g"))]);
        let (call, drop) = LinkDrop::open("https://example.com", &before);
        assert_eq!(
            call,
            Call::TabsCreate { url: Some("https://example.com".into()), opener: Some("b".into()), peek: None, background: None }
        );
        assert_eq!(drop.settle(&before), None, "not opened yet");
        let after = snapshot(vec![tab("a", None), tab("b", Some("g")), tab("new", Some("g"))]);
        assert_eq!(drop.settle(&after), Some(vec![Call::TabsUngroup { tab_id: "new".into() }]));
    }

    #[test]
    fn a_group_made_for_links_from_a_tab_is_undone() {
        let (_, drop) = LinkDrop::open("https://example.com", &snapshot(vec![tab("a", None)]));
        let after = snapshot(vec![tab("a", Some("g")), tab("new", Some("g"))]);
        assert_eq!(
            drop.settle(&after),
            Some(vec![Call::TabsUngroup { tab_id: "new".into() }, Call::TabsUngroup { tab_id: "a".into() }])
        );
        let plain = snapshot(vec![tab("a", None), tab("new", None)]);
        assert_eq!(drop.settle(&plain), Some(Vec::new()));
        let early = snapshot(vec![tab("new", None), tab("a", None)]);
        assert_eq!(drop.settle(&early), Some(vec![Call::TabsMove { tab_id: "new".into(), before_id: None }]));
    }
}

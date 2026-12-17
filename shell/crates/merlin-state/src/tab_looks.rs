//! What the user changed about a tab's look in Merlin itself
//! (`state/tabLooks.ts`): a name of their own and a symbol in place of the
//! page's icon. Chromium knows nothing of these, so they are laid over each
//! snapshot and last as long as the window.

use std::collections::BTreeMap;
use std::sync::Arc;

use merlin_protocol::{Snapshot, Tab};

/// `TabLook`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabLook {
    pub name: Option<String>,
    pub symbol: Option<String>,
}

/// Looks by tab.
pub type TabLooks = BTreeMap<String, TabLook>;

/// The snapshot with each tab's name and symbol on it. Unchanged tabs, and
/// the snapshot itself when no tab has a look, come back as the same `Arc`s.
pub fn dress_snapshot(snapshot: &Arc<Snapshot>, looks: &TabLooks) -> Arc<Snapshot> {
    if looks.is_empty() {
        return snapshot.clone();
    }
    let mut changed = false;
    let tabs: Vec<Arc<Tab>> = snapshot
        .tabs
        .iter()
        .map(|tab| match looks.get(&tab.id) {
            Some(look) => {
                changed = true;
                if tab.name == look.name && tab.symbol == look.symbol {
                    return tab.clone();
                }
                Arc::new(Tab { name: look.name.clone(), symbol: look.symbol.clone(), ..(**tab).clone() })
            }
            None => tab.clone(),
        })
        .collect();
    if !changed {
        return snapshot.clone();
    }
    Arc::new(Snapshot { tabs, ..(**snapshot).clone() })
}

/// `looks` with one tab's look changed; an empty look goes, and closed tabs
/// (not in `open`) are forgotten.
pub fn with_look(looks: &TabLooks, tab_id: &str, change: TabLook, open: &[&str]) -> TabLooks {
    let mut next: TabLooks = open
        .iter()
        .filter(|id| **id != tab_id)
        .filter_map(|id| looks.get(*id).map(|look| ((*id).to_owned(), look.clone())))
        .collect();
    let old = looks.get(tab_id).cloned().unwrap_or_default();
    let look = TabLook {
        name: change.name.or(old.name).filter(|n| !n.is_empty()),
        symbol: change.symbol.or(old.symbol).filter(|s| !s.is_empty()),
    };
    if look.name.is_some() || look.symbol.is_some() {
        next.insert(tab_id.to_owned(), look);
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::snapshot_with;

    fn snapshot() -> Arc<Snapshot> {
        let tab =
            |id: &str| Tab { id: id.into(), title: format!("Page {id}"), url: format!("https://{id}.test/"), ..Tab::default() };
        snapshot_with(vec![tab("a"), tab("b")], None)
    }

    fn look(name: Option<&str>, symbol: Option<&str>) -> TabLook {
        TabLook { name: name.map(Into::into), symbol: symbol.map(Into::into) }
    }

    #[test]
    fn a_renamed_tab_keeps_its_page_title_and_gains_its_name_and_symbol() {
        let s = snapshot();
        let looks = with_look(&TabLooks::new(), "a", look(Some("Mail"), Some("envelope")), &["a", "b"]);
        let out = dress_snapshot(&s, &looks);
        assert_eq!(out.tabs[0].name.as_deref(), Some("Mail"));
        assert_eq!(out.tabs[0].title, "Page a");
        assert_eq!(out.tabs[0].symbol.as_deref(), Some("envelope"));
        assert!(Arc::ptr_eq(&out.tabs[1], &s.tabs[1]));
        // Dressing the dressed snapshot again changes nothing.
        let again = dress_snapshot(&out, &looks);
        assert!(Arc::ptr_eq(&again.tabs[0], &out.tabs[0]));
    }

    #[test]
    fn clearing_a_name_or_icon_forgets_it_and_closed_tabs_are_forgotten() {
        let mut looks = with_look(&TabLooks::new(), "a", look(Some("Mail"), None), &["a", "b"]);
        looks = with_look(&looks, "b", look(None, Some("star")), &["a", "b"]);
        looks = with_look(&looks, "a", look(Some(""), None), &["a", "b"]);
        assert_eq!(looks, TabLooks::from([("b".into(), look(None, Some("star")))]));
        assert_eq!(with_look(&looks, "c", look(Some("x"), None), &["c"]), TabLooks::from([("c".into(), look(Some("x"), None))]));
        let s = snapshot();
        assert!(Arc::ptr_eq(&dress_snapshot(&s, &TabLooks::new()), &s));
    }
}

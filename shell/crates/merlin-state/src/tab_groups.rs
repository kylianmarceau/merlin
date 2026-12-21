//! Tab groups in the sidebar and strip (`tabs/TabGroups.tsx`).

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use merlin_protocol::{Tab, TabGroup};

/// Favourites live above the scrolling list. Chromium keeps them at the
/// front, so the remaining tabs can usually be drawn in place.
pub fn open_tabs(tabs: &[Arc<Tab>]) -> Cow<'_, [Arc<Tab>]> {
    let first = tabs.iter().position(|tab| !tab.pinned).unwrap_or(tabs.len());
    let open = &tabs[first..];
    if open.iter().any(|tab| tab.pinned) {
        Cow::Owned(open.iter().filter(|tab| !tab.pinned).cloned().collect())
    } else {
        Cow::Borrowed(open)
    }
}

/// A run of tabs in strip order, either one group or consecutive loose tabs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabBlock<'a> {
    pub group: Option<&'a TabGroup>,
    pub tabs: &'a [Arc<Tab>],
}

/// Borrow each run directly from the snapshot. Unknown group IDs are loose.
pub fn tab_blocks<'a>(mut tabs: &'a [Arc<Tab>], groups: &'a [TabGroup]) -> impl Iterator<Item = TabBlock<'a>> {
    let by_id: HashMap<&str, &TabGroup> = groups.iter().map(|g| (g.id.as_str(), g)).collect();
    std::iter::from_fn(move || {
        let first = tabs.first()?;
        let group_of = |tab: &Tab| tab.group.as_deref().and_then(|id| by_id.get(id)).copied();
        let group = group_of(first);
        let len = if by_id.is_empty() {
            tabs.len()
        } else {
            let id = group.map(|g| &g.id);
            1 + tabs[1..].iter().take_while(|tab| group_of(tab).map(|g| &g.id) == id).count()
        };
        let (block, rest) = tabs.split_at(len);
        tabs = rest;
        Some(TabBlock { group, tabs: block })
    })
}

/// A group's name as the shell shows it.
pub fn group_title(group: &TabGroup) -> &str {
    if group.title.is_empty() { "Unnamed Group" } else { &group.title }
}

/// Whether a group's tabs show: a collapsed group never hides the active
/// tab; Chromium opens it again.
pub fn group_open(group: &TabGroup, holds_active: bool) -> bool {
    !group.collapsed || holds_active
}

/// The header's spoken name, with its count.
pub fn group_label(group: &TabGroup, count: usize) -> String {
    format!("{}, {count} {}", group_title(group), if count == 1 { "tab" } else { "tabs" })
}

#[cfg(test)]
mod tests {
    use merlin_protocol::vocabulary::GroupColor;

    use super::*;

    fn tab(id: &str, group: Option<&str>) -> Arc<Tab> {
        Arc::new(Tab { id: id.into(), group: group.map(Into::into), ..Default::default() })
    }

    fn group(id: &str) -> TabGroup {
        TabGroup { id: id.into(), title: String::new(), color: GroupColor::Blue, collapsed: false }
    }

    #[test]
    fn tabs_run_by_group() {
        let tabs = [tab("1", None), tab("2", Some("g")), tab("3", Some("g")), tab("4", None), tab("5", Some("gone"))];
        let groups = [group("g")];
        let blocks = tab_blocks(&tabs, &groups);
        let shape: Vec<(Option<&str>, Vec<&str>)> =
            blocks.map(|b| (b.group.map(|g| g.id.as_str()), b.tabs.iter().map(|t| t.id.as_str()).collect())).collect();
        assert_eq!(shape, vec![(None, vec!["1"]), (Some("g"), vec!["2", "3"]), (None, vec!["4", "5"])]);
    }

    #[test]
    fn favourites_need_no_copy_unless_mixed_into_the_list() {
        let mut favourite = tab("1", None);
        Arc::make_mut(&mut favourite).pinned = true;
        let ordinary = tab("2", None);
        let mut tabs = [favourite, ordinary];
        assert!(matches!(open_tabs(&tabs), Cow::Borrowed([t]) if t.id == "2"));
        assert!(open_tabs(&tabs[..1]).is_empty());
        tabs.swap(0, 1);
        assert!(matches!(open_tabs(&tabs), Cow::Owned(v) if v.len() == 1 && v[0].id == "2"));
    }

    #[test]
    fn groups_are_named_and_counted() {
        let mut g = group("g");
        assert_eq!(group_label(&g, 1), "Unnamed Group, 1 tab");
        g.title = "Work".into();
        assert_eq!(group_label(&g, 3), "Work, 3 tabs");
        g.collapsed = true;
        assert!(!group_open(&g, false));
        assert!(group_open(&g, true));
    }
}

//! Tab groups in the sidebar and strip (`tabs/TabGroups.tsx`).

use std::collections::HashMap;
use std::sync::Arc;

use merlin_protocol::{Tab, TabGroup};

/// A run of tabs: one group's (in strip order), or tabs in no group.
#[derive(Clone, Debug, PartialEq)]
pub struct TabBlock {
    pub group: Option<TabGroup>,
    pub tabs: Vec<Arc<Tab>>,
}

/// Splits tabs into runs by group, as Chromium keeps a group's tabs together.
pub fn tab_blocks(tabs: &[Arc<Tab>], groups: &[TabGroup]) -> Vec<TabBlock> {
    let by_id: HashMap<&str, &TabGroup> = groups.iter().map(|g| (g.id.as_str(), g)).collect();
    let mut blocks: Vec<TabBlock> = Vec::new();
    for tab in tabs {
        let group = tab.group.as_deref().and_then(|id| by_id.get(id)).copied();
        match blocks.last_mut() {
            Some(last) if last.group.as_ref().map(|g| &g.id) == group.map(|g| &g.id) => last.tabs.push(tab.clone()),
            _ => blocks.push(TabBlock { group: group.cloned(), tabs: vec![tab.clone()] }),
        }
    }
    blocks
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
        let blocks = tab_blocks(&tabs, &[group("g")]);
        let shape: Vec<(Option<&str>, Vec<&str>)> = blocks
            .iter()
            .map(|b| (b.group.as_ref().map(|g| g.id.as_str()), b.tabs.iter().map(|t| t.id.as_str()).collect()))
            .collect();
        assert_eq!(shape, vec![(None, vec!["1"]), (Some("g"), vec!["2", "3"]), (None, vec!["4", "5"])]);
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

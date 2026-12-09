//! Split views as the tabs show them (`state/splits.ts`): a split's tabs sit
//! together and move as one piece.

use std::sync::Arc;

use merlin_protocol::Tab;

/// Tabs in order, each split view's tabs together as one unit.
pub fn tab_units(tabs: &[Arc<Tab>]) -> Vec<Vec<Arc<Tab>>> {
    let mut units: Vec<Vec<Arc<Tab>>> = Vec::new();
    for tab in tabs {
        match units.last_mut() {
            Some(last) if tab.split.is_some() && last[0].split == tab.split && last[0].pinned == tab.pinned => {
                last.push(tab.clone())
            }
            _ => units.push(vec![tab.clone()]),
        }
    }
    units
}

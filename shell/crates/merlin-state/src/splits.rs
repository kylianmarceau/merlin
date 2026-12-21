//! Split views as the tabs show them (`state/splits.ts`): a split's tabs sit
//! together and move as one piece.

use std::sync::Arc;

use merlin_protocol::Tab;

/// Tabs in order, each split view's tabs together as one unit.
pub fn tab_units(tabs: &[Arc<Tab>]) -> Vec<Vec<Arc<Tab>>> {
    tab_slices(tabs).map(<[_]>::to_vec).collect()
}

/// Let the strip keep single tabs and pairs inline, without first allocating
/// a separate vector for every item.
pub(crate) fn tab_slices(tabs: &[Arc<Tab>]) -> impl Iterator<Item = &[Arc<Tab>]> {
    tabs.chunk_by(|a, b| a.split.is_some() && a.split == b.split && a.pinned == b.pinned)
}

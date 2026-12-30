//! Pinned tabs keep their page: a link to another site opens in a tab of its
//! own. Both engines ask here while the click waits, Chromium through
//! `route_link` and WebKit through `merlin_macos::webkit`, so what is needed
//! to answer is kept outside the app's own state, which may be in use.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use merlin_state::pinned::{PinnedHome, link_leaves};
use merlin_state::prefs::{PreferenceStore, SimpleKey};

type Homes = BTreeMap<String, PinnedHome>;

thread_local! {
    /// Each window's pinned tabs and where they were pinned.
    static HOMES: RefCell<HashMap<String, Homes>> = RefCell::new(HashMap::new());
}

/// The window's pinned tabs, after each change.
pub fn remember(window_id: &str, homes: &Homes) {
    HOMES.with_borrow_mut(|all| {
        if all.get(window_id) == Some(homes) || (homes.is_empty() && !all.contains_key(window_id)) {
            return;
        }
        if homes.is_empty() {
            all.remove(window_id);
        } else {
            all.insert(window_id.to_owned(), homes.clone());
        }
    });
}

/// The window closed.
pub fn forget(window_id: &str) {
    HOMES.with_borrow_mut(|all| all.remove(window_id));
}

/// Whether a link to `url`, clicked on `page` in the tab, opens beside it.
/// Never for a tab that isn't pinned.
pub fn leaves(tab_id: &str, page: &str, url: &str) -> bool {
    HOMES.with_borrow(|all| {
        let Some(home) = all.values().find_map(|homes| homes.get(tab_id)) else { return false };
        crate::platform::UserDefaults.read(SimpleKey::pinned_tabs_stay.key()).as_deref() != Some("off")
            && link_leaves(Some(&home.url), page, url)
    })
}

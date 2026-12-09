//! Pinned tabs' homes: the page each was pinned on (`state/pinned.ts`).

use merlin_protocol::Tab;

/// Where a pinned tab started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinnedHome {
    pub url: String,
    pub title: String,
}

/// The same page, give or take its fragment and a trailing slash.
fn same_page(a: &str, b: &str) -> bool {
    fn plain(url: &str) -> &str {
        let url = url.split_once('#').map_or(url, |(page, _)| page);
        url.strip_suffix('/').unwrap_or(url)
    }
    plain(a) == plain(b)
}

/// A pinned tab that has navigated away from where it was pinned.
pub fn away_from_home(tab: &Tab, home: Option<&PinnedHome>) -> bool {
    home.is_some_and(|home| !tab.url.is_empty() && !same_page(&tab.url, &home.url))
}

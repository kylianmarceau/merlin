//! Pinned tabs' homes: the page each was pinned on (`state/pinned.ts`).

use merlin_protocol::Tab;

use crate::sign_in::{looks_like_sign_in, same_site};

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

/// Whether a link clicked in a pinned tab opens in a tab of its own, so the
/// pinned one stays where it is. `page` is what the tab shows. Links on its
/// own site and back to its home stay, and so does signing in, which has to
/// end in the tab it began in.
pub fn link_leaves(home: Option<&str>, page: &str, url: &str) -> bool {
    let web = |url: &str| url.starts_with("https://") || url.starts_with("http://");
    web(page)
        && web(url)
        && !same_site(page, url)
        && !home.is_some_and(|home| same_site(home, url))
        && !looks_like_sign_in(url)
        && !looks_like_sign_in(page)
}

/// A pinned tab that has navigated away from where it was pinned.
pub fn away_from_home(tab: &Tab, home: Option<&PinnedHome>) -> bool {
    home.is_some_and(|home| !tab.url.is_empty() && !same_page(&tab.url, &home.url))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_to_other_sites_leave_a_pinned_tab_and_signing_in_does_not() {
        let home = Some("https://mail.example.com/inbox");
        let leaves = |page: &str, url: &str| link_leaves(home, page, url);
        assert!(leaves("https://mail.example.com/inbox/7", "https://news.example.org/story"));
        // Its own site, by any of its names.
        assert!(!leaves("https://mail.example.com/inbox", "https://mail.example.com/sent"));
        assert!(!leaves("https://mail.example.com/inbox", "https://docs.example.com/a"));
        // To sign in, on from there, and back.
        assert!(!leaves("https://mail.example.com/", "https://accounts.other.net/v3"));
        assert!(!leaves("https://accounts.other.net/v3", "https://help.third.org/"));
        assert!(!leaves("https://news.example.org/", "https://mail.example.com/"));
        // It is away from home, and the link goes further.
        assert!(leaves("https://news.example.org/", "https://third.org/"));
        assert!(link_leaves(None, "https://a.example/", "https://b.example/"));
        // Nothing to stay on, or nothing to open.
        assert!(!leaves("about:blank", "https://news.example.org/"));
        assert!(!leaves("https://mail.example.com/", "mailto:a@example.org"));
    }
}

//! The Library's rules (`library/Library.tsx`, `historyItems.ts`,
//! `bookmarkActions.ts`): plain data in, plain data out.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use merlin_protocol::{BookmarkItem, Download, HistoryItem};

/// How close two visits must be to read as one: a redirect, or a reload.
const SAME_VISIT_MS: f64 = 30.0 * 60.0 * 1000.0;

/// A reload or redirect folds into the newest visit that was displayed.
/// The same rule applies across the boundary between two history pages.
pub fn repeats_visit(last: &HistoryItem, item: &HistoryItem) -> bool {
    (last.time - item.time).abs() <= SAME_VISIT_MS
        && (last.url == item.url || (!item.title.is_empty() && last.title == item.title && last.domain == item.domain))
}

/// A day's heading: Today, Yesterday, or the long date. `day` and the
/// others are the local calendar days the platform names ("2026-12-10").
pub fn day_label(day: &str, today: &str, yesterday: &str, long: &str) -> String {
    if day == today {
        "Today".to_owned()
    } else if day == yesterday {
        "Yesterday".to_owned()
    } else {
        long.to_owned()
    }
}

/// How many visits a day's heading counts.
pub fn visits(count: usize) -> String {
    if count == 1 { "1 visit".to_owned() } else { format!("{count} visits") }
}

/// Something a bookmark row can do without a pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookmarkAction {
    MoveUp,
    MoveDown,
    Edit,
    Delete,
}

/// What can be done to a bookmark row without a pointer, in the order its
/// buttons show: move up and down (not in search results, which have no
/// order to change, and not past either end), edit and delete. A row
/// Chromium won't let anyone change (the bar and other managed folders)
/// has none. Each comes with its label.
pub fn bookmark_row_actions(item: &BookmarkItem, index: usize, count: usize, searching: bool) -> Vec<(BookmarkAction, String)> {
    if !item.editable {
        return Vec::new();
    }
    let name = bookmark_name(item);
    let mut actions = Vec::new();
    if !searching && index > 0 {
        actions.push((BookmarkAction::MoveUp, "Move Up".to_owned()));
    }
    if !searching && index + 1 < count {
        actions.push((BookmarkAction::MoveDown, "Move Down".to_owned()));
    }
    actions.push((BookmarkAction::Edit, if item.folder { format!("Rename {name}") } else { format!("Edit {name}") }));
    actions.push((BookmarkAction::Delete, format!("Delete {name}")));
    actions
}

/// A bookmark's name in a list: its title, else its address.
pub fn bookmark_name(item: &BookmarkItem) -> String {
    if !item.title.is_empty() {
        item.title.clone()
    } else {
        item.url.clone().filter(|u| !u.is_empty()).unwrap_or_else(|| "Untitled".to_owned())
    }
}

/// A bookmark row's detail: a folder's count, or the site and where it is.
pub fn bookmark_detail(item: &BookmarkItem) -> String {
    if item.folder {
        format!("{} items", item.count.unwrap_or(0.0) as i64)
    } else {
        [item.domain.as_deref(), item.r#where.as_deref()]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// Where Chromium is asked to move the bookmark at `index` one place up
/// (`delta` -1) or down: its Move index counts the moved node's old place.
pub fn move_target(index: usize, delta: i32) -> i64 {
    let index = index as i64;
    (if delta < 0 { index - 1 } else { index + 2 }).max(0)
}

/// Ask for one extra result to distinguish an exact page from a partial list.
/// The next page starts after the last *displayed* ID, even during live updates.
pub const DOWNLOAD_PAGE: usize = 100;

#[derive(Debug, Default)]
pub struct DownloadPages {
    rows: Vec<Arc<Download>>,
    pub more: bool,
}

impl DownloadPages {
    pub fn cursor(&self) -> Option<String> {
        self.rows.last().map(|d| d.id.clone())
    }

    pub fn receive(&mut self, mut rows: Vec<Download>, append: bool) {
        // An older engine may ignore the cursor and return the complete
        // history. Even exactly one page plus one item must terminate.
        let repeated = append && rows.first().zip(self.rows.first()).is_some_and(|(new, old)| new.id == old.id);
        if !append || repeated {
            self.rows.clear();
        }
        self.more = !repeated && rows.len() == DOWNLOAD_PAGE + 1;
        if self.more {
            rows.pop();
        }
        self.rows.extend(rows.into_iter().map(Arc::new));
    }

    /// Keep the most recent progress values without cloning file names and paths.
    pub fn shown(&self, live: &[Arc<Download>], query: &str) -> Vec<Arc<Download>> {
        let fresh: HashMap<_, _> = live.iter().map(|d| (d.id.as_str(), d)).collect();
        let known: HashSet<_> = self.rows.iter().map(|d| d.id.as_str()).collect();
        let q = query.trim().to_lowercase();
        live.iter()
            .filter(|d| !known.contains(d.id.as_str()))
            .chain(self.rows.iter().map(|d| fresh.get(d.id.as_str()).copied().unwrap_or(d)))
            .filter(|d| {
                q.is_empty() || format!("{} {}", d.name, d.url.as_deref().unwrap_or_default()).to_lowercase().contains(&q)
            })
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use merlin_protocol::DownloadState;

    fn visit(url: &str, title: &str, minutes: f64) -> HistoryItem {
        HistoryItem { url: url.into(), title: title.into(), domain: "example.com".into(), time: minutes * 60_000.0 }
    }

    #[test]
    fn repeat_visits_fold_into_the_newest() {
        let items = [
            visit("https://example.com/b", "Hay Wain", 100.0),
            visit("https://example.com/a", "Hay Wain", 95.0),
            visit("https://example.com/b", "Other", 50.0),
            visit("https://example.com/c", "", 49.0),
            visit("https://example.com/d", "", 48.0),
        ];
        let mut folded: Vec<&HistoryItem> = Vec::new();
        for item in &items {
            if !folded.last().is_some_and(|last| repeats_visit(last, item)) {
                folded.push(item);
            }
        }
        let urls: Vec<_> = folded.iter().map(|i| i.url.as_str()).collect();
        assert_eq!(urls, ["https://example.com/b", "https://example.com/b", "https://example.com/c", "https://example.com/d"]);
    }

    #[test]
    fn days_read_as_today_yesterday_or_their_date() {
        assert_eq!(day_label("2026-12-10", "2026-12-10", "2026-12-09", "Thursday, December 10"), "Today");
        assert_eq!(day_label("2026-12-09", "2026-12-10", "2026-12-09", "Wednesday, December 9"), "Yesterday");
        assert_eq!(day_label("2026-12-01", "2026-12-10", "2026-12-09", "Tuesday, December 1"), "Tuesday, December 1");
        assert_eq!(visits(1), "1 visit");
        assert_eq!(visits(3), "3 visits");
    }

    fn bookmark(editable: bool, folder: bool) -> BookmarkItem {
        BookmarkItem {
            id: "1".into(),
            title: "Docs".into(),
            folder,
            editable,
            count: Some(4.0),
            url: Some("https://docs.example".into()),
            domain: Some("docs.example".into()),
            r#where: Some("Bookmarks Bar".into()),
        }
    }

    #[test]
    fn a_bookmark_row_moves_only_within_its_folder() {
        let names = |actions: Vec<(BookmarkAction, String)>| actions.into_iter().map(|(a, _)| a).collect::<Vec<_>>();
        use BookmarkAction::*;
        assert_eq!(names(bookmark_row_actions(&bookmark(true, false), 0, 3, false)), [MoveDown, Edit, Delete]);
        assert_eq!(names(bookmark_row_actions(&bookmark(true, false), 1, 3, false)), [MoveUp, MoveDown, Edit, Delete]);
        assert_eq!(names(bookmark_row_actions(&bookmark(true, false), 2, 3, false)), [MoveUp, Edit, Delete]);
        assert_eq!(names(bookmark_row_actions(&bookmark(true, false), 1, 3, true)), [Edit, Delete]);
        assert!(bookmark_row_actions(&bookmark(false, false), 1, 3, false).is_empty());
        assert_eq!(bookmark_row_actions(&bookmark(true, true), 0, 1, false)[0].1, "Rename Docs");
        assert_eq!(move_target(0, -1), 0);
        assert_eq!(move_target(3, -1), 2);
        assert_eq!(move_target(3, 1), 5);
        assert_eq!(bookmark_detail(&bookmark(true, true)), "4 items");
        assert_eq!(bookmark_detail(&bookmark(true, false)), "docs.example · Bookmarks Bar");
    }

    fn download(id: &str, name: &str, received: f64) -> Download {
        Download {
            id: id.into(),
            name: name.into(),
            received,
            total: 100.0,
            state: DownloadState::Complete,
            status: None,
            detail: None,
            url: Some(format!("https://files.example/{name}")),
            path: None,
        }
    }

    #[test]
    fn download_page_lookahead_is_not_skipped_or_duplicated() {
        let mut pages = DownloadPages::default();
        pages.receive((1..=DOWNLOAD_PAGE + 1).map(|id| download(&id.to_string(), "file", 0.0)).collect(), false);
        assert!(pages.more);
        assert_eq!(pages.cursor().unwrap(), DOWNLOAD_PAGE.to_string());
        pages.receive(vec![download("101", "last", 0.0)], true);
        assert!(!pages.more);
        assert_eq!(pages.shown(&[], "").len(), DOWNLOAD_PAGE + 1);
        pages.receive(vec![], false);
        assert_eq!(pages.cursor(), None);
    }

    #[test]
    fn engines_without_cursors_do_not_repeat_the_same_page() {
        let mut pages = DownloadPages::default();
        let all: Vec<_> = (0..=DOWNLOAD_PAGE).map(|id| download(&id.to_string(), "file", 0.0)).collect();
        pages.receive(all.clone(), false);
        pages.receive(all, true);
        assert!(!pages.more);
        assert_eq!(pages.shown(&[], "").len(), DOWNLOAD_PAGE + 1);
    }

    #[test]
    fn live_downloads_come_first_and_replace_their_listed_copies() {
        let live = vec![Arc::new(download("3", "new.zip", 10.0)), Arc::new(download("2", "report.pdf", 100.0))];
        let all = vec![download("2", "report.pdf", 50.0), download("1", "old.dmg", 100.0)];
        let mut pages = DownloadPages::default();
        pages.receive(all, false);
        let merged = pages.shown(&live, "");
        let ids: Vec<_> = merged.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, ["3", "2", "1"]);
        assert_eq!(merged[1].received, 100.0);
        let found = pages.shown(&live, " FILES.example/OLD ");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "1");
    }
}

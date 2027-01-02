//! The Library's rules (`library/Library.tsx`, `historyItems.ts`,
//! `bookmarkActions.ts`): plain data in, plain data out.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use merlin_protocol::vocabulary::DownloadAction;
use merlin_protocol::{BookmarkItem, Call, Download, HistoryItem, Request};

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
        match item.count.unwrap_or(0.0) as i64 {
            1 => "1 item".to_owned(),
            count => format!("{count} items"),
        }
    } else {
        [item.domain.as_deref(), item.r#where.as_deref()]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// What has to be cut out of a list, and how many rows put in its place, for
/// `old` to become `new`: each range is in the list as the ones before it in
/// the answer have left it. A list drawn a part at a time keeps its place so.
pub fn list_changes<K: std::hash::Hash + Eq>(old: &[K], new: &[K]) -> Vec<(Range<usize>, usize)> {
    let (stays, known): (HashSet<&K>, HashSet<&K>) = (new.iter().collect(), old.iter().collect());
    let mut changes: Vec<(Range<usize>, usize)> = Vec::new();
    let (mut was, mut is, mut at) = (0, 0, 0);
    while was < old.len() || is < new.len() {
        let (mut cut, mut put) = (0, 0);
        while was < old.len() && !stays.contains(&old[was]) {
            (was, cut) = (was + 1, cut + 1);
        }
        while is < new.len() && !known.contains(&new[is]) {
            (is, put) = (is + 1, put + 1);
        }
        // Rows that only changed places: one goes, another comes.
        if (cut, put) == (0, 0) && was < old.len() && is < new.len() && old[was] != new[is] {
            (was, is, cut, put) = (was + 1, is + 1, 1, 1);
        } else if (cut, put) == (0, 0) {
            (was, is, at) = ((was + 1).min(old.len()), (is + 1).min(new.len()), at + 1);
            continue;
        }
        changes.push((at..at + cut, put));
        at += put;
    }
    changes
}

/// What was taken out of a list. It can be put back until the browser is
/// told, a few seconds later or as soon as the Library closes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Taken {
    /// Pages, by address.
    History(Vec<String>),
    /// Bookmarks and folders, by id.
    Bookmarks(Vec<String>),
    /// Downloads, by id; their files stay.
    Downloads(Vec<String>),
}

/// The most pages the browser forgets in one go.
const FORGETS: usize = 100;

impl Taken {
    pub fn keys(&self) -> &[String] {
        match self {
            Self::History(keys) | Self::Bookmarks(keys) | Self::Downloads(keys) => keys,
        }
    }

    /// Adds what was taken a moment later, if it is from the same list.
    /// Otherwise gives it back.
    pub fn join(&mut self, more: Self) -> Result<(), Self> {
        match (self, more) {
            (Self::History(all), Self::History(more))
            | (Self::Bookmarks(all), Self::Bookmarks(more))
            | (Self::Downloads(all), Self::Downloads(more)) => {
                all.extend(more);
                Ok(())
            }
            (_, more) => Err(more),
        }
    }

    /// What the browser is asked, a request at a time.
    pub fn requests(&self) -> Vec<Request> {
        match self {
            Self::History(urls) => urls.chunks(FORGETS).map(|urls| Request::HistoryRemove { urls: urls.to_vec() }).collect(),
            Self::Bookmarks(ids) => ids.iter().map(|id| Request::BookmarksRemove { id: id.clone() }).collect(),
            Self::Downloads(_) => Vec::new(),
        }
    }

    /// What is done at once, without an answer.
    pub fn calls(&self) -> Vec<Call> {
        match self {
            Self::Downloads(ids) => {
                ids.iter().map(|id| Call::DownloadsAct { download_id: id.clone(), action: DownloadAction::Forget }).collect()
            }
            _ => Vec::new(),
        }
    }
}

fn many(count: usize, one: &str, more: &str) -> String {
    if count == 1 { format!("1 {one}") } else { format!("{count} {more}") }
}

/// What the bar at the foot of a list says.
pub fn picked_words(count: usize) -> String {
    format!("{count} picked")
}

pub fn removed_words(count: usize) -> String {
    format!("{count} removed")
}

pub fn opened_words(count: usize) -> String {
    format!("Opened {}", many(count, "tab", "tabs"))
}

pub fn copied_words(count: usize) -> String {
    format!("Copied {}", many(count, "link", "links"))
}

/// More pages than this are only opened once it has been said how many.
pub const OPENS_AT_ONCE: usize = 20;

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

    /// Carries out `list_changes` on a list that only knows its rows' places.
    fn changed(old: &str, new: &str) -> Vec<(Range<usize>, usize)> {
        let split = |text: &str| text.chars().collect::<Vec<_>>();
        let (old, new) = (split(old), split(new));
        let changes = list_changes(&old, &new);
        let mut list: Vec<Option<char>> = old.iter().copied().map(Some).collect();
        for (range, put) in &changes {
            list.splice(range.clone(), std::iter::repeat_n(None, *put));
        }
        assert_eq!(list.len(), new.len(), "{changes:?}");
        for (row, want) in list.iter().zip(&new) {
            assert!(row.is_none_or(|row| row == *want), "{changes:?}");
        }
        changes
    }

    #[test]
    fn a_list_changes_only_where_its_rows_did() {
        assert_eq!(changed("abcde", "abcde"), []);
        assert_eq!(changed("abcde", "ade"), [(1..3, 0)]);
        assert_eq!(changed("abcde", "bd"), [(0..1, 0), (1..2, 0), (2..3, 0)]);
        assert_eq!(changed("abc", "abcxy"), [(3..3, 2)]);
        // A visit that was folded under one taken out comes up in its place.
        assert_eq!(changed("abc", "axc"), [(1..2, 1)]);
        assert_eq!(changed("", "ab"), [(0..0, 2)]);
        assert_eq!(changed("abcd", "acbd").len(), 2, "two that changed places");
    }

    #[test]
    fn what_was_taken_out_is_told_to_the_browser_in_its_own_portions() {
        let pages = |from: usize, to: usize| Taken::History((from..to).map(|n| n.to_string()).collect());
        let mut taken = pages(0, 130);
        assert_eq!(taken.join(pages(130, 205)), Ok(()));
        let sizes: Vec<usize> = taken
            .requests()
            .iter()
            .map(|request| if let Request::HistoryRemove { urls } = request { urls.len() } else { 0 })
            .collect();
        assert_eq!(sizes, [100, 100, 5]);
        let marks = Taken::Bookmarks(vec!["7".into(), "9".into()]);
        assert_eq!(taken.join(marks.clone()), Err(marks.clone()), "from another list");
        assert_eq!((marks.requests().len(), marks.calls().len()), (2, 0));
        let files = Taken::Downloads(vec!["a".into()]);
        assert_eq!((files.requests().len(), files.calls().len()), (0, 1));
    }

    #[test]
    fn the_bar_says_how_many() {
        assert_eq!((picked_words(1), removed_words(3)), ("1 picked".into(), "3 removed".into()));
        assert_eq!((opened_words(1), opened_words(4)), ("Opened 1 tab".into(), "Opened 4 tabs".into()));
        assert_eq!((copied_words(1), copied_words(2)), ("Copied 1 link".into(), "Copied 2 links".into()));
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

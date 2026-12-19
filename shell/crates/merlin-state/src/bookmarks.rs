//! Exporting bookmarks and filing an import's bar (`state/bookmarkExport.ts`,
//! `state/importedBar.ts`). "Saved" only ever follows a write that
//! succeeded.

use merlin_protocol::BookmarkView;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportOutcome {
    Cancelled,
    Saved(String),
    Failed(String),
}

/// The outcome of choosing a file (`Ok(None)` when the person cancelled)
/// and then, if one was chosen, having Chromium write it.
pub fn export_outcome(chosen: Result<Option<String>, String>, write: impl FnOnce(&str) -> Result<(), String>) -> ExportOutcome {
    match chosen {
        Err(error) => ExportOutcome::Failed(error),
        Ok(None) => ExportOutcome::Cancelled,
        Ok(Some(path)) => match write(&path) {
            Ok(()) => ExportOutcome::Saved(path),
            Err(error) => ExportOutcome::Failed(error),
        },
    }
}

const IDLE: &str = "To an HTML file that Chrome, Safari, Firefox and every other browser can import.";

/// The export row's detail text and error, for the last outcome.
pub fn export_status(outcome: Option<&ExportOutcome>) -> (String, Option<String>) {
    match outcome {
        Some(ExportOutcome::Saved(path)) => (format!("Saved to {}.", tilde(path)), None),
        Some(ExportOutcome::Failed(error)) => (IDLE.to_owned(), Some(error.clone())),
        _ => (IDLE.to_owned(), None),
    }
}

/// `/Users/name/…` as `~/…`.
fn tilde(path: &str) -> String {
    let Some(rest) = path.strip_prefix("/Users/") else { return path.to_owned() };
    match rest.find('/') {
        Some(0) => path.to_owned(),
        Some(slash) => format!("~{}", &rest[slash..]),
        None if !rest.is_empty() => "~".to_owned(),
        None => path.to_owned(),
    }
}

/// The bookmark requests filing an import uses.
#[allow(async_fn_in_trait)]
pub trait BookmarkRequests {
    /// A folder's contents; the root's for `None`.
    async fn folder(&self, folder_id: Option<&str>) -> Result<BookmarkView, String>;
    async fn move_to(&self, id: &str, parent_id: &str, index: usize) -> Result<(), String>;
    async fn remove(&self, id: &str) -> Result<(), String>;
}

/// Where imported bookmarks ended up, for the result line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookmarkPlace {
    Bar,
    Other,
}

/// The folder the importer files a source's bookmarks under
/// (`SetupImport.swift`).
pub fn import_folder(browser: &str) -> String {
    format!("Imported from {browser}")
}

const SOURCE_BAR: &str = "Bookmarks Bar";

/// Moves an import's bar onto an empty Bookmarks Bar, removing the folders
/// that leaves empty.
pub async fn place_imported_bar(request: &impl BookmarkRequests, browser: &str) -> Result<BookmarkPlace, String> {
    // The root lists the Bookmarks Bar first, then Other Bookmarks.
    let root = request.folder(None).await?;
    let mut folders = root.items.iter().filter(|item| item.folder);
    let (Some(bar), Some(other)) = (folders.next(), folders.next()) else { return Ok(BookmarkPlace::Other) };
    if !request.folder(Some(&bar.id)).await?.items.is_empty() {
        return Ok(BookmarkPlace::Other);
    }
    let name = import_folder(browser);
    let others = request.folder(Some(&other.id)).await?;
    let Some(folder) = others.items.iter().find(|item| item.folder && item.title == name) else {
        return Ok(BookmarkPlace::Other);
    };
    let inside = request.folder(Some(&folder.id)).await?;
    let Some(source_bar) = inside.items.iter().find(|item| item.folder && item.title == SOURCE_BAR) else {
        return Ok(BookmarkPlace::Other);
    };
    let items = request.folder(Some(&source_bar.id)).await?.items;
    for (index, item) in items.iter().enumerate() {
        request.move_to(&item.id, &bar.id, index).await?;
    }
    request.remove(&source_bar.id).await?;
    if inside.items.len() == 1 {
        request.remove(&folder.id).await?;
    }
    Ok(BookmarkPlace::Bar)
}

/// At most this many bookmarks show in the sidebar; the rest are a click
/// away in the Library (`SidebarBookmarks.tsx`).
pub const SIDEBAR_ROWS: usize = 6;

/// From the bookmark root's folders: the Bookmarks Bar's ID, where the star
/// saves, and the first other folder with anything in it (Other Bookmarks),
/// shown after the bar's own bookmarks (`actions.bookmarksBar`).
pub fn bar_folders(root: &[merlin_protocol::BookmarkItem]) -> (Option<String>, Option<merlin_protocol::BookmarkItem>) {
    let mut folders = root.iter().filter(|item| item.folder);
    let bar = folders.next().map(|item| item.id.clone());
    let other = folders.find(|item| item.count.unwrap_or(0.0) > 0.0).cloned();
    (bar, other)
}

/// A bookmark's name, or what stands in for one.
pub fn bookmark_title(item: &merlin_protocol::BookmarkItem) -> String {
    [Some(item.title.as_str()), item.domain.as_deref(), item.url.as_deref()]
        .into_iter()
        .flatten()
        .find(|text| !text.is_empty())
        .unwrap_or("Bookmark")
        .to_owned()
}

/// Index a partially measured horizontal bookmark bar. Each offset is
/// the start of an item, plus one final offset just past the last gap.
/// Leave a viewport of overscan at each end. The scroll view can still
/// report its previous offset after deletions.
pub fn bar_range(offsets: &[f32], offset: f32, viewport: f32) -> std::ops::Range<usize> {
    let count = offsets.len().saturating_sub(1);
    let offset = offset.min((offsets.last().copied().unwrap_or_default() - viewport).max(0.0));
    let (left, right) = crate::visible_rows::band(offset, viewport);
    let first = offsets.partition_point(|&start| start <= left).saturating_sub(1).min(count);
    let last = offsets.partition_point(|&start| start < right).min(count);
    first..last
}

/// What VoiceOver says for a bookmark's row.
pub fn bookmark_label(item: &merlin_protocol::BookmarkItem) -> String {
    let title = bookmark_title(item);
    if item.folder { format!("{title} folder") } else { format!("Bookmark: {title}") }
}

/// The key a page's icon from the history is kept under, and whether the
/// history can have one for the address.
pub fn page_icon_key(url: &str) -> String {
    format!("page:{url}")
}

pub fn page_icon_loads(url: &str) -> bool {
    let scheme = url.split(':').next().unwrap_or_default().to_ascii_lowercase();
    url.contains(':') && matches!(scheme.as_str(), "http" | "https" | "file")
}

/// A bookmark's context menu (`actions.bookmarkMenu`).
pub fn bookmark_menu(item: &merlin_protocol::BookmarkItem) -> Vec<crate::tab_menu::Entry> {
    use crate::tab_menu::Entry;
    let mut entries = Vec::new();
    if item.url.is_some() {
        entries.extend([
            Entry::plain("open", "Open"),
            Entry::plain("tab", "Open in New Tab"),
            Entry::plain("copy", "Copy Address"),
            Entry::Separator,
        ]);
    }
    entries.push(Entry::plain("remove", "Delete").enabled(item.editable).destructive());
    entries
}

/// What a bookmark's menu item does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookmarkChoice {
    Open,
    OpenInNewTab,
    CopyAddress,
    Remove,
}

pub fn bookmark_choice(item: &merlin_protocol::BookmarkItem, id: &str) -> Option<BookmarkChoice> {
    let link = item.url.is_some();
    match id {
        "open" if link => Some(BookmarkChoice::Open),
        "tab" if link => Some(BookmarkChoice::OpenInNewTab),
        "copy" if link => Some(BookmarkChoice::CopyAddress),
        "remove" if item.editable => Some(BookmarkChoice::Remove),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_bookmarks_bar_draws_only_the_viewport_and_overscan() {
        let offsets: Vec<_> = (0..=10_000).map(|i| i as f32 * 50.0).collect();
        assert_eq!(super::bar_range(&offsets, 0.0, 100.0), 0..4);
        assert_eq!(super::bar_range(&offsets, 200.0, 100.0), 2..8);
        assert_eq!(super::bar_range(&offsets[..9], 5_000.0, 100.0), 4..8);
        assert_eq!(super::bar_range(&[0.0], 0.0, 100.0), 0..0);
    }

    fn mark(id: &str, title: &str, url: Option<&str>, count: Option<f64>) -> BookmarkItem {
        BookmarkItem {
            id: id.into(),
            title: title.into(),
            folder: url.is_none(),
            editable: true,
            count,
            url: url.map(str::to_owned),
            domain: None,
            r#where: None,
        }
    }

    #[test]
    fn the_sidebar_shows_the_bar_then_other_bookmarks_when_it_has_any() {
        let root = [
            mark("1", "Bookmarks bar", None, Some(2.0)),
            mark("2", "Other bookmarks", None, Some(0.0)),
            mark("3", "Mobile", None, Some(4.0)),
        ];
        let (bar, other) = bar_folders(&root);
        assert_eq!(bar.as_deref(), Some("1"));
        assert_eq!(other.map(|o| o.id), Some("3".to_owned()));
        assert_eq!(bar_folders(&root[..2]).1, None);
    }

    #[test]
    fn a_bookmark_is_named_by_its_title_domain_or_address() {
        let mut item = mark("5", "", Some("https://example.com/a"), None);
        assert_eq!(bookmark_title(&item), "https://example.com/a");
        item.domain = Some("example.com".into());
        assert_eq!(bookmark_label(&item), "Bookmark: example.com");
        assert_eq!(bookmark_label(&mark("6", "Work", None, Some(3.0))), "Work folder");
        assert!(page_icon_loads("HTTPS://example.com") && !page_icon_loads("chrome://version") && !page_icon_loads("example"));
    }

    #[test]
    fn a_bookmark_menu_offers_what_the_item_allows() {
        let link = mark("5", "A", Some("https://a.test/"), None);
        assert_eq!(bookmark_menu(&link).len(), 5);
        assert_eq!(bookmark_choice(&link, "tab"), Some(BookmarkChoice::OpenInNewTab));
        let mut folder = mark("6", "F", None, Some(1.0));
        assert_eq!(bookmark_menu(&folder).len(), 1);
        assert_eq!(bookmark_choice(&folder, "open"), None);
        folder.editable = false;
        assert_eq!(bookmark_choice(&folder, "remove"), None);
    }

    use std::cell::RefCell;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use merlin_protocol::BookmarkItem;

    use super::*;

    #[test]
    fn saved_only_follows_a_write_that_succeeded() {
        assert_eq!(export_outcome(Ok(None), |_| unreachable!()), ExportOutcome::Cancelled);
        assert_eq!(export_outcome(Err("no".into()), |_| unreachable!()), ExportOutcome::Failed("no".into()));
        assert_eq!(export_outcome(Ok(Some("/a".into())), |_| Err("full".into())), ExportOutcome::Failed("full".into()));
        assert_eq!(export_outcome(Ok(Some("/a".into())), |_| Ok(())), ExportOutcome::Saved("/a".into()));
        let (detail, error) = export_status(Some(&ExportOutcome::Saved("/Users/me/Desktop/b.html".into())));
        assert_eq!((detail.as_str(), error), ("Saved to ~/Desktop/b.html.", None));
        assert_eq!(export_status(Some(&ExportOutcome::Failed("full".into()))).1.as_deref(), Some("full"));
        assert_eq!(export_status(None).0, IDLE);
    }

    #[derive(Clone)]
    struct Node {
        id: String,
        title: String,
        children: Option<Vec<Node>>,
    }

    fn folder(id: &str, title: &str, children: Vec<Node>) -> Node {
        Node { id: id.into(), title: title.into(), children: Some(children) }
    }

    fn leaf(id: &str, title: &str) -> Node {
        Node { id: id.into(), title: title.into(), children: None }
    }

    /// A bookmark model in memory, answering the shell's bookmark requests.
    struct Model(RefCell<Node>);

    impl Model {
        fn new(bar: Vec<Node>, other: Vec<Node>) -> Self {
            Self(RefCell::new(folder(
                "",
                "All bookmarks",
                vec![folder("1", "Bookmarks bar", bar), folder("2", "Other bookmarks", other)],
            )))
        }

        fn find(&self, id: &str) -> Option<Node> {
            fn find(node: &Node, id: &str) -> Option<Node> {
                if node.id == id {
                    return Some(node.clone());
                }
                node.children.as_ref()?.iter().find_map(|child| find(child, id))
            }
            find(&self.0.borrow(), id)
        }

        fn titles(&self, id: &str) -> Vec<String> {
            self.find(id).unwrap().children.unwrap().into_iter().map(|node| node.title).collect()
        }

        fn edit<R>(&self, id: &str, change: impl FnOnce(&mut Node) -> R) -> Option<R> {
            fn walk<R>(node: &mut Node, id: &str, change: &mut Option<impl FnOnce(&mut Node) -> R>) -> Option<R> {
                if node.id == id {
                    return Some((change.take().unwrap())(node));
                }
                node.children.as_mut()?.iter_mut().find_map(|child| walk(child, id, change))
            }
            walk(&mut self.0.borrow_mut(), id, &mut Some(change))
        }

        fn parent_of(&self, id: &str) -> String {
            fn walk(node: &Node, id: &str) -> Option<String> {
                let children = node.children.as_ref()?;
                if children.iter().any(|child| child.id == id) {
                    return Some(node.id.clone());
                }
                children.iter().find_map(|child| walk(child, id))
            }
            walk(&self.0.borrow(), id).unwrap()
        }

        fn take(&self, id: &str) -> Node {
            let parent = self.parent_of(id);
            self.edit(&parent, |node| {
                let children = node.children.as_mut().unwrap();
                let at = children.iter().position(|child| child.id == id).unwrap();
                children.remove(at)
            })
            .unwrap()
        }
    }

    impl BookmarkRequests for Model {
        async fn folder(&self, folder_id: Option<&str>) -> Result<BookmarkView, String> {
            let node = self.find(folder_id.unwrap_or_default()).unwrap();
            let items = node
                .children
                .unwrap()
                .into_iter()
                .map(|child| BookmarkItem {
                    id: child.id,
                    title: child.title,
                    folder: child.children.is_some(),
                    editable: true,
                    count: None,
                    url: None,
                    domain: None,
                    r#where: None,
                })
                .collect();
            Ok(BookmarkView { path: Vec::new(), items, folder_id: node.id })
        }

        async fn move_to(&self, id: &str, parent_id: &str, index: usize) -> Result<(), String> {
            let node = self.take(id);
            self.edit(parent_id, |parent| parent.children.as_mut().unwrap().insert(index, node));
            Ok(())
        }

        async fn remove(&self, id: &str) -> Result<(), String> {
            self.take(id);
            Ok(())
        }
    }

    /// Runs a future the in-memory model finishes without waiting.
    fn ready<T>(future: impl Future<Output = T>) -> T {
        match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(value) => value,
            Poll::Pending => panic!("the model never waits"),
        }
    }

    fn imported() -> Vec<Node> {
        vec![folder(
            "10",
            &import_folder("Dia"),
            vec![folder("11", "Bookmarks Bar", vec![leaf("12", "Docs"), folder("13", "Work", vec![leaf("14", "Tracker")])])],
        )]
    }

    #[test]
    fn an_imported_bar_moves_onto_an_empty_bookmarks_bar_and_its_emptied_folders_go() {
        let model = Model::new(vec![], imported());
        assert_eq!(ready(place_imported_bar(&model, "Dia")), Ok(BookmarkPlace::Bar));
        assert_eq!(model.titles("1"), ["Docs", "Work"]);
        assert!(model.find("10").is_none());
        assert!(model.titles("2").is_empty());
    }

    #[test]
    fn a_bookmarks_bar_that_already_has_bookmarks_is_left_alone() {
        let model = Model::new(vec![leaf("5", "Mine")], imported());
        assert_eq!(ready(place_imported_bar(&model, "Dia")), Ok(BookmarkPlace::Other));
        assert_eq!(model.titles("1"), ["Mine"]);
        assert!(model.find("11").is_some());
    }

    #[test]
    fn the_source_folder_stays_when_it_holds_more_than_its_bar() {
        let mut other = imported();
        other[0].children.as_mut().unwrap().push(folder("20", "Bookmarks Menu", vec![leaf("21", "Menu item")]));
        let model = Model::new(vec![], other);
        assert_eq!(ready(place_imported_bar(&model, "Dia")), Ok(BookmarkPlace::Bar));
        assert_eq!(model.titles("10"), ["Bookmarks Menu"]);
    }
}

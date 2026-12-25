//! The Library (`library/Library.tsx`): history, bookmarks and downloads in
//! one sheet, a segment each. History comes a page at a time, by day;
//! bookmarks a folder at a time, with a path back up, and can be moved,
//! renamed, deleted and filed in new folders; downloads list every file,
//! not only the recent ones.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, AppContext as _, AsyncApp, Context, Entity, Focusable, ListAlignment, ListState, SharedString, Task, Window,
    div, prelude::*,
};
use merlin_protocol::validate::Answer;
use merlin_protocol::{BookmarkItem, BookmarkView, HistoryItem, Request};
use merlin_state::library::{
    BookmarkAction, DOWNLOAD_PAGE, DownloadPages, bookmark_detail, bookmark_name, bookmark_row_actions, day_label, move_target,
    repeats_visit, visits,
};
use merlin_state::store::Panel;
use merlin_theme::Role;
use merlin_theme::motion::{duration, presence};
use merlin_theme::tokens::{geometry, space};
use merlin_ui::button::{Button, ButtonSize, ButtonVariant, IconButton, IconButtonSize};
use merlin_ui::feedback::{NoticeTone, empty_state, notice, spinner};
use merlin_ui::field::{Field, FieldEvent, TextField};
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::leaving::{ROW_LEAVES, departing, use_held};
use merlin_ui::overlay::{Dialog, Sheet, SheetNav, SheetSection, dialog_theme};
use merlin_ui::press::Interaction;
use merlin_ui::rows::{ListRow, RowAction, RowKey, RunAction};
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, pt, text, theme};

use crate::model::WindowModel;
use crate::sidebar_bookmarks::page_icon;

/// The keys a focused bookmark row answers to.
const MOVE_UP: RowKey = RowKey { key: "up", cmd: false, alt: true, shift: false, ctrl: false };
const MOVE_DOWN: RowKey = RowKey { key: "down", cmd: false, alt: true, shift: false, ctrl: false };
const REMOVE: RowKey = RowKey { key: "backspace", cmd: true, alt: false, shift: false, ctrl: false };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    History,
    Bookmarks,
    Downloads,
}

impl Section {
    fn id(self) -> &'static str {
        match self {
            Self::History => "history",
            Self::Bookmarks => "bookmarks",
            Self::Downloads => "downloads",
        }
    }

    fn of(panel: Option<Panel>) -> Option<Self> {
        match panel {
            Some(Panel::History) => Some(Self::History),
            Some(Panel::Bookmarks) => Some(Self::Bookmarks),
            Some(Panel::Downloads) => Some(Self::Downloads),
            _ => None,
        }
    }
}

/// A bookmark being edited, or a folder being made.
#[derive(Clone, Debug)]
enum Editing {
    NewFolder,
    Item(BookmarkItem),
}

/// What the sheet has read, and how reading went. Fresh each time it opens.
#[derive(Default)]
pub struct LibraryData {
    history_text: String,
    history: Vec<HistoryItem>,
    history_rows: Vec<HistoryRow>,
    history_list: Rows,
    last_heading: Option<usize>,
    history_done: bool,
    history_loading: bool,
    history_error: Option<String>,
    /// Each new search outdates the answers still on their way.
    generation: u64,

    folder_id: Option<String>,
    folder: Option<Rc<BookmarkView>>,
    bookmark_list: Rows,
    folder_error: Option<String>,
    bookmark_text: String,
    results: Option<Rc<BookmarkView>>,
    search_error: Option<String>,
    editing: Option<Editing>,
    busy: bool,
    action_error: Option<String>,

    downloads: Option<DownloadPages>,
    downloads_text: String,
    downloads_generation: u64,
    downloads_list: Rows,
    downloads_loading: bool,
    downloads_error: Option<String>,
    /// The snapshot's downloads the full list was last read for.
    live_ids: Option<String>,

    /// Visits (by address) and bookmarks (by id) taken out, and when: they
    /// slide off, and are dropped once they have.
    leaving: HashMap<String, Instant>,

    history_debounce: Option<Task<()>>,
    bookmark_debounce: Option<Task<()>>,
}

pub struct Library {
    section: Section,
    /// Open last frame, and the panel it was opened as.
    open: Option<Panel>,
    /// Its data is to be let go once it has gone.
    filled: bool,
    pub history_field: Entity<TextField>,
    pub bookmarks_field: Entity<TextField>,
    pub downloads_field: Entity<TextField>,
    pub name_field: Entity<TextField>,
    pub address_field: Entity<TextField>,
    data: Entity<LibraryData>,
}

impl std::fmt::Debug for Library {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Library").field("section", &self.section).field("open", &self.open).finish_non_exhaustive()
    }
}

type Data = Entity<LibraryData>;

enum HistoryRow {
    Day { key: String, long: String, count: usize },
    Visit { index: usize, time: String },
}

impl LibraryData {
    /// How long ago a visit or bookmark was taken out.
    fn left(&self, key: &str) -> Option<Duration> {
        self.leaving.get(key).map(Instant::elapsed)
    }

    /// How long ago the last of a day's visits was taken out, once none stay.
    fn day_left(&self, heading: usize) -> Option<Duration> {
        self.history_rows[heading + 1..]
            .iter()
            .map_while(|row| match row {
                HistoryRow::Visit { index, .. } => Some(self.left(&self.history[*index].url)),
                HistoryRow::Day { .. } => None,
            })
            .try_fold(Duration::MAX, |least, left| Some(least.min(left?)))
            .filter(|_| !self.leaving.is_empty())
    }

    /// Index only the new visits. Keep the original data so deleting one URL
    /// can reveal visits previously folded under it as redirects.
    fn index_history(&mut self, start: usize) {
        if start == 0 {
            self.history_rows.clear();
            self.last_heading = None;
        }
        let mut dates = merlin_macos::dates::HistoryDates::default();
        for (index, item) in self.history.iter().enumerate().skip(start) {
            if let Some(HistoryRow::Visit { index: last, .. }) = self.history_rows.last()
                && repeats_visit(&self.history[*last], item)
            {
                continue;
            }
            let key = dates.day_key(item.time);
            if let Some(HistoryRow::Day { key: current, count, .. }) =
                self.last_heading.and_then(|i| self.history_rows.get_mut(i))
                && *current == key
            {
                *count += 1;
            } else {
                self.last_heading = Some(self.history_rows.len());
                self.history_rows.push(HistoryRow::Day { key, long: dates.long_day(item.time), count: 1 });
            }
            self.history_rows.push(HistoryRow::Visit { index, time: dates.time_of_day(item.time) });
        }
    }
}

/// Reads a page of history: the newest, or the one older than `before`.
fn load_history(data: &Data, model: &Entity<WindowModel>, before: Option<f64>, cx: &mut App) {
    let (text, mine) = data.update(cx, |d, cx| {
        if before.is_none() {
            d.generation += 1;
        }
        d.history_loading = true;
        cx.notify();
        (d.history_text.clone(), d.generation)
    });
    let answer = model.read(cx).engine().clone().request(&Request::HistorySearch { text, before }, cx);
    let data = data.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        data.update(cx, |d, cx| {
            if d.generation != mine {
                return;
            }
            d.history_loading = false;
            match answer {
                Ok(Answer::History(page)) => {
                    if before.is_some() {
                        let start = d.history.len();
                        d.history.extend(page.items);
                        d.index_history(start);
                    } else {
                        d.history = page.items;
                        d.history_list = Rows::default();
                        d.index_history(0);
                    }
                    d.history_done = page.done;
                    d.history_error = None;
                }
                Ok(other) => d.history_error = Some(format!("history.search answered {other:?}")),
                Err(error) => d.history_error = Some(error.0),
            }
            cx.notify();
        });
    })
    .detach();
}

/// A row as wide as its list; a `gpui::list` item is otherwise only as wide
/// as what it holds.
fn list_item(row: AnyElement) -> AnyElement {
    div().w_full().flex().flex_col().child(row).into_any_element()
}

/// Waits until what was taken out `since` has slid off.
async fn slid_off(since: Instant, still: bool, cx: &mut AsyncApp) {
    if let Some(left) = ROW_LEAVES.checked_sub(since.elapsed()).filter(|_| !still) {
        cx.background_executor().timer(left).await;
    }
}

/// Takes `key` out of its list, on its way from now.
fn take_out(data: &Data, key: &str, cx: &mut App) -> Instant {
    let now = Instant::now();
    data.update(cx, |d, cx| {
        d.leaving.insert(key.to_owned(), now);
        cx.notify();
    });
    now
}

fn remove_history(data: &Data, model: &Entity<WindowModel>, url: String, cx: &mut App) {
    let (since, still) = (take_out(data, &url, cx), theme(cx).reduce_motion);
    let answer = model.read(cx).engine().clone().request(&Request::HistoryRemove { urls: vec![url.clone()] }, cx);
    let data = data.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        if answer.is_ok() {
            slid_off(since, still, cx).await;
        }
        data.update(cx, |d, cx| {
            d.leaving.remove(&url);
            match answer {
                Ok(_) => {
                    d.history.retain(|i| i.url != url);
                    d.index_history(0);
                }
                Err(error) => d.history_error = Some(error.0),
            }
            cx.notify();
        });
    })
    .detach();
}

/// Reads the folder showing, and runs the search again if there is one.
fn refresh_bookmarks(data: &Data, model: &Entity<WindowModel>, cx: &mut App) {
    let folder_id = data.read(cx).folder_id.clone();
    let answer = model.read(cx).engine().clone().request(&Request::BookmarksFolder { folder_id: folder_id.clone() }, cx);
    let reading = data.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        reading.update(cx, |d, cx| {
            if d.folder_id != folder_id {
                return;
            }
            match answer {
                Ok(Answer::Bookmarks(view)) => {
                    d.folder = Some(Rc::new(view));
                    d.folder_error = None;
                }
                Ok(other) => d.folder_error = Some(format!("bookmarks.folder answered {other:?}")),
                Err(error) => d.folder_error = Some(error.0),
            }
            cx.notify();
        });
    })
    .detach();
    search_bookmarks(data, model, cx);
}

fn search_bookmarks(data: &Data, model: &Entity<WindowModel>, cx: &mut App) {
    let text = data.read(cx).bookmark_text.clone();
    if text.is_empty() {
        data.update(cx, |d, cx| {
            d.results = None;
            d.search_error = None;
            cx.notify();
        });
        return;
    }
    let answer = model.read(cx).engine().clone().request(&Request::BookmarksSearch { text: text.clone() }, cx);
    let data = data.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        data.update(cx, |d, cx| {
            if d.bookmark_text != text {
                return;
            }
            match answer {
                Ok(Answer::Bookmarks(view)) => {
                    d.results = Some(Rc::new(view));
                    d.search_error = None;
                }
                Ok(other) => d.search_error = Some(format!("bookmarks.search answered {other:?}")),
                Err(error) => {
                    d.results = None;
                    d.search_error = Some(error.0);
                }
            }
            cx.notify();
        });
    })
    .detach();
}

/// Changes the bookmarks with `request`; on success the editor closes and
/// the list is read again, once a bookmark taken out has slid off.
fn mutate(data: &Data, model: &Entity<WindowModel>, request: Request, cx: &mut App) {
    if data.read(cx).busy {
        return;
    }
    let still = theme(cx).reduce_motion;
    let taken = match &request {
        Request::BookmarksRemove { id } => Some((id.clone(), take_out(data, id, cx))),
        _ => None,
    };
    data.update(cx, |d, cx| {
        d.busy = true;
        d.action_error = None;
        cx.notify();
    });
    let answer = model.read(cx).engine().clone().request(&request, cx);
    let (data, model) = (data.clone(), model.clone());
    cx.spawn(async move |cx| {
        let answer = answer.await;
        let ok = answer.is_ok();
        data.update(cx, |d, cx| {
            d.busy = false;
            match answer {
                Ok(_) => d.editing = None,
                Err(error) => d.action_error = Some(error.0),
            }
            if let Some((id, _)) = taken.as_ref().filter(|_| !ok) {
                d.leaving.remove(id);
            }
            cx.notify();
        });
        if let Some((_, since)) = taken {
            slid_off(since, still, cx).await;
            // Another on its way reads the list again itself.
            if data.read_with(cx, |d, _| d.leaving.values().any(|other| *other > since)) {
                return;
            }
        }
        if ok {
            cx.update(|cx| refresh_bookmarks(&data, &model, cx));
        }
    })
    .detach();
}

/// Keep the same scroll anchor while appending rows or updating progress.
#[derive(Default)]
struct Rows(Option<ListState>);

impl Rows {
    fn state(&mut self, count: usize) -> ListState {
        let state = self.0.get_or_insert_with(|| ListState::new(count, ListAlignment::Top, pt(geometry::ROW_TALL)));
        let old = state.item_count();
        if old != count {
            let common = old.min(count);
            state.splice(common..old, count - common);
        }
        state.clone()
    }
}

/// Search the full download history in Chromium, a page at a time.
fn load_downloads(data: &Data, model: &Entity<WindowModel>, append: bool, cx: &mut App) {
    let (mine, query, after_id) = data.update(cx, |d, cx| {
        d.downloads_generation += 1;
        d.downloads_loading = true;
        d.downloads_error = None;
        let after = if append { d.downloads.as_ref().and_then(DownloadPages::cursor) } else { None };
        cx.notify();
        (d.downloads_generation, d.downloads_text.clone(), after)
    });
    let request = Request::DownloadsPage { page_size: DOWNLOAD_PAGE + 1, after_id, query };
    let answer = model.read(cx).engine().clone().request(&request, cx);
    let data = data.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        data.update(cx, |d, cx| {
            if d.downloads_generation != mine {
                return;
            }
            d.downloads_loading = false;
            match answer {
                Ok(Answer::Downloads(rows)) => {
                    d.downloads.get_or_insert_with(DownloadPages::default).receive(rows, append);
                }
                Ok(other) => d.downloads_error = Some(format!("downloads.list answered {other:?}")),
                Err(error) => d.downloads_error = Some(error.0),
            }
            cx.notify();
        });
    })
    .detach();
}

/// A list that could not be read: says so, unlike an empty one, and offers to try again.
fn load_failed(what: &str, error: String, retry: impl Fn(&mut App) + 'static, window: &mut Window, cx: &mut App) -> AnyElement {
    let action =
        Button::new(SharedString::from(format!("library-retry-{what}")), "Try Again").on_click(move |_, _, cx| retry(cx));
    empty_state(
        "exclamationmark.triangle",
        format!("Couldn’t load {what}"),
        Some(error.into()),
        Some(action.into_any_element()),
        window,
        cx,
    )
    .into_any_element()
}

/// The search field and actions under the Library's title.
fn header(field: &Entity<TextField>, actions: Option<AnyElement>) -> AnyElement {
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::SM))
        .px(pt(space::LG + space::XS))
        .pb(pt(space::MD))
        .child(div().flex_1().min_w_0().child(Field::new(field.clone()).icon("magnifyingglass")))
        .children(actions.map(|action| div().flex_none().child(action)))
        .into_any_element()
}

/// Opens `url` in a new tab and puts the Library away.
fn open_url(model: &Entity<WindowModel>, url: String, cx: &mut App) {
    model.update(cx, |model, cx| {
        model.new_tab(Some(url), cx);
        model.close_panel(cx);
    });
}

impl Library {
    pub fn new(cx: &mut App) -> Self {
        let field =
            |placeholder: &'static str, cx: &mut App| cx.new(|cx| TextField::new(placeholder, cx).with_label(placeholder));
        Self {
            section: Section::History,
            open: None,
            filled: false,
            history_field: field("Search history", cx),
            bookmarks_field: field("Search bookmarks", cx),
            downloads_field: field("Search downloads", cx),
            name_field: cx.new(|cx| TextField::new("", cx).with_label("Name")),
            address_field: cx.new(|cx| TextField::new("", cx).with_label("Address")),
            data: cx.new(|_| LibraryData::default()),
        }
    }

    /// Starts a section's reading the first time it shows.
    fn show(&mut self, section: Section, model: &Entity<WindowModel>, cx: &mut App) {
        self.section = section;
        let data = self.data.clone();
        match section {
            Section::History if data.read(cx).generation == 0 => load_history(&data, model, None, cx),
            Section::Bookmarks if data.read(cx).folder.is_none() && data.read(cx).folder_error.is_none() => {
                refresh_bookmarks(&data, model, cx)
            }
            _ => {}
        }
    }

    pub fn render<T>(&mut self, model: &Entity<WindowModel>, window: &mut Window, cx: &mut Context<T>) -> AnyElement {
        let panel = model.read(cx).state().panel;
        let section = Section::of(panel);
        let open = section.is_some();
        if panel != self.open {
            if self.open.is_none() && open {
                // Outstanding replies can only reach the old entity, never a
                // later opening of this sheet.
                self.data = cx.new(|_| LibraryData::default());
                for field in [&self.history_field, &self.bookmarks_field, &self.downloads_field] {
                    field.update(cx, |f, cx| f.set_text("", cx));
                }
            }
            if let Some(section) = section {
                self.show(section, model, cx);
            }
            self.open = panel.filter(|_| open);
        }
        let theme = theme(cx);
        let height = f32::from(window.viewport_size().height);
        let running = model
            .read(cx)
            .snapshot()
            .map_or(0, |s| s.downloads.iter().filter(|d| d.state == merlin_protocol::DownloadState::Progress).count());
        let sections = vec![
            SheetSection { id: "history".into(), label: "History".into(), icon: "clock".into(), badge: None },
            SheetSection { id: "bookmarks".into(), label: "Bookmarks".into(), icon: "bookmark".into(), badge: None },
            SheetSection {
                id: "downloads".into(),
                label: "Downloads".into(),
                icon: "arrow.down.to.line".into(),
                badge: (running > 0).then(|| running.to_string().into()),
            },
        ];
        let held = use_held("library-held", open.then_some(()), presence::SHEET.exit, theme.reduce_motion, window, cx);
        if held.is_none() && std::mem::take(&mut self.filled) {
            // Release large folders as soon as the sheet has gone.
            self.data = cx.new(|_| LibraryData::default());
        }
        self.filled |= open;
        let close = model.clone();
        let picked = model.clone();
        let mut sheet = Sheet::new("library", "Library", open, height, move |_, cx| {
            close.update(cx, |model, cx| model.close_panel(cx));
        })
        .leaving(held.is_some_and(|held| held.leaving))
        .nav(SheetNav::Segments)
        .sections(sections, self.section.id(), move |id, _, cx| {
            let panel = match id.as_ref() {
                "bookmarks" => Panel::Bookmarks,
                "downloads" => Panel::Downloads,
                _ => Panel::History,
            };
            picked.update(cx, |model, cx| model.update_state(cx, |state| state.panel = Some(panel)));
        });
        match self.section {
            Section::History => {
                let action = model.clone();
                sheet = sheet.footer(footer(
                    "History stays on this Mac.",
                    Some((
                        "Clear browsing data…",
                        Rc::new(move |cx: &mut App| {
                            let answer = action
                                .read(cx)
                                .engine()
                                .clone()
                                .request(&Request::SettingsOpenPage { key: "clear-data".into() }, cx);
                            let model = action.clone();
                            cx.spawn(async move |cx| {
                                let result = answer.await;
                                model.update(cx, |model, cx| match result {
                                    Err(error) => model.fail(error.0, cx),
                                    Ok(_) if model.state().panel == Some(Panel::History) => model.close_panel(cx),
                                    _ => {}
                                });
                            })
                            .detach();
                        }),
                    )),
                    &theme,
                ));
            }
            Section::Bookmarks => {
                let note = format!(
                    "On a bookmark: {} {} moves it, {} deletes it.",
                    MOVE_UP.glyphs(),
                    MOVE_DOWN.glyphs(),
                    REMOVE.glyphs()
                );
                sheet = sheet.footer(footer(&note, None, &theme));
            }
            Section::Downloads => {}
        }
        if held.is_some() {
            let body = match self.section {
                Section::History => self.history(model, window, cx),
                Section::Bookmarks => self.bookmarks(model, window, cx),
                Section::Downloads => self.downloads(model, window, cx),
            };
            sheet = sheet.child(div().size_full().flex().flex_col().child(body));
        }
        let editor = self.editor(model, window, cx);
        div().absolute().inset_0().child(sheet).child(editor).into_any_element()
    }

    fn history<T>(&mut self, model: &Entity<WindowModel>, window: &mut Window, cx: &mut Context<T>) -> AnyElement {
        let theme = theme(cx);
        let data = self.data.clone();
        let (count, done, loading, error, query, before) = {
            let d = data.read(cx);
            (
                d.history_rows.len(),
                d.history_done,
                d.history_loading,
                d.history_error.clone(),
                d.history_text.clone(),
                d.history.last().map(|i| i.time),
            )
        };
        let mut list: Vec<AnyElement> = Vec::new();
        if let Some(error) = error.clone() {
            if count == 0 && !loading {
                let (retry, retry_model) = (data.clone(), model.clone());
                list.push(load_failed("history", error, move |cx| load_history(&retry, &retry_model, None, cx), window, cx));
            } else if count > 0 {
                list.push(notice("history-error", NoticeTone::Error, error, window, cx).into_any_element());
            }
        }
        if !loading && count == 0 && error.is_none() {
            let (title, detail) = if query.is_empty() {
                ("No history yet", "Pages you visit appear here.")
            } else {
                ("Nothing matches", "Try other words.")
            };
            list.push(empty_state("clock", title, Some(detail.into()), None, window, cx).into_any_element());
        }
        let footer = loading || (!done && count > 0);
        let rows = data.update(cx, |d, _| d.history_list.state(count + usize::from(footer)));
        let row_model = model.clone();
        let mut dates = merlin_macos::dates::HistoryDates::default();
        let scroll = gpui::list(rows, move |index, window, cx| match data.read(cx).history_rows.get(index) {
            Some(HistoryRow::Day { key, long, count }) => {
                let today = dates.day_key(now_ms());
                let yesterday = dates.day_key(now_ms() - 86_400_000.0);
                let left = data.read(cx).day_left(index);
                let id = gpui::ElementId::Name(format!("history-day-{key}").into());
                let heading = div()
                    .w_full()
                    .flex_none()
                    .flex()
                    .flex_row()
                    .px(pt(space::SM))
                    .pt(pt(space::MD))
                    .pb(pt(space::XS))
                    .child(div().flex_1().child(text(day_label(key, &today, &yesterday, long), TextVariant::Group, None, &theme)))
                    .child(text(visits(*count), TextVariant::Caption, Some(Role::TextTertiary), &theme));
                departing(id, left, theme.reduce_motion, heading, window, cx)
            }
            Some(HistoryRow::Visit { index, time }) => {
                let item = data.read(cx).history[*index].clone();
                let left = data.read(cx).left(&item.url);
                let row = Self::history_row(&data, &row_model, &item, time.clone(), window, cx);
                let id = gpui::ElementId::Name(format!("history-off-{}-{}", item.url, item.time).into());
                departing(id, left, theme.reduce_motion, row, window, cx)
            }
            None if loading => {
                div().flex().justify_center().p(pt(space::MD)).child(spinner("history-loading", false)).into_any_element()
            }
            None => {
                let (more, more_model) = (data.clone(), row_model.clone());
                Button::new("history-older", "Show Older")
                    .variant(ButtonVariant::Ghost)
                    .on_click(move |_, _, cx| load_history(&more, &more_model, before, cx))
                    .into_any_element()
            }
        })
        .size_full()
        .px(pt(space::MD))
        .pb(pt(space::XL));
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(header(&self.history_field, None))
            .children(list)
            .child(div().id("library-history").flex_1().min_h_0().child(scroll))
            .into_any_element()
    }

    /// A visit: when, what and where, with a remove button on hover.
    fn history_row(
        data: &Data,
        model: &Entity<WindowModel>,
        item: &HistoryItem,
        time: String,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let theme = theme(cx);
        let id = gpui::ElementId::Name(format!("history-{}-{}", item.url, item.time).into());
        let interaction = Interaction::of(&id, window, cx);
        let scope = window.use_keyed_state((id.clone(), "row-scope"), cx, |_, cx| cx.focus_handle()).read(cx).clone();
        let hovered = interaction.hovered(cx) || scope.contains_focused(window, cx);
        let title = if item.title.is_empty() { item.url.clone() } else { item.title.clone() };
        let (open_model, url) = (model.clone(), item.url.clone());
        let (data, remove_model, remove_url) = (data.clone(), model.clone(), item.url.clone());
        let row = div()
            .id(id)
            .track_focus(&scope)
            .w_full()
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .min_h(pt(geometry::ROW_TALL - space::XS))
            .radius(Radius::Row)
            .fill(if hovered { Role::FillHover } else { Role::FillTransparent }, &theme)
            .child(
                div()
                    .id(gpui::ElementId::Name(format!("history-open-{}-{}", item.url, item.time).into()))
                    .role(gpui::Role::Button)
                    .track_focus(&interaction.focus)
                    .aria_label(SharedString::from(if item.domain.is_empty() {
                        title.clone()
                    } else {
                        format!("{title}, {}", item.domain)
                    }))
                    .flex_1()
                    .min_w_0()
                    .self_stretch()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(pt(space::MD))
                    .px(pt(space::SM + space::HAIR))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| open_url(&open_model, url.clone(), cx))
                    .child(
                        div()
                            .w(pt(geometry::TIME_COLUMN))
                            .flex_none()
                            .child(text(time, TextVariant::Label, Some(Role::TextSecondary), &theme).weight(Weight::Regular)),
                    )
                    .child(page_icon(model, &item.url, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(text(title.clone(), TextVariant::Body, Some(Role::TabText), &theme).truncate()),
                    )
                    .child(
                        div().w(pt(geometry::HISTORY_HOST)).max_w(gpui::relative(0.33)).flex_none().child(
                            text(item.domain.clone(), TextVariant::Label, Some(Role::TextSecondary), &theme)
                                .weight(Weight::Regular)
                                .truncate(),
                        ),
                    ),
            )
            .child(
                div().w(pt(geometry::CONTROL)).flex_none().flex().items_center().when(!hovered, |slot| slot.opacity(0.0)).child(
                    IconButton::new(
                        gpui::ElementId::Name(format!("history-remove-{}-{}", item.url, item.time).into()),
                        format!("Remove {title} from history"),
                        "trash",
                    )
                    .size(IconButtonSize::Small)
                    .on_click(move |_, _, cx| remove_history(&data, &remove_model, remove_url.clone(), cx)),
                ),
            );
        interaction.watch_hover(row).into_any_element()
    }

    fn bookmarks<T>(&mut self, model: &Entity<WindowModel>, window: &mut Window, cx: &mut Context<T>) -> AnyElement {
        let theme = theme(cx);
        let data = self.data.clone();
        let (folder, results, query, folder_error, search_error, action_error) = {
            let d = data.read(cx);
            (
                d.folder.clone(),
                d.results.clone(),
                d.bookmark_text.clone(),
                d.folder_error.clone(),
                d.search_error.clone(),
                d.action_error.clone(),
            )
        };
        let searching = !query.is_empty();
        let view = if searching { results } else { folder.clone() };
        let load_error = if searching { search_error } else { folder_error };
        let new_folder = data.clone();
        let header = header(
            &self.bookmarks_field,
            Some(
                Button::new("library-new-folder", "New Folder")
                    .icon("folder.badge.plus")
                    .disabled(searching || view.is_none())
                    .on_click(move |_, _, cx| {
                        new_folder.update(cx, |d, cx| {
                            d.editing = Some(Editing::NewFolder);
                            cx.notify();
                        })
                    })
                    .into_any_element(),
            ),
        );
        let crumbs = (!searching).then_some(folder.as_ref()).flatten().map(|folder| {
            let last = folder.path.len().saturating_sub(1);
            let mut row = div()
                .id("library-bookmark-path")
                .max_h(pt(geometry::CONTROL_LARGE * 2.0 + space::SM))
                .overflow_y_scroll()
                .flex_none()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .px(pt(space::LG))
                .pb(pt(space::SM))
                .gap(pt(space::XS));
            for (i, crumb) in folder.path.iter().enumerate() {
                if i > 0 {
                    row = row.child(text("›", TextVariant::Body, Some(Role::TextTertiary), &theme));
                }
                let (go, go_model, id) = (data.clone(), model.clone(), (!crumb.id.is_empty()).then(|| crumb.id.clone()));
                row = row.child(
                    Button::new(gpui::ElementId::Name(format!("crumb-{}-{i}", crumb.id).into()), crumb.title.clone())
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Small)
                        .disabled(i == last)
                        .on_click(move |_, _, cx| {
                            go.update(cx, |d, _| {
                                d.folder_id = id.clone();
                                d.bookmark_list = Rows::default();
                            });
                            refresh_bookmarks(&go, &go_model, cx);
                        }),
                );
            }
            row
        });
        let mut list: Vec<AnyElement> = Vec::new();
        if let Some(error) = action_error {
            list.push(notice("bookmarks-action-error", NoticeTone::Error, error, window, cx).into_any_element());
        }
        match (&view, load_error) {
            (None, Some(error)) => {
                let (retry, retry_model) = (data.clone(), model.clone());
                let what = if searching { "search results" } else { "your bookmarks" };
                list.push(load_failed(what, error, move |cx| refresh_bookmarks(&retry, &retry_model, cx), window, cx));
            }
            (Some(_), Some(error)) => {
                list.push(notice("bookmarks-error", NoticeTone::Error, error, window, cx).into_any_element())
            }
            (None, None) => list.push(
                div().flex().justify_center().p(pt(space::MD)).child(spinner("bookmarks-loading", false)).into_any_element(),
            ),
            (Some(view), None) if view.items.is_empty() => list.push(
                empty_state(
                    "bookmark",
                    if searching { "No bookmarks match" } else { "This folder is empty" },
                    None,
                    None,
                    window,
                    cx,
                )
                .into_any_element(),
            ),
            _ => {}
        }
        let scroll = view.map(|view| {
            let count = view.items.len();
            let rows = data.update(cx, |d, _| d.bookmark_list.state(count));
            let row_model = model.clone();
            let search = self.bookmarks_field.clone();
            let scroll = gpui::list(rows, move |index, window, cx| {
                list_item(Self::bookmark_row(
                    &data,
                    &row_model,
                    search.clone(),
                    &view,
                    &view.items[index],
                    index,
                    count,
                    searching,
                    window,
                    cx,
                ))
            })
            .size_full()
            .px(pt(space::MD))
            .pb(pt(space::XL));
            div().id("library-bookmarks").flex_1().min_h_0().child(scroll)
        });
        div().size_full().flex().flex_col().child(header).children(crumbs).children(list).children(scroll).into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn bookmark_row(
        data: &Data,
        model: &Entity<WindowModel>,
        search: Entity<TextField>,
        view: &BookmarkView,
        item: &BookmarkItem,
        index: usize,
        count: usize,
        searching: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let theme = theme(cx);
        let run = |action: BookmarkAction| -> RunAction {
            let (data, model, item, parent) = (data.clone(), model.clone(), item.clone(), view.folder_id.clone());
            Rc::new(move |_, cx| match action {
                BookmarkAction::MoveUp | BookmarkAction::MoveDown => {
                    let delta = if action == BookmarkAction::MoveUp { -1 } else { 1 };
                    let request = Request::BookmarksMove {
                        id: item.id.clone(),
                        parent_id: parent.clone(),
                        index: move_target(index, delta),
                    };
                    mutate(&data, &model, request, cx);
                }
                BookmarkAction::Edit => data.update(cx, |d, cx| {
                    d.editing = Some(Editing::Item(item.clone()));
                    cx.notify();
                }),
                BookmarkAction::Delete => mutate(&data, &model, Request::BookmarksRemove { id: item.id.clone() }, cx),
            })
        };
        let actions: Vec<RowAction> = bookmark_row_actions(item, index, count, searching)
            .into_iter()
            .map(|(action, label)| RowAction {
                name: match action {
                    BookmarkAction::MoveUp => "moveUp",
                    BookmarkAction::MoveDown => "moveDown",
                    BookmarkAction::Edit => "edit",
                    BookmarkAction::Delete => "delete",
                },
                label: label.into(),
                key: match action {
                    BookmarkAction::MoveUp => Some(MOVE_UP),
                    BookmarkAction::MoveDown => Some(MOVE_DOWN),
                    BookmarkAction::Edit => None,
                    BookmarkAction::Delete => Some(REMOVE),
                },
                run: run(action),
            })
            .collect();
        let leading = if item.folder {
            icon("folder", Role::Accent, IconSize::Small, IconWeight::Regular, &theme, window, cx).into_any_element()
        } else {
            page_icon(model, item.url.as_deref().unwrap_or_default(), cx)
        };
        let key = |part: &str| gpui::ElementId::Name(format!("bookmark-{part}-{}", item.id).into());
        let button = |part: &str, label: String, symbol: &'static str, disabled: bool, action: BookmarkAction| {
            let go = run(action);
            IconButton::new(key(part), label, symbol)
                .size(IconButtonSize::Small)
                .disabled(disabled)
                .on_click(move |_, window, cx| go(window, cx))
                .into_any_element()
        };
        let hover = item.editable.then(|| {
            let name = bookmark_name(item);
            div()
                .flex()
                .flex_row()
                .when(!searching, |r| {
                    r.child(button("up", "Move up".into(), "arrow.up", index == 0, BookmarkAction::MoveUp)).child(button(
                        "down",
                        "Move down".into(),
                        "arrow.down",
                        index + 1 == count,
                        BookmarkAction::MoveDown,
                    ))
                })
                .child(button("edit", format!("Edit {name}"), "pencil", false, BookmarkAction::Edit))
                .child(button("delete", format!("Delete {name}"), "trash", false, BookmarkAction::Delete))
        });
        let (open, open_model, item_) = (data.clone(), model.clone(), item.clone());
        let mut row = ListRow::new(key("row"), bookmark_name(item))
            .detail(bookmark_detail(item))
            .leading(leading)
            .actions(actions)
            .on_click(move |_, _, cx| {
                if item_.folder {
                    search.update(cx, |field, cx| field.set_text("", cx));
                    open.update(cx, |d, _| {
                        d.bookmark_debounce = None;
                        d.folder_id = Some(item_.id.clone());
                        d.bookmark_list = Rows::default();
                        d.bookmark_text.clear();
                    });
                    refresh_bookmarks(&open, &open_model, cx);
                } else if let Some(url) = item_.url.clone() {
                    open_url(&open_model, url, cx);
                }
            });
        if let Some(hover) = hover {
            row = row.hover_trailing(hover);
        }
        if item.folder {
            row = row.trailing(text("›", TextVariant::Body, Some(Role::TextTertiary), &theme));
        }
        departing(key("off"), data.read(cx).left(&item.id), theme.reduce_motion, row, window, cx)
    }

    fn downloads<T>(&mut self, model: &Entity<WindowModel>, window: &mut Window, cx: &mut Context<T>) -> AnyElement {
        let data = self.data.clone();
        let live = model.read(cx).snapshot().map(|s| s.downloads.clone()).unwrap_or_default();
        // The snapshot carries running and recent downloads; the full
        // history comes on request, again whenever a download starts or
        // one is removed.
        let live_ids = live.iter().map(|d| d.id.as_str()).collect::<Vec<_>>().join(",");
        if data.read(cx).live_ids.as_deref() != Some(live_ids.as_str()) {
            data.update(cx, |d, _| d.live_ids = Some(live_ids));
            load_downloads(&data, model, false, cx);
        }
        let (shown, loaded, loading, error, more, searching) = {
            let d = data.read(cx);
            let empty = DownloadPages::default();
            let pages = d.downloads.as_ref().unwrap_or(&empty);
            (
                pages.shown(&live, &d.downloads_text),
                d.downloads.is_some(),
                d.downloads_loading,
                d.downloads_error.clone(),
                pages.more,
                !d.downloads_text.is_empty(),
            )
        };
        let mut list: Vec<AnyElement> = Vec::new();
        match &error {
            Some(error) if shown.is_empty() => {
                let (retry, retry_model) = (data.clone(), model.clone());
                list.push(load_failed(
                    "your downloads",
                    error.clone(),
                    move |cx| load_downloads(&retry, &retry_model, false, cx),
                    window,
                    cx,
                ));
            }
            Some(error) => list.push(
                div()
                    .px(pt(space::LG))
                    .pb(pt(space::SM))
                    .child(notice(
                        "downloads-error",
                        NoticeTone::Error,
                        format!("Older downloads couldn’t be loaded: {error}"),
                        window,
                        cx,
                    ))
                    .into_any_element(),
            ),
            None if loading && !loaded && shown.is_empty() => list.push(
                div().flex().justify_center().p(pt(space::MD)).child(spinner("downloads-loading", false)).into_any_element(),
            ),
            None if loaded && shown.is_empty() => {
                list.push(
                    empty_state(
                        "arrow.down.to.line",
                        if searching { "No downloads match" } else { "No downloads" },
                        (!searching).then(|| "Files you download appear here.".into()),
                        None,
                        window,
                        cx,
                    )
                    .into_any_element(),
                );
            }
            None => {}
        }
        let refresh: crate::downloads::OnRemoved = {
            let (data, model) = (data.clone(), model.clone());
            Rc::new(move |cx| load_downloads(&data, &model, false, cx))
        };
        let rows = data.update(cx, |d, _| d.downloads_list.state(shown.len() + usize::from(more)));
        let row_model = model.clone();
        let scroll = gpui::list(rows, move |index, window, cx| {
            if let Some(download) = shown.get(index) {
                let on_removed = (!live.iter().any(|item| item.id == download.id)).then(|| refresh.clone());
                return list_item(crate::downloads::download_row(&row_model, download.as_ref().clone(), on_removed, window, cx));
            }
            let (data, model) = (data.clone(), row_model.clone());
            Button::new("downloads-older", "Show Older")
                .variant(ButtonVariant::Ghost)
                .disabled(loading)
                .on_click(move |_, _, cx| load_downloads(&data, &model, true, cx))
                .into_any_element()
        })
        .size_full()
        .pb(pt(space::XL));
        let folder = model.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(header(
                &self.downloads_field,
                Some(
                    Button::new("library-open-folder", "Open Folder")
                        .icon("folder")
                        .on_click(move |_, _, cx| {
                            folder.update(cx, |model, cx| _ = model.run(merlin_protocol::Call::DownloadsOpenFolder {}, cx))
                        })
                        .into_any_element(),
                ),
            ))
            .children(list)
            .child(div().id("library-downloads").flex_1().min_h_0().child(scroll))
            .into_any_element()
    }

    /// Editing a bookmark, renaming a folder or making one.
    fn editor<T>(&mut self, model: &Entity<WindowModel>, window: &mut Window, cx: &mut Context<T>) -> AnyElement {
        let theme = dialog_theme(cx);
        let data = self.data.clone();
        let editing = data.read(cx).editing.clone();
        // Filled once, as each editing starts.
        let started = window.use_keyed_state("bookmark-editor-started", cx, |_, _| None::<String>);
        let key = editing.as_ref().map(|e| format!("{e:?}"));
        if *started.read(cx) != key {
            started.update(cx, |s, _| *s = key.clone());
            if let Some(editing) = &editing {
                let (title, url) = match editing {
                    Editing::NewFolder => (String::new(), String::new()),
                    Editing::Item(item) => (item.title.clone(), item.url.clone().unwrap_or_default()),
                };
                self.name_field.update(cx, |f, cx| f.set_text(title, cx));
                self.address_field.update(cx, |f, cx| f.set_text(url, cx));
                window.focus(&self.name_field.focus_handle(cx), cx);
            }
        }
        let held = use_held("bookmark-editor-held", editing, presence::DIALOG.exit, theme.reduce_motion, window, cx);
        let Some(held) = held else {
            return Dialog::new("bookmark-editor", "", false).into_any_element();
        };
        let (editing, leaving) = (Some(held.value), held.leaving);
        let (busy, error) = {
            let d = data.read(cx);
            (d.busy, d.action_error.clone())
        };
        let folder = match &editing {
            Some(Editing::Item(item)) => item.folder,
            _ => true,
        };
        let title = match &editing {
            Some(Editing::Item(item)) if item.folder => "Rename Folder",
            Some(Editing::Item(_)) => "Edit Bookmark",
            _ => "New Folder",
        };
        let name = self.name_field.read(cx).text().trim().to_owned();
        let url = self.address_field.read(cx).text().trim().to_owned();
        let valid = !name.is_empty() && (folder || !url.is_empty());
        let cancel = data.clone();
        let close = move |_: &mut Window, cx: &mut App| {
            cancel.update(cx, |d, cx| {
                d.editing = None;
                d.action_error = None;
                cx.notify();
            })
        };
        let close_button = close.clone();
        let (save_data, save_model, save_editing) = (data.clone(), model.clone(), editing.clone());
        let (name_field, address_field) = (self.name_field.clone(), self.address_field.clone());
        let save = move |cx: &mut App| {
            let title = name_field.read(cx).text().trim().to_owned();
            let url = address_field.read(cx).text().trim().to_owned();
            let parent = save_data.read(cx).folder.as_ref().map(|v| v.folder_id.clone());
            let request = match &save_editing {
                Some(Editing::Item(item)) => {
                    Request::BookmarksEdit { id: item.id.clone(), title, url: (!item.folder).then_some(url) }
                }
                _ => {
                    let Some(parent_id) = parent else { return };
                    Request::BookmarksCreateFolder { parent_id, title }
                }
            };
            mutate(&save_data, &save_model, request, cx);
        };
        let labelled = |label: &'static str, field: &Entity<TextField>| {
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(pt(Space::Xs.value()))
                .child(text(label, TextVariant::Label, Some(Role::TextSecondary), &theme))
                .child(Field::new(field.clone()))
        };
        let dialog = Dialog::new("bookmark-editor", title, !leaving)
            .leaving(leaving)
            .on_close(close)
            .dismiss_on_scrim(true)
            .action(Button::new("bookmark-editor-cancel", "Cancel").on_click(move |_, window, cx| close_button(window, cx)))
            .action(
                Button::new("bookmark-editor-save", "Save")
                    .variant(ButtonVariant::Primary)
                    .disabled(!valid || busy)
                    .on_click(move |_, _, cx| save(cx)),
            )
            .child(labelled("Name", &self.name_field))
            .when(!folder, |d| d.child(labelled("Address", &self.address_field)))
            .children(error.map(|e| notice("bookmark-editor-error", NoticeTone::Error, e, window, cx)));
        dialog.into_any_element()
    }

    /// Search as typing pauses, including items outside the loaded pages.
    pub fn on_search(&mut self, model: &Entity<WindowModel>, which: SearchField, event: &FieldEvent, cx: &mut App) {
        if !matches!(event, FieldEvent::Changed) {
            return;
        }
        let field = match which {
            SearchField::History => &self.history_field,
            SearchField::Bookmarks => &self.bookmarks_field,
            SearchField::Downloads => &self.downloads_field,
        };
        let typed = field.read(cx).text().trim().to_owned();
        let (data, model) = (self.data.clone(), model.clone());
        let task = cx.spawn(async move |cx| {
            cx.background_executor().timer(duration::SEARCH).await;
            cx.update(|cx| match which {
                SearchField::History => {
                    data.update(cx, |d, _| d.history_text = typed);
                    load_history(&data, &model, None, cx);
                }
                SearchField::Downloads => {
                    data.update(cx, |d, _| {
                        d.downloads_text = typed;
                        d.downloads_list = Rows::default();
                        d.downloads = None;
                    });
                    load_downloads(&data, &model, false, cx);
                }
                SearchField::Bookmarks => {
                    data.update(cx, |d, _| {
                        d.bookmark_text = typed;
                        d.bookmark_list = Rows::default();
                    });
                    search_bookmarks(&data, &model, cx);
                }
            });
        });
        self.data.update(cx, |d, _| match which {
            SearchField::History => d.history_debounce = Some(task),
            SearchField::Bookmarks => d.bookmark_debounce = Some(task),
            SearchField::Downloads => unreachable!(),
        });
    }

    /// Return in the editor's fields saves, once it can.
    pub fn on_editor(&mut self, model: &Entity<WindowModel>, event: &FieldEvent, cx: &mut App) {
        match event {
            FieldEvent::Changed => self.data.update(cx, |_, cx| cx.notify()),
            FieldEvent::Cancel => self.data.update(cx, |d, cx| {
                d.editing = None;
                d.action_error = None;
                cx.notify();
            }),
            FieldEvent::Submit => {
                let editing = self.data.read(cx).editing.clone();
                let title = self.name_field.read(cx).text().trim().to_owned();
                let url = self.address_field.read(cx).text().trim().to_owned();
                let request = match editing {
                    Some(Editing::Item(item)) if !title.is_empty() && (item.folder || !url.is_empty()) => {
                        Request::BookmarksEdit { id: item.id, title, url: (!item.folder).then_some(url) }
                    }
                    Some(Editing::NewFolder) if !title.is_empty() => {
                        let Some(parent_id) = self.data.read(cx).folder.as_ref().map(|v| v.folder_id.clone()) else { return };
                        Request::BookmarksCreateFolder { parent_id, title }
                    }
                    _ => return,
                };
                mutate(&self.data, model, request, cx);
            }
            _ => {}
        }
    }
}

/// Which of the Library's search fields spoke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchField {
    History,
    Bookmarks,
    Downloads,
}

type OnLink = Rc<dyn Fn(&mut App)>;

/// The note under a section, with a link at its end.
fn footer(note: &str, link: Option<(&'static str, OnLink)>, theme: &merlin_theme::Theme) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .flex_none()
        .gap(pt(space::SM))
        .items_center()
        .justify_between()
        .px(pt(space::LG + space::XS))
        .py(pt(space::MD))
        .border_t(pt(geometry::HAIRLINE))
        .border_color(merlin_ui::style::color(theme.colors.get(Role::BorderSubtle)))
        .child(text(note.to_owned(), TextVariant::Label, Some(Role::TextSecondary), theme).weight(Weight::Regular))
        .children(link.map(|(label, press)| {
            div()
                .id(SharedString::from(format!("library-link-{label}")))
                .role(gpui::Role::Link)
                .aria_label(label)
                .cursor_pointer()
                .on_click(move |_, _, cx| press(cx))
                .child(text(label, TextVariant::Label, Some(Role::TextLink), theme))
        }))
        .into_any_element()
}

fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

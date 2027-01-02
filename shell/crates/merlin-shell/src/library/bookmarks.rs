//! Bookmarks, a folder at a time. A folder is walked into from its row, and
//! out of along the path above the list. Bookmarks can be picked, pushed
//! aside, dragged into another order or into a folder, renamed, and filed
//! in new folders; the keys for it work on the row that has the keyboard.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, Context, ElementId, Entity, ListOffset, ListState, Pixels, SharedString, Task, Window, div,
    prelude::*, px,
};
use merlin_protocol::validate::Answer;
use merlin_protocol::{BookmarkItem, BookmarkView, Request};
use merlin_state::library::{BookmarkAction, Taken, bookmark_detail, bookmark_name, bookmark_row_actions};
use merlin_theme::motion::lists::{order, walk};
use merlin_theme::tokens::{geometry, lists as shape, space};
use merlin_theme::{Role, Theme};
use merlin_ui::button::{Button, IconButton, IconButtonSize};
use merlin_ui::dismiss::{self, CloseReason};
use merlin_ui::feedback::{NoticeTone, empty_state, notice};
use merlin_ui::field::TextField;
use merlin_ui::give::{stretchy_rows, use_give};
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::leaving::Ghost;
use merlin_ui::picking::RowEdge;
use merlin_ui::press::Interaction;
use merlin_ui::roll::{Face, rolling};
use merlin_ui::row_drag::{Aloft, Pressed, Put, RowDrag, Seat, View, drag_area};
use merlin_ui::rows::{ListRow, RowAction, RowKey, RunAction};
use merlin_ui::skeleton::{Arriving, ListLight};
use merlin_ui::style::{Radius, TextVariant, Tokens, Weight, color, pt, text, text_width, theme};
use merlin_ui::surface::shadow_of;
use merlin_ui::walk::{Places, Slide, Walk};

use super::shelf::{self, Arrivals, Filed, Hand, Opens, Parts, Picked, Rows, Shelf, Slot, bars_of};
use super::{Data, Library, Model, header, load_failed, open_url};
use crate::sidebar_bookmarks::page_icon;

/// The keys a focused bookmark row answers to.
pub(super) const MOVE_UP: RowKey = RowKey { key: "up", cmd: false, alt: true, shift: false, ctrl: false };
pub(super) const MOVE_DOWN: RowKey = RowKey { key: "down", cmd: false, alt: true, shift: false, ctrl: false };
pub(super) const REMOVE: RowKey = RowKey { key: "backspace", cmd: true, alt: false, shift: false, ctrl: false };

const COUNT: Face = Face { variant: TextVariant::Caption, tone: Role::TextSecondary, weight: Weight::Regular, size: None };

/// A bookmark being edited, or a folder being made.
#[derive(Clone, Debug)]
pub(super) enum Editing {
    NewFolder,
    Item(BookmarkItem),
}

/// Another folder has been asked for, and is still being read.
struct SetsOff {
    into: bool,
    /// The folder whose name flies.
    id: String,
    name: String,
    from: Bounds<Pixels>,
}

/// On the way from one folder to another.
struct Walked {
    walk: Walk,
    id: String,
    left: Option<(Rc<BookmarkView>, ListState)>,
}

/// Which row takes the keyboard as the folder comes.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Takes {
    First,
    Row(String),
}

/// What has been read of the bookmarks.
#[derive(Default)]
pub(super) struct Folders {
    /// The folder to show; the top one without.
    id: Option<String>,
    pub shown: Option<Rc<BookmarkView>>,
    pub error: Option<String>,
    pub text: String,
    results: Option<Rc<BookmarkView>>,
    search_error: Option<String>,
    pub debounce: Option<Task<()>>,
    pub list: Rows,
    arrivals: Arrivals,
    pub editing: Option<Editing>,
    pub busy: bool,
    pub action_error: Option<String>,
    /// Goes up as the folder is changed here: what was asked of the browser
    /// before that is out of date.
    turn: u64,
    /// Where each folder was scrolled to as it was left.
    scrolls: HashMap<String, ListOffset>,
    places: Places,
    sets_off: Option<SetsOff>,
    walked: Option<Walked>,
    takes: Option<Takes>,
    drag: RowDrag<Rc<BookmarkItem>>,
    /// When the list last ran along under a row that is held.
    ran: Option<Instant>,
    /// What a folder counts once the row on its way into it is there.
    lands: Option<(String, f64)>,
}

fn keys(view: &BookmarkView) -> Vec<String> {
    view.items.iter().map(|item| item.id.clone()).collect()
}

/// The rows that haven't been taken out.
fn standing(view: &BookmarkView, shelf: &Shelf) -> Vec<String> {
    view.items.iter().filter(|item| !shelf.gone(&item.id)).map(|item| item.id.clone()).collect()
}

impl Folders {
    pub fn searching(&self) -> bool {
        !self.text.is_empty()
    }

    fn view(&self) -> Option<&Rc<BookmarkView>> {
        if self.searching() { self.results.as_ref() } else { self.shown.as_ref() }
    }

    /// Another search, or none: the list starts from its top.
    pub fn look_for(&mut self, text: String) {
        self.text = text;
        self.list = Rows::default();
        self.drag = RowDrag::default();
        (self.walked, self.sets_off) = (None, None);
    }

    /// The same folder with its rows in another order, or others.
    fn rearrange(&mut self, next: BookmarkView, shelf: &Shelf, reduce: bool) {
        let Some(last) = self.shown.replace(Rc::new(next)) else { return };
        let next = self.shown.clone().expect("it was just put there");
        if self.searching() {
            return;
        }
        let (was, is) = (standing(&last, shelf), standing(&next, shelf));
        self.list.change(&keys(&last), &keys(&next));
        if was != is {
            if self.drag.holds() {
                self.drag = RowDrag::default();
            }
            self.drag.moved(&was, &is, reduce, Instant::now());
        }
    }

    /// The browser has read a folder.
    fn came(&mut self, view: BookmarkView, shelf: &Shelf, reduce: bool) {
        if self.shown.as_ref().is_some_and(|shown| shown.folder_id == view.folder_id) {
            self.sets_off = None;
            return self.rearrange(view, shelf, reduce);
        }
        let (left, rows) = (self.shown.replace(Rc::new(view.clone())), self.list.take());
        self.drag = RowDrag::default();
        self.lands = None;
        if let Some(at) = self.scrolls.get(&view.folder_id) {
            self.list.state(view.items.len()).scroll_to(*at);
        }
        let sets_off = self.sets_off.take().filter(|_| !reduce && !self.searching());
        self.walked = sets_off.map(|SetsOff { into, id, name, from }| {
            // Where it lands is only known once that has been drawn.
            self.places.forget(&if into { crumb(&id) } else { row(&id) });
            Walked { walk: Walk::new(into, name, from, Instant::now()), id, left: left.zip(rows) }
        });
    }

    /// Where row `index` is among those that show.
    fn ranks(view: &BookmarkView, shelf: &Shelf) -> Rc<[Option<usize>]> {
        let mut next = 0;
        let rank = |item: &BookmarkItem| {
            (!shelf.gone(&item.id)).then(|| {
                next += 1;
                next - 1
            })
        };
        view.items.iter().map(rank).collect()
    }
}

/// What a folder's name is called where it was last drawn.
fn row(id: &str) -> String {
    format!("row-{id}")
}

fn crumb(id: &str) -> String {
    format!("crumb-{id}")
}

/// Reads the folder showing, and runs the search again if there is one.
pub(super) fn refresh(data: &Data, model: &Model, cx: &mut App) {
    let (folder_id, turn) = (data.read(cx).folders.id.clone(), data.read(cx).folders.turn);
    let answer = model.read(cx).engine().clone().request(&Request::BookmarksFolder { folder_id: folder_id.clone() }, cx);
    let reading = data.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        let reduce = cx.update(|cx| theme(cx).reduce_motion);
        reading.update(cx, |d, cx| {
            if d.folders.id != folder_id || d.folders.turn != turn {
                return;
            }
            match answer {
                Ok(Answer::Bookmarks(view)) => {
                    d.folders.came(view, &d.shelf, reduce);
                    d.folders.error = None;
                }
                Ok(other) => d.folders.error = Some(format!("bookmarks.folder answered {other:?}")),
                Err(error) => d.folders.error = Some(error.0),
            }
            cx.notify();
        });
    })
    .detach();
    search(data, model, cx);
}

pub(super) fn search(data: &Data, model: &Model, cx: &mut App) {
    let text = data.read(cx).folders.text.clone();
    if text.is_empty() {
        data.update(cx, |d, cx| {
            d.folders.results = None;
            d.folders.search_error = None;
            cx.notify();
        });
        return;
    }
    let answer = model.read(cx).engine().clone().request(&Request::BookmarksSearch { text: text.clone() }, cx);
    let data = data.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        data.update(cx, |d, cx| {
            let folders = &mut d.folders;
            if folders.text != text {
                return;
            }
            match answer {
                Ok(Answer::Bookmarks(view)) => {
                    if let Some(last) = folders.results.replace(Rc::new(view)) {
                        let next = folders.results.as_deref().map(keys).unwrap_or_default();
                        folders.list.change(&keys(&last), &next);
                    }
                    folders.search_error = None;
                }
                Ok(other) => folders.search_error = Some(format!("bookmarks.search answered {other:?}")),
                Err(error) => {
                    folders.results = None;
                    folders.search_error = Some(error.0);
                }
            }
            cx.notify();
        });
    })
    .detach();
}

/// Changes the bookmarks with `request`; on success the editor closes and
/// the folder is read again.
pub(super) fn change(data: &Data, model: &Model, request: Request, cx: &mut App) {
    if data.read(cx).folders.busy {
        return;
    }
    data.update(cx, |d, cx| {
        d.folders.busy = true;
        d.folders.action_error = None;
        cx.notify();
    });
    let answer = model.read(cx).engine().clone().request(&request, cx);
    let (data, model) = (data.clone(), model.clone());
    cx.spawn(async move |cx| {
        let answer = answer.await;
        let ok = answer.is_ok();
        data.update(cx, |d, cx| {
            d.folders.busy = false;
            match answer {
                Ok(_) => d.folders.editing = None,
                Err(error) => d.folders.action_error = Some(error.0),
            }
            cx.notify();
        });
        if ok {
            cx.update(|cx| refresh(&data, &model, cx));
        }
    })
    .detach();
}

/// Asks for what the list shows already, and reads the folder again once
/// nothing is on its way there `after` that. If it was refused, that puts
/// everything back.
fn follow_up(data: &Data, model: &Model, request: Request, after: Duration, cx: &mut App) {
    let answer = model.read(cx).engine().clone().request(&request, cx);
    let (data, model, asked) = (data.clone(), model.clone(), Instant::now());
    cx.spawn(async move |cx| {
        let answer = answer.await;
        cx.background_executor().timer(after.saturating_sub(asked.elapsed())).await;
        cx.update(|cx| {
            data.update(cx, |d, _| d.folders.action_error = answer.err().map(|error| error.0));
            refresh(&data, &model, cx);
        });
    })
    .detach();
}

/// Shows another folder. From the keyboard, a row in it takes that over.
fn go(data: &Data, model: &Model, id: Option<String>, sets_off: Option<SetsOff>, takes: Option<Takes>, cx: &mut App) {
    data.update(cx, |d, cx| {
        let folders = &mut d.folders;
        // Pressed while it still moves, that is over at once.
        folders.walked = None;
        if let Some((shown, at)) = folders.shown.as_ref().zip(folders.list.top()).filter(|_| folders.text.is_empty()) {
            folders.scrolls.insert(shown.folder_id.clone(), at);
        }
        if let Some(SetsOff { into: true, id, .. }) = &sets_off {
            folders.scrolls.remove(id);
        }
        (folders.id, folders.sets_off, folders.takes) = (id, sets_off, takes);
        folders.turn += 1;
        if folders.searching() {
            folders.debounce = None;
            folders.look_for(String::new());
            folders.shown = None;
        }
        d.shelf.picking.clear();
        cx.notify();
    });
    refresh(data, model, cx);
}

/// Walks into a folder.
fn enter(data: &Data, model: &Model, folder: &BookmarkItem, keyboard: bool, cx: &mut App) {
    let folders = &data.read(cx).folders;
    let from = folders.places.of(&row(&folder.id)).filter(|_| !folders.searching());
    let sets_off = from.map(|from| SetsOff { into: true, id: folder.id.clone(), name: bookmark_name(folder), from });
    go(data, model, Some(folder.id.clone()), sets_off, keyboard.then_some(Takes::First), cx);
}

/// Walks back out to a folder in the path.
fn back(data: &Data, model: &Model, to: usize, keyboard: bool, cx: &mut App) {
    let folders = &data.read(cx).folders;
    let Some((at, left)) = folders.shown.as_ref().and_then(|view| view.path.get(to).zip(view.path.get(to + 1))) else { return };
    let id = (!at.id.is_empty()).then(|| at.id.clone());
    let from = folders.places.of(&crumb(&left.id));
    let takes = keyboard.then(|| Takes::Row(left.id.clone()));
    let sets_off = from.map(|from| SetsOff { into: false, id: left.id.clone(), name: left.title.clone(), from });
    go(data, model, id, sets_off, takes, cx);
}

/// Puts `item` before the row `before`, or at the end, and tells the browser.
fn put(data: &Data, model: &Model, item: &str, before: Option<&str>, cx: &mut App) {
    let reduce = theme(cx).reduce_motion;
    let request = data.update(cx, |d, cx| {
        let shown = d.folders.shown.as_deref()?;
        let place = |id: &str| shown.items.iter().position(|item| item.id == id);
        // The browser counts the row in its old place, and those that are
        // only out of sight for now.
        let (from, to) = (place(item)?, before.and_then(place).unwrap_or(shown.items.len()));
        if to == from || to == from + 1 {
            return None;
        }
        let mut next = shown.clone();
        let moved = next.items.remove(from);
        next.items.insert(if to > from { to - 1 } else { to }, moved);
        let request = Request::BookmarksMove { id: item.to_owned(), parent_id: next.folder_id.clone(), index: to as i64 };
        d.folders.rearrange(next, &d.shelf, reduce);
        d.folders.turn += 1;
        cx.notify();
        Some(request)
    });
    if let Some(request) = request {
        follow_up(data, model, request, Duration::ZERO, cx);
    }
}

/// Moves a row one place with the keyboard.
fn step(data: &Data, model: &Model, item: &str, up: bool, cx: &mut App) {
    let before = {
        let d = data.read(cx);
        let Some(shown) = &d.folders.shown else { return };
        let rows = standing(shown, &d.shelf);
        let Some(rank) = rows.iter().position(|row| row == item) else { return };
        match up {
            true if rank == 0 => return,
            false if rank + 1 == rows.len() => return,
            true => rows.get(rank - 1).cloned(),
            false => rows.get(rank + 2).cloned(),
        }
    };
    put(data, model, item, before.as_deref(), cx);
    data.update(cx, |d, _| {
        let at = d.folders.shown.as_ref().and_then(|view| view.items.iter().position(|other| other.id == item));
        if let (Some(at), Some(shown)) = (at, &d.folders.shown) {
            d.folders.list.state(shown.items.len()).scroll_to_reveal_item(at);
        }
    });
}

/// Files `item` in the folder it was dropped into, which can be undone.
fn file(data: &Data, model: &Model, item: Rc<BookmarkItem>, folder: String, cx: &mut App) {
    let reduce = theme(cx).reduce_motion;
    let done = data.update(cx, |d, cx| {
        let shown = d.folders.shown.as_deref()?;
        let index = shown.items.iter().position(|other| other.id == item.id)?;
        let into = shown.items.iter().find(|other| other.id == folder)?;
        let count = into.count.unwrap_or_default();
        let says = format!("Moved to {}", bookmark_name(into));
        let mut next = shown.clone();
        next.items.remove(index);
        let parent = next.folder_id.clone();
        if reduce {
            tally(&mut next, &folder, count + 1.0);
        } else {
            d.folders.lands = Some((folder.clone(), count + 1.0));
        }
        d.folders.rearrange(next, &d.shelf, reduce);
        d.folders.turn += 1;
        cx.notify();
        Some((Filed { item, folder, parent, index, says }, count))
    });
    let Some((done, count)) = done else { return };
    let request = Request::BookmarksMove { id: done.item.id.clone(), parent_id: done.folder.clone(), index: count as i64 };
    shelf::filed(data, model, done, cx);
    follow_up(data, model, request, order::INTO, cx);
}

/// Takes back what was filed last: it comes back where it was.
pub(super) fn take_back(data: &Data, model: &Model, filed: Filed, cx: &mut App) {
    let reduce = theme(cx).reduce_motion;
    data.update(cx, |d, cx| {
        d.folders.turn += 1;
        d.folders.lands = None;
        let Some(shown) = d.folders.shown.as_deref().filter(|shown| shown.folder_id == filed.parent) else { return };
        let mut next = shown.clone();
        next.items.insert(filed.index.min(next.items.len()), (*filed.item).clone());
        let count = next.items.iter().find(|item| item.id == filed.folder).and_then(|folder| folder.count);
        if let Some(count) = count {
            tally(&mut next, &filed.folder, (count - 1.0).max(0.0));
        }
        d.folders.rearrange(next, &d.shelf, reduce);
        if !reduce {
            d.folders.drag.jumps(&filed.folder, order::POPS);
        }
        cx.notify();
    });
    let back = Request::BookmarksMove { id: filed.item.id.clone(), parent_id: filed.parent, index: filed.index as i64 };
    follow_up(data, model, back, Duration::ZERO, cx);
}

fn tally(view: &mut BookmarkView, folder: &str, count: f64) {
    if let Some(item) = view.items.iter_mut().find(|item| item.id == folder) {
        item.count = Some(count);
    }
}

/// What the rows picked are, and how they are taken out. A folder can go,
/// but it isn't opened with the rest.
fn gather(data: &Data, cx: &App) -> Picked {
    let d = data.read(cx);
    let items = d.folders.view().map(|view| view.items.as_slice()).unwrap_or_default();
    let picked: Vec<&BookmarkItem> = items.iter().filter(|item| d.shelf.picking.has(&item.id)).collect();
    let pages: Vec<String> = picked.iter().filter(|item| !item.folder).filter_map(|item| item.url.clone()).collect();
    let ids = picked.iter().map(|item| item.id.clone()).collect();
    Picked { opens: Opens::Pages(pages.clone()), links: pages, taken: Some(Taken::Bookmarks(ids)) }
}

/// The path to the folder that shows. Every name but the last goes there.
fn path(data: &Data, model: &Model, theme: &Theme, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let now = Instant::now();
    let folders = &data.read(cx).folders;
    let shown = folders.shown.clone()?;
    let places = folders.places.clone();
    let walk = folders.walked.as_ref();
    let (into, back_out) = (walk.filter(|walked| walked.walk.into), walk.filter(|walked| !walked.walk.into));
    let arriving = into.map(|walked| (walked.id.clone(), walked.walk.mark(now), walked.walk.landed()));
    // Names that are no longer in the path, on their way out.
    let gone = back_out.and_then(|walked| {
        let strength = walked.walk.crumbs(now);
        let (left, _) = walked.left.as_ref().filter(|_| strength > 0.0)?;
        Some((left.path.get(shown.path.len()..)?.to_vec(), strength))
    });
    let last = shown.path.len().saturating_sub(1);
    let mut row = div()
        .id("library-bookmark-path")
        .relative()
        .max_h(pt(geometry::CONTROL_LARGE * 2.0 + space::SM))
        .overflow_y_scroll()
        .flex_none()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .px(pt(space::LG))
        .pb(pt(space::SM));
    let mark = |strength: f32| {
        text("›", TextVariant::Body, Some(Role::TextTertiary), theme).px(pt(space::HAIR)).opacity(strength).into_any_element()
    };
    for (i, at) in shown.path.iter().enumerate() {
        let comes = arriving.as_ref().filter(|(id, _, _)| *id == at.id);
        if i > 0 {
            row = row.child(mark(comes.map_or(1.0, |(_, strength, _)| *strength)));
        }
        let hidden = comes.is_some_and(|(_, _, landed)| !landed);
        let id = ElementId::Name(format!("crumb-{}-{i}", at.id).into());
        let (go, go_model) = (data.clone(), model.clone());
        row = row.child(name(
            id,
            at.title.clone(),
            hidden,
            places.mark(crumb(&at.id), 0.0),
            (i < last).then_some(move |keyboard, cx: &mut App| back(&go, &go_model, i, keyboard, cx)),
            theme,
            window,
            cx,
        ));
    }
    if let Some((gone, strength)) = gone {
        for (i, at) in gone.iter().enumerate() {
            let title = text(at.title.clone(), TextVariant::Body, Some(Role::TextPrimary), theme).weight(Weight::Medium);
            let title = div().px(pt(space::SM - space::HAIR)).child(title.when(i == 0, |title| title.opacity(0.0)));
            row = row.child(Ghost::new(true, div().flex().flex_row().opacity(strength).child(mark(1.0)).child(title)));
        }
    }
    Some(row.into_any_element())
}

/// A name in the path. The last one only says where this is.
#[allow(clippy::too_many_arguments, reason = "the name, where it is noted and what it does")]
fn name(
    id: ElementId,
    title: String,
    hidden: bool,
    place: impl IntoElement,
    goes: Option<impl Fn(bool, &mut App) + 'static>,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let interaction = Interaction::of(&id, window, cx);
    let lit = goes.is_some() && interaction.hovered(cx);
    let tone = if lit || goes.is_none() { Role::TextPrimary } else { Role::TextSecondary };
    let words = text(title.clone(), TextVariant::Body, Some(tone), theme).weight(Weight::Medium).truncate();
    let crumb = div()
        .id(id)
        .h(pt(geometry::CONTROL - space::HAIR))
        .max_w_full()
        .px(pt(space::SM - space::HAIR))
        .flex()
        .items_center()
        .radius(Radius::Control)
        .when(lit, |crumb| crumb.fill(Role::FillHover, theme))
        .child(div().relative().min_w_0().when(hidden, |words| words.opacity(0.0)).child(words).child(place))
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(title));
    match goes {
        Some(goes) => {
            let press = move |event: &gpui::ClickEvent, _: &mut Window, cx: &mut App| goes(event.is_keyboard(), cx);
            interaction.wire(crumb, true).on_click(press).into_any_element()
        }
        None => crumb.aria_disabled(true).into_any_element(),
    }
}

/// How a row is drawn while the list is on its way from one folder to
/// another.
#[derive(Clone, Copy, Debug, Default)]
struct Under {
    slide: Option<Slide>,
    /// Its name has flown off, or isn't there yet.
    nameless: bool,
    /// How strongly it is lit, as a share of the accent.
    lit: f32,
}

/// What a row holds besides its icon: the name, and under it the site or
/// how many bookmarks are in it.
fn words(
    item: &BookmarkItem,
    at: usize,
    arriving: Arriving,
    under: Under,
    places: &Places,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let (title, detail): (SharedString, SharedString) = (bookmark_name(item).into(), bookmark_detail(item).into());
    let (stood, stood_detail) = bars_of(at);
    let own = (text_width(&title, TextVariant::Body, window), text_width(&detail, TextVariant::Caption, window));
    let name = text(title, TextVariant::Body, None, &theme).truncate();
    let name = div()
        .relative()
        .min_w_0()
        .when(under.nameless, |name| name.opacity(0.0))
        .child(name)
        .when(item.folder, |name| name.child(places.mark(row(&item.id), under.slide.map_or(0.0, |slide| slide.0))));
    let line = match item.folder {
        true => rolling(SharedString::from(format!("bookmark-count-{}", item.id)), detail, COUNT, &theme, window, cx),
        false => text(detail, TextVariant::Caption, None, &theme).truncate().into_any_element(),
    };
    div()
        .flex()
        .flex_col()
        .child(arriving.words(name.into_any_element(), own.0, stood, &theme))
        .child(arriving.words(line, own.1, stood_detail, &theme))
        .into_any_element()
}

fn mark_of(item: &BookmarkItem, size: f32, model: &Model, window: &mut Window, cx: &mut App) -> AnyElement {
    if !item.folder {
        return page_icon(model, item.url.as_deref().unwrap_or_default(), cx);
    }
    let theme = theme(cx);
    let folder = icon("folder", Role::Accent, IconSize::Small, IconWeight::Regular, &theme, window, cx);
    let folder = div().size(pt(geometry::FAVICON)).flex_none().flex().items_center().justify_center().child(folder);
    folder.when(size != 1.0, |folder| folder.scale(size)).into_any_element()
}

/// The row that is carried, over the others.
fn aloft(
    row: Aloft<Rc<BookmarkItem>>,
    view: View,
    wide: f32,
    places: &Places,
    model: &Model,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let item = row.what.clone();
    let leading = mark_of(&item, 1.0, model, window, cx);
    let words = words(&item, 0, Arriving::SETTLED, Under::default(), places, window, cx);
    let mut look = ListRow::new(ElementId::Name(format!("bookmark-held-{}", item.id).into()), bookmark_name(&item))
        .height(shape::ROW)
        .leading(leading)
        .words(words);
    if item.folder {
        look = look.trailing(text("›", TextVariant::Body, Some(Role::TextTertiary), &theme));
    }
    let mut shade = shape::ORDER_SHADE;
    shade.opacity *= row.lift;
    let ground = div()
        .absolute()
        .inset_0()
        .radius(Radius::Row)
        .fill(Role::SurfacePopoverSolid, &theme)
        .shadow(shadow_of(shade, theme.colors.get(Role::ShadowColor), theme.dark()))
        .opacity(row.lift);
    // It shrinks about its middle; into a folder, about its icon.
    let aside = if row.goes { (shape::ORDER_ICON - wide / 2.0) * (1.0 - row.size) } else { 0.0 };
    let look = div()
        .absolute()
        .left(pt(space::MD + aside))
        .top(pt(row.down - view.scrolled))
        .w(pt(wide))
        .h(pt(shape::ROW))
        .opacity(row.strength)
        .scale(row.size)
        .child(ground)
        .child(look);
    Ghost::new(true, look).into_any_element()
}

/// The name on its way between its row and the path.
fn flying(data: &Data, body: &str, window: &Window, cx: &App) -> Option<AnyElement> {
    let theme = theme(cx);
    let folders = &data.read(cx).folders;
    let walked = folders.walked.as_ref().filter(|walked| !walked.walk.landed())?;
    window.request_animation_frame();
    let to = folders.places.of(&if walked.walk.into { crumb(&walked.id) } else { row(&walked.id) }).unwrap_or(walked.walk.from);
    let body = folders.places.of(body)?;
    let (x, y) = walked.walk.name_at(to);
    let style = TextVariant::Body.style();
    let name = text(walked.walk.name.clone(), TextVariant::Body, None, &theme).weight(Weight::Medium).whitespace_nowrap();
    let name = div()
        .absolute()
        .left(px(x) - body.left())
        .top(px(y) - body.top() - pt(style.line / 2.0))
        .max_w(pt(geometry::FLYING_NAME))
        .overflow_hidden()
        .child(name);
    Some(Ghost::new(true, name).into_any_element())
}

/// The list of a folder: the one that shows, or the one that was left.
struct Shows {
    view: Rc<BookmarkView>,
    ranks: Rc<[Option<usize>]>,
    searching: bool,
    /// The first row that shows, from which the rows set off.
    first: usize,
    leaves: bool,
}

pub(super) fn bookmarks<T>(library: &Library, model: &Model, window: &mut Window, cx: &mut Context<T>) -> (AnyElement, Hand) {
    let theme = theme(cx);
    let (data, reduce, now) = (library.data.clone(), theme.reduce_motion, Instant::now());
    let (searching, view, load_error, action_error) = {
        let folders = &data.read(cx).folders;
        let error = if folders.searching() { &folders.search_error } else { &folders.error };
        (folders.searching(), folders.view().cloned(), error.clone(), folders.action_error.clone())
    };
    let moves = data.update(cx, |d, _| advance(&mut d.folders, now));
    if moves {
        window.request_animation_frame();
    }
    let new_folder = data.clone();
    let create = Button::new("library-new-folder", "New Folder")
        .icon("folder.badge.plus")
        .disabled(searching || view.is_none())
        .on_click(move |_, _, cx| {
            new_folder.update(cx, |d, cx| {
                d.folders.editing = Some(Editing::NewFolder);
                cx.notify();
            })
        });
    let header = header(&library.bookmarks_field, Some(create.into_any_element()));
    let crumbs = if searching { None } else { path(&data, model, &theme, window, cx) };
    let mut list: Vec<AnyElement> = Vec::new();
    if let Some(error) = action_error {
        list.push(notice("bookmarks-action-error", NoticeTone::Error, error, window, cx).into_any_element());
    }
    let waiting = view.is_none() && load_error.is_none();
    let bars = data.update(cx, |d, cx| d.folders.arrivals.bars(waiting, window, cx)).then(|| {
        let light = ListLight::now("bookmarks-light", window, cx);
        let rows = shelf::standing(&light, space::SM, geometry::FAVICON, &theme);
        div().absolute().inset_0().overflow_hidden().px(pt(space::MD)).child(light.frame()).children(rows).into_any_element()
    });
    let empty = {
        let d = data.read(cx);
        view.as_ref().is_some_and(|view| view.items.iter().all(|item| d.shelf.gone(&item.id)))
    };
    match (&view, load_error) {
        (None, Some(error)) => {
            let (retry, retry_model) = (data.clone(), model.clone());
            let what = if searching { "search results" } else { "your bookmarks" };
            list.push(load_failed(what, error, move |cx| refresh(&retry, &retry_model, cx), window, cx));
        }
        (Some(_), Some(error)) => list.push(notice("bookmarks-error", NoticeTone::Error, error, window, cx).into_any_element()),
        (Some(_), None) if empty => {
            let title = if searching { "No bookmarks match" } else { "This folder is empty" };
            list.push(empty_state("bookmark", title, None, None, window, cx).into_any_element());
        }
        _ => {}
    }
    let count = view.as_ref().map_or(0, |view| view.items.len());
    let rows = data.update(cx, |d, _| d.folders.list.state(count));
    let hand = {
        let (order, row_at, picked) = (data.clone(), data.clone(), data.clone());
        let can = |item: &BookmarkItem, shelf: &Shelf| item.editable && !shelf.gone(&item.id);
        Hand {
            rows: rows.clone(),
            order: Rc::new(move |cx| {
                let d = order.read(cx);
                let items = d.folders.view().map(|view| view.items.as_slice()).unwrap_or_default();
                items.iter().filter(|item| can(item, &d.shelf)).map(|item| item.id.clone()).collect()
            }),
            row_at: Rc::new(move |at, cx| {
                let d = row_at.read(cx);
                d.folders.view()?.items.get(at).filter(|item| can(item, &d.shelf)).map(|item| item.id.clone())
            }),
            gather: Rc::new(move |cx| gather(&picked, cx)),
        }
    };
    let mut over: Vec<AnyElement> = bars.into_iter().collect();
    let field = library.bookmarks_field.clone();
    let ranks = view.as_ref().map(|view| Folders::ranks(view, &data.read(cx).shelf));
    if let Some((view, ranks)) = view.zip(ranks) {
        let first = ranks.iter().skip(rows.logical_scroll_top().item_ix).find_map(|rank| *rank).unwrap_or(0);
        let shows = Shows { view, ranks, searching, first, leaves: false };
        over.extend(held(&data, model, &shows, &rows, reduce, window, cx));
        let give = use_give("library-bookmarks-give", &rows, window, cx);
        let scroll = give.around(the_list(shows, rows.clone(), &data, model, &hand, &field));
        let left = data.read(cx).folders.walked.as_ref().filter(|walked| walked.walk.leaving(now).is_some());
        if let Some((view, rows)) = left.and_then(|walked| walked.left.clone()) {
            let ranks = Folders::ranks(&view, &data.read(cx).shelf);
            let shows = Shows { view, ranks, searching: false, first: 0, leaves: true };
            let list = the_list(shows, rows, &data, model, &hand, &field);
            over.push(div().absolute().inset_0().child(Ghost::new(true, list)).into_any_element());
        }
        let body = shelf::body("library-bookmarks", scroll, over, &data, model, &hand, window, cx);
        return (whole(&data, header, crumbs, list, body, window, cx), hand);
    }
    let body = shelf::body("library-bookmarks", div(), over, &data, model, &hand, window, cx);
    (whole(&data, header, crumbs, list, body, window, cx), hand)
}

fn whole(
    data: &Data,
    header: AnyElement,
    crumbs: Option<AnyElement>,
    list: Vec<AnyElement>,
    body: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let places = data.read(cx).folders.places.clone();
    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .child(places.mark(BODY, 0.0))
        .child(header)
        .children(crumbs)
        .children(list)
        .child(body)
        .children(flying(data, BODY, window, cx))
        .into_any_element()
}

/// What the whole body is called among the places.
const BODY: &str = "body";

/// Takes everything that moves along. Says whether anything still does.
fn advance(folders: &mut Folders, now: Instant) -> bool {
    let beat = folders.drag.frame(now);
    if let Some((folder, count)) = beat.landed.and_then(|folder| folders.lands.take().filter(|(into, _)| *into == folder))
        && let Some(shown) = &folders.shown
    {
        let mut next = (**shown).clone();
        tally(&mut next, &folder, count);
        folders.shown = Some(Rc::new(next));
    }
    let rows = folders.shown.as_ref().map_or(0, |view| view.items.len());
    if let Some(walked) = &mut folders.walked {
        walked.walk.fly(now);
        if walked.walk.over(rows, now) {
            folders.walked = None;
        }
    }
    beat.moving || folders.walked.is_some()
}

/// The list itself.
#[allow(clippy::too_many_arguments, reason = "the folder, and everything its rows can do")]
fn the_list(shows: Shows, rows: ListState, data: &Data, model: &Model, hand: &Hand, field: &Entity<TextField>) -> gpui::List {
    let (data, model, hand, field) = (data.clone(), model.clone(), hand.clone(), field.clone());
    let row_of = move |index: usize, window: &mut Window, cx: &mut App| {
        bookmark_row(&shows, index, &data, &model, &hand, &field, window, cx)
    };
    gpui::list(rows, stretchy_rows(row_of)).size_full().px(pt(space::MD)).pb(pt(super::FOOT))
}

/// Where the list is, and how far down it that is.
fn view_of(rows: &ListState, ranks: &[Option<usize>]) -> View {
    let top = rows.logical_scroll_top();
    let above = ranks.iter().take(top.item_ix).flatten().count();
    let into = if ranks.get(top.item_ix).copied().flatten().is_some() { f32::from(top.offset_in_item) } else { 0.0 };
    View { top: rows.viewport_bounds().top().into(), scrolled: above as f32 * shape::ROW + into }
}

/// The row that is carried, and what hears the pointer carry it.
fn held(
    data: &Data,
    model: &Model,
    shows: &Shows,
    rows: &ListState,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    if shows.searching {
        return Vec::new();
    }
    let now = Instant::now();
    let mut out = Vec::new();
    // Near an edge the list runs along under it.
    if let Some(pointer) = data.read(cx).folders.drag.pointer() {
        let last = data.update(cx, |d, _| d.folders.ran.replace(now)).unwrap_or(now);
        if shelf::run_list(rows, px(pointer), now - last) {
            window.request_animation_frame();
        }
        let view = view_of(rows, &shows.ranks);
        data.update(cx, |d, _| d.folders.drag.follow(view, reduce));
        let kept = data.clone();
        let put_back = Rc::new(move |reason, _: &mut Window, cx: &mut App| {
            if reason == CloseReason::Escape {
                kept.update(cx, |d, cx| {
                    d.folders.drag.put_back(reduce);
                    cx.notify();
                });
            }
        });
        dismiss::register("library-order", true, put_back, window, cx);
    } else {
        data.update(cx, |d, _| d.folders.ran = None);
    }
    let wide = f32::from(rows.viewport_bounds().size.width) - 2.0 * space::MD;
    if let Some(row) = data.read(cx).folders.drag.aloft(now) {
        let places = data.read(cx).folders.places.clone();
        out.push(aloft(row, view_of(rows, &shows.ranks), wide, &places, model, window, cx));
    }
    let (press, press_rows, press_view) = (data.clone(), rows.clone(), shows.view.clone());
    let (moving, move_view) = (data.clone(), shows.view.clone());
    let (ending, end_model) = (data.clone(), model.clone());
    let area = drag_area(
        move |at, _, _, cx| {
            let Some(index) = shelf::row_under(&press_rows, at.y) else { return };
            let Some((item, place)) = press_view.items.get(index).zip(press_rows.bounds_for_item(index)) else { return };
            // Its ring and its buttons do something else with a press.
            let from = place.left() + pt(space::SM + shape::RING_PRESS);
            let to = place.right() - pt(geometry::CONTROL * 2.0 + space::SM);
            if !item.editable || !place.contains(&at) || at.x < from || at.x > to || press.read(cx).shelf.gone(&item.id) {
                return;
            }
            let pressed = Pressed { key: item.id.clone(), what: Rc::new(item.clone()), at, grip: (at.y - place.top()).into() };
            press.update(cx, |d, _| d.folders.drag.press(pressed));
        },
        move |at, window, cx| {
            let has = moving.update(cx, |d, cx| {
                let order = || {
                    let there = move_view.items.iter().filter(|item| !d.shelf.gone(&item.id));
                    there.map(|item| Seat { key: item.id.clone(), folder: item.folder && item.editable }).collect()
                };
                let has = d.folders.drag.moves(at, order, reduce, Instant::now());
                if has {
                    cx.notify();
                }
                has
            });
            if has {
                window.refresh();
            }
            has
        },
        move |window, cx| {
            let put_down = ending.update(cx, |d, cx| {
                cx.notify();
                d.folders.drag.let_go(reduce, Instant::now())
            });
            window.refresh();
            match put_down {
                Some(Put::Before(item, before)) => put(&ending, &end_model, &item.id, before.as_deref(), cx),
                Some(Put::Into(item, folder)) => file(&ending, &end_model, item, folder, cx),
                Some(Put::Back) => {}
                None => return false,
            }
            true
        },
    );
    out.push(area.into_any_element());
    out
}

#[allow(clippy::too_many_arguments, reason = "where the row is, and everything it can do")]
fn bookmark_row(
    shows: &Shows,
    index: usize,
    data: &Data,
    model: &Model,
    hand: &Hand,
    field: &Entity<TextField>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (theme, now) = (theme(cx), Instant::now());
    let Some(item) = shows.view.items.get(index).cloned() else { return div().into_any_element() };
    let empty = || div().w_full().h(pt(shape::ROW)).flex_none().into_any_element();
    let d = data.read(cx);
    let (folders, shelf) = (&d.folders, &d.shelf);
    if folders.drag.carries(&item.id) && !shows.leaves {
        return empty();
    }
    let rank = shows.ranks[index];
    let mut under = Under::default();
    if let Some(walked) = &folders.walked {
        let walk = &walked.walk;
        under.slide = match shows.leaves {
            true => walk.leaving(now),
            false => Some(walk.coming(rank.unwrap_or_default().saturating_sub(shows.first), now)),
        };
        let its_name = walked.id == item.id;
        under.nameless = its_name && !walk.landed() && walk.into == shows.leaves;
        under.lit = if its_name && !walk.into && !shows.leaves { walk.light(now) * walk::LIGHT } else { 0.0 };
    }
    let (down, strength) = rank.map_or((0.0, 1.0), |rank| folders.drag.shift(&item.id, rank, now));
    let (lit, size) = folders.drag.folder(&item.id);
    under.lit = under.lit.max(lit * order::LIGHT);
    let near = |up: bool| {
        let mut others: Box<dyn Iterator<Item = &BookmarkItem>> = match up {
            true => Box::new(shows.view.items[..index].iter().rev()),
            false => Box::new(shows.view.items[index + 1..].iter()),
        };
        others.find(|other| !shelf.gone(&other.id)).map(|other| other.id.clone())
    };
    let (above, below) = (near(true), near(false));
    let slot = Slot {
        id: format!("bookmark-{}", item.id),
        pick: item.editable.then(|| item.id.clone()),
        joined: d.joined(above.as_deref(), below.as_deref()),
        take: item.editable.then(|| Taken::Bookmarks(vec![item.id.clone()])),
        title: bookmark_name(&item),
        by_hand: Some(space::SM + shape::RING_PRESS),
        edge: RowEdge::default(),
        arriving: folders.arrivals.row(index, theme.reduce_motion),
    };
    let takes_focus = match &folders.takes {
        Some(Takes::First) => index == 0 && !shows.leaves && folders.sets_off.is_none(),
        Some(Takes::Row(id)) => *id == item.id && !shows.leaves,
        None => false,
    };
    if takes_focus {
        data.update(cx, |d, _| d.folders.takes = None);
    }
    let (searching, count) = (shows.searching, shows.ranks.iter().flatten().count());
    let leading = mark_of(&item, size, model, window, cx);
    let (row_data, row_model, field) = (data.clone(), model.clone(), field.clone());
    let draw = move |parts: Parts, window: &mut Window, cx: &mut App| {
        let (data, model) = (row_data, row_model);
        let Parts { mark, pick, arriving, .. } = parts;
        let run = |action: BookmarkAction| -> RunAction {
            let (data, model, item) = (data.clone(), model.clone(), item.clone());
            Rc::new(move |_, cx| match action {
                BookmarkAction::MoveUp => step(&data, &model, &item.id, true, cx),
                BookmarkAction::MoveDown => step(&data, &model, &item.id, false, cx),
                BookmarkAction::Edit => data.update(cx, |d, cx| {
                    d.folders.editing = Some(Editing::Item(item.clone()));
                    cx.notify();
                }),
                BookmarkAction::Delete => shelf::take(&data, &model, Taken::Bookmarks(vec![item.id.clone()]), 1, false, cx),
            })
        };
        let actions: Vec<RowAction> = bookmark_row_actions(&item, rank.unwrap_or_default(), count, searching)
            .into_iter()
            .map(|(action, label)| {
                let (name, key) = match action {
                    BookmarkAction::MoveUp => ("moveUp", Some(MOVE_UP)),
                    BookmarkAction::MoveDown => ("moveDown", Some(MOVE_DOWN)),
                    BookmarkAction::Edit => ("edit", None),
                    BookmarkAction::Delete => ("delete", Some(REMOVE)),
                };
                RowAction { name, label: label.into(), key, run: run(action) }
            })
            .collect();
        let key = |part: &str| ElementId::Name(format!("bookmark-{part}-{}", item.id).into());
        let button = |part: &str, label: String, symbol: &'static str, action: BookmarkAction| {
            let go = run(action);
            IconButton::new(key(part), label, symbol)
                .size(IconButtonSize::Small)
                .on_click(move |_, window, cx| go(window, cx))
                .into_any_element()
        };
        let places = data.read(cx).folders.places.clone();
        let words = words(&item, index, arriving, under, &places, window, cx);
        let ground = (under.lit > 0.0).then(|| {
            let ink = theme.colors.get(Role::Accent).with_alpha(under.lit);
            div().absolute().inset_0().radius(Radius::Row).bg(color(ink)).into_any_element()
        });
        let space = pick.clone().map(|pick| -> RunAction { Rc::new(move |_, cx| pick(false, cx)) });
        let (open_data, open_model, pressed) = (data.clone(), model.clone(), item.clone());
        let mut row = ListRow::new(key("row"), bookmark_name(&item))
            .label(format!("{}, {}", bookmark_name(&item), bookmark_detail(&item)))
            .height(shape::ROW)
            .leading(mark)
            .words(words)
            .ground(ground)
            .actions(actions)
            .takes_focus(takes_focus)
            .on_space(space)
            .on_click(move |event, _, cx| {
                if shelf::picks(&pick, event.modifiers(), cx) {
                    return;
                }
                if pressed.folder {
                    enter(&open_data, &open_model, &pressed, event.is_keyboard(), cx);
                    field.update(cx, |field, cx| field.set_text("", cx));
                } else if let Some(url) = pressed.url.clone() {
                    open_url(&open_model, url, cx);
                }
            });
        if item.editable {
            let name = bookmark_name(&item);
            row = row.hover_trailing(
                div()
                    .flex()
                    .flex_row()
                    .child(button("edit", format!("Edit {name}"), "pencil", BookmarkAction::Edit))
                    .child(button("delete", format!("Delete {name}"), "trash", BookmarkAction::Delete)),
            );
        }
        if item.folder {
            row = row.trailing(text("›", TextVariant::Body, Some(Role::TextTertiary), &theme));
        }
        row.into_any_element()
    };
    let row = shelf::slot(slot, leading, data, model, hand, window, cx, Box::new(draw));
    let (aside, seen) = under.slide.unwrap_or((0.0, 1.0));
    let row = match (down, aside, strength * seen) {
        (0.0, 0.0, 1.0) => row,
        (down, aside, strength) => div().relative().top(pt(down)).left(pt(aside)).opacity(strength).child(row).into_any_element(),
    };
    // A list's row is otherwise only as wide as what it holds.
    div().w_full().flex().flex_col().child(row).into_any_element()
}

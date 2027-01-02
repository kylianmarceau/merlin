//! What the Library's three lists share. Rows can be picked, several at a
//! time, pushed aside, and put back for a few seconds after they were taken
//! out: the browser is only told once those are over, or the Library or its
//! window closes. A bar at the foot of the list says what can be done to
//! the rows picked, and then what was done.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, ElementId, KeyDownEvent, ListOffset, ListState, Pixels, SharedString, Task, Window, div, prelude::*,
};
use merlin_protocol::{BookmarkItem, Call, EngineClient};
use merlin_state::library::{OPENS_AT_ONCE, Taken, copied_words, list_changes, opened_words, picked_words, removed_words};
use merlin_state::picking::{Picking, run_along};
use merlin_theme::motion::lists::{bar, order, pick, swipe};
use merlin_theme::motion::waiting::rows;
use merlin_theme::motion::{curve, duration};
use merlin_theme::tokens::{geometry, lists as shape, space, waiting as shapes};
use merlin_theme::{Role, Theme};
use merlin_ui::button::{Button, ButtonSize, IconButton, IconButtonSize};
use merlin_ui::dismiss::{self, CloseReason};
use merlin_ui::foot_bar::foot_bar;
use merlin_ui::glyph::{tick, tick_at};
use merlin_ui::icon::IconSize;
use merlin_ui::leaving::{Passage, departing};
use merlin_ui::motion::{use_since, use_wake};
use merlin_ui::picking::{PickMark, RowEdge, pick_mark, pick_wash, stroke_ends};
use merlin_ui::press::Interaction;
use merlin_ui::roll::{Face, rolling};
use merlin_ui::skeleton::{Arriving, ListLight};
use merlin_ui::style::{Radius, TextVariant, Tokens, Weight, pt, text, theme};
use merlin_ui::swipe_off::{Pushes, swipe_off};

use super::{Data, LibraryData};
use crate::engine::AbiTransport;
use crate::model::WindowModel;

type Model = gpui::Entity<WindowModel>;

/// Keep the same scroll anchor while appending rows or updating progress.
#[derive(Default)]
pub(super) struct Rows(Option<ListState>);

impl Rows {
    pub fn state(&mut self, count: usize) -> ListState {
        let state = self.0.get_or_insert_with(|| ListState::new(count, gpui::ListAlignment::Top, pt(geometry::ROW_TALL)));
        let old = state.item_count();
        if old != count {
            let common = old.min(count);
            state.splice(common..old, count - common);
        }
        state.clone()
    }

    /// What it is scrolled to, once it has rows.
    pub fn top(&self) -> Option<ListOffset> {
        self.0.as_ref().map(ListState::logical_scroll_top)
    }

    /// Scrolls it to `into` its row `row`.
    pub fn put(&self, row: usize, into: f32) {
        if let Some(state) = &self.0 {
            state.scroll_to(ListOffset { item_ix: row, offset_in_item: pt(into) });
        }
    }

    /// How tall it is drawn.
    pub fn height(&self) -> f32 {
        self.0.as_ref().map_or(0.0, |state| state.viewport_bounds().size.height.into())
    }

    pub fn take(&mut self) -> Option<ListState> {
        self.0.take()
    }

    /// The list's rows went from `old` to `new`: what is looked at stays
    /// put. At the very top that is the top, whatever comes first.
    pub fn change(&mut self, old: &[String], new: &[String]) {
        let Some(state) = self.0.as_ref().filter(|state| state.item_count() >= old.len()) else { return };
        let top = state.logical_scroll_top();
        let first = top.item_ix == 0 && top.offset_in_item <= Pixels::ZERO;
        for (range, put) in list_changes(old, new) {
            state.splice(range, put);
        }
        if first {
            self.put(0, 0.0);
        }
    }
}

/// When a list's rows came, and whether bars stood for them until then.
#[derive(Default)]
pub(super) struct Arrivals {
    waits: Option<Instant>,
    stood: bool,
    came: Option<Instant>,
    /// Those read later: from which on, and when.
    older: Option<(usize, Instant)>,
}

impl Arrivals {
    /// Whether bars stand for the rows, as long as it is `waiting` for the
    /// first of them. A list that is there soon never shows any.
    pub fn bars(&mut self, waiting: bool, window: &mut Window, cx: &mut App) -> bool {
        let now = Instant::now();
        let due = waiting.then(|| *self.waits.get_or_insert(now) + rows::LATE);
        use_wake("library-bars", due.filter(|due| *due > now), window, cx);
        if let Some(due) = due {
            self.stood |= now >= due;
            return self.stood;
        }
        if self.waits.take().is_some() {
            (self.came, self.older) = (self.stood.then_some(now), None);
        }
        self.stood = false;
        false
    }

    /// Row `index` in the place of its bars.
    pub fn row(&self, index: usize, reduce: bool) -> Arriving {
        Arriving::row(index, self.came.map(|came| came.elapsed()), reduce)
    }

    /// More rows have been read, from `index` on.
    pub fn more(&mut self, index: usize) {
        self.older = Some((index, Instant::now()));
    }

    /// How far a row read later still is under its place, and how strongly
    /// it shows.
    pub fn rise(&self, index: usize, reduce: bool, window: &Window) -> (f32, f32) {
        let Some((from, since)) = self.older.filter(|(from, _)| index >= *from && !reduce) else { return (0.0, 1.0) };
        let after = rows::OLDER_NEXT * u32::try_from(index - from + 1).unwrap_or(u32::MAX).min(AT_ONCE);
        let along = since.elapsed().saturating_sub(after).as_secs_f64() / rows::OLDER.as_secs_f64();
        if along >= 1.0 {
            return (0.0, 1.0);
        }
        window.request_animation_frame();
        let here = curve::SLIDE.ease(along) as f32;
        (shapes::OLDER_RISES * (1.0 - here), here)
    }
}

/// Rows read later than this one come with it: who scrolls on fast is not
/// to see an empty list.
const AT_ONCE: u32 = 5;

/// A row on its way out of its list, or back into it. One may still have to
/// set off: those taken out together go one after another.
#[derive(Clone, Copy, Debug)]
struct Passing {
    at: Instant,
    way: Way,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Out,
    Pushed,
    Back { pushed: bool },
}

/// A bookmark dropped into a folder, and where it came from.
#[derive(Clone, Debug)]
pub(super) struct Filed {
    pub item: Rc<BookmarkItem>,
    pub folder: String,
    pub parent: String,
    pub index: usize,
    /// "Moved to Recipes".
    pub says: String,
}

/// What was done last and can be undone.
#[derive(Debug)]
enum Undoable {
    Taken { what: Taken, count: usize },
    Filed(Filed),
}

#[derive(Default)]
pub(super) struct Shelf {
    passing: HashMap<String, Passing>,
    pub picking: Picking,
    undoable: Option<Undoable>,
    /// What was done and can't be undone.
    told: Option<String>,
    /// Tells one thing the bar says from the next.
    serial: u64,
    /// Opening so many pages has been asked for once.
    asked: bool,
    /// When the bar has said it, while it isn't looked at.
    ends: Option<Instant>,
    left: Duration,
    clock: Option<Task<()>>,
    /// The pointer draws over rows, and where it is.
    stroke: Option<(Pixels, Instant)>,
}

/// What a row of a list is taken out or picked by.
pub(super) type Order = Rc<dyn Fn(&App) -> Vec<String>>;
/// The row of a list with this place, if it can be picked.
pub(super) type RowAt = Rc<dyn Fn(usize, &App) -> Option<String>>;

/// What the rows picked are.
pub(super) struct Picked {
    pub opens: Opens,
    pub links: Vec<String>,
    /// How they are taken out, where they can be.
    pub taken: Option<Taken>,
}

pub(super) enum Opens {
    Pages(Vec<String>),
    /// Downloads, by id.
    Files(Vec<String>),
}

impl Opens {
    fn len(&self) -> usize {
        match self {
            Self::Pages(all) | Self::Files(all) => all.len(),
        }
    }
}

pub(super) type Gather = Rc<dyn Fn(&App) -> Picked>;

/// What the list that shows gives the keys and the bar.
#[derive(Clone)]
pub(super) struct Hand {
    pub rows: ListState,
    pub order: Order,
    pub row_at: RowAt,
    pub gather: Gather,
}

impl Shelf {
    /// Where a row is on its way out of its list, or back into it.
    pub fn passage(&self, key: &str) -> Option<Passage> {
        let passing = self.passing.get(key)?;
        let since = passing.at.elapsed();
        let passage = match passing.way {
            Way::Out => Passage::Out(since),
            Way::Pushed => Passage::Pushed(since),
            Way::Back { pushed } => Passage::Back { since, pushed },
        };
        Some(passage).filter(|passage| passage.gone() || !passage.over())
    }

    /// Whether anything is on its way at all.
    pub fn still(&self) -> bool {
        self.passing.is_empty()
    }

    /// It has been taken out of its list.
    pub fn gone(&self, key: &str) -> bool {
        self.passing.get(key).is_some_and(|passing| !matches!(passing.way, Way::Back { .. }))
    }

    /// The browser no longer has these.
    pub fn forget(&mut self, keys: &[String]) {
        for key in keys {
            self.passing.remove(key);
        }
    }

    /// These come back into their list.
    pub fn bring_back(&mut self, keys: &[String]) {
        self.passing.retain(|_, passing| !matches!(passing.way, Way::Back { .. }) || passing.at.elapsed() < swipe::GONE);
        for key in keys {
            if let Some(passing) = self.passing.get_mut(key) {
                *passing = Passing { at: Instant::now(), way: Way::Back { pushed: passing.way == Way::Pushed } };
            }
        }
    }

    /// What the bar says, under a number that tells it from what it said before.
    fn says(&self, picked: Option<&Picked>) -> Option<(u64, Says)> {
        if let Some(picked) = picked {
            let (open, links) = (picked.opens.len(), picked.links.len());
            let remove = picked.taken.is_some();
            return Some((0, Says::Picked { count: self.picking.len(), open, links, remove, asked: self.asked }));
        }
        let says = match (&self.undoable, &self.told) {
            (Some(Undoable::Taken { count, .. }), _) => Says::Undo(removed_words(*count)),
            (Some(Undoable::Filed(filed)), _) => Says::Undo(filed.says.clone()),
            (None, Some(words)) => Says::Done(words.clone()),
            (None, None) => return None,
        };
        Some((self.serial, says))
    }

    fn next(&mut self) {
        self.serial += 1;
        self.told = None;
        self.asked = false;
    }
}

thread_local! {
    /// What each window's browser still has to be told, should it close.
    static OWED: RefCell<HashMap<String, Taken>> = RefCell::default();
}

fn owe(window: &str, taken: Option<&Taken>) {
    OWED.with_borrow_mut(|owed| match taken {
        Some(taken) => _ = owed.insert(window.to_owned(), taken.clone()),
        None => _ = owed.remove(window),
    });
}

/// A window closes: what was taken out of its lists can't be put back any
/// more, so its browser is told now. Called outside the window's own turn.
pub(crate) fn window_closes(window: &str) {
    let Some(taken) = OWED.with_borrow_mut(|owed| owed.remove(window)) else { return };
    let browser = EngineClient::new(window, AbiTransport);
    for request in taken.requests() {
        browser.request(&request, duration::FORGOTTEN, Instant::now(), Box::new(|_| {}));
    }
    for call in taken.calls() {
        browser.send(call);
    }
}

/// Tells the browser what was taken out. What it refuses comes back.
fn tell(data: &Data, model: &Model, taken: Taken, cx: &mut App) {
    let engine = model.read(cx).engine().clone();
    let kept: Vec<String> = taken
        .calls()
        .into_iter()
        .filter_map(|call| {
            let Call::DownloadsAct { download_id, .. } = &call else { return None };
            let id = download_id.clone();
            (!model.update(cx, |model, cx| model.run(call, cx))).then_some(id)
        })
        .collect();
    data.update(cx, |d, _| d.shelf.bring_back(&kept));
    let (data, model) = (data.clone(), model.clone());
    cx.spawn(async move |cx| {
        let mut refused = None;
        for request in taken.requests() {
            let answer = cx.update(|cx| engine.request(&request, cx));
            if let Err(error) = answer.await {
                refused = Some(error.0);
                break;
            }
        }
        cx.update(|cx| super::told(&data, &model, &taken, refused, cx));
    })
    .detach();
}

/// Lets every row go that is picked.
pub(super) fn pick_none(data: &Data, cx: &mut App) {
    data.update(cx, |d, cx| {
        d.shelf.asked = false;
        if d.shelf.picking.clear() {
            cx.notify();
        }
    });
}

/// Whatever still can be undone is done for good.
pub(super) fn settle(data: &Data, model: &Model, cx: &mut App) {
    if data.read(cx).shelf.says(None).is_none() {
        return;
    }
    let undoable = data.update(cx, |d, cx| {
        let shelf = &mut d.shelf;
        (shelf.clock, shelf.ends) = (None, None);
        shelf.told = None;
        cx.notify();
        shelf.undoable.take()
    });
    owe(model.read(cx).engine().window_id(), None);
    if let Some(Undoable::Taken { what, .. }) = undoable {
        tell(data, model, what, cx);
    }
}

/// The bar has said it `after` this long.
fn start_clock(data: &Data, model: &Model, after: Duration, cx: &mut App) {
    let (list, owner) = (data.downgrade(), model.clone());
    let clock = cx.spawn(async move |cx| {
        cx.background_executor().timer(after).await;
        if let Some(data) = list.upgrade() {
            // The clock itself is running, so it ends by itself.
            let clock = data.update(cx, |d, _| d.shelf.clock.take());
            cx.update(|cx| settle(&data, &owner, cx));
            if let Some(clock) = clock {
                clock.detach();
            }
        }
    });
    data.update(cx, |d, cx| {
        d.shelf.ends = Some(Instant::now() + after);
        d.shelf.clock = Some(clock);
        cx.notify();
    });
}

/// The pointer came to the bar, or left it. What it says stays while it is
/// looked at.
fn look(data: &Data, model: &Model, over: bool, cx: &mut App) {
    if over {
        data.update(cx, |d, _| {
            if let Some(ends) = d.shelf.ends.take() {
                d.shelf.left = ends.saturating_duration_since(Instant::now());
                d.shelf.clock = None;
            }
        });
    } else if data.read(cx).shelf.clock.is_none() && data.read(cx).shelf.says(None).is_some() {
        let left = data.read(cx).shelf.left.max(bar::AFTER_LOOKING);
        start_clock(data, model, left, cx);
    }
}

/// Takes rows out of their list, `count` of them as far as anyone can see.
/// Any row of the same page goes too. They can be put back for a while.
pub(super) fn take(data: &Data, model: &Model, what: Taken, count: usize, pushed: bool, cx: &mut App) {
    let now = Instant::now();
    let before = data.update(cx, |d, cx| {
        let shelf = &mut d.shelf;
        let mut at = now;
        for key in what.keys() {
            shelf.passing.insert(key.clone(), Passing { at, way: if pushed { Way::Pushed } else { Way::Out } });
            at += pick::NEXT;
        }
        let mut before = None;
        let now = match shelf.undoable.take() {
            Some(Undoable::Taken { what: mut all, count: had }) => match all.join(what) {
                Ok(()) => Undoable::Taken { what: all, count: had + count },
                Err(what) => {
                    shelf.next();
                    before = Some(all);
                    Undoable::Taken { what, count }
                }
            },
            _ => {
                shelf.next();
                Undoable::Taken { what, count }
            }
        };
        if let Undoable::Taken { what, .. } = &now {
            owe(model.read(cx).engine().window_id(), Some(what));
        }
        shelf.undoable = Some(now);
        cx.notify();
        before
    });
    if let Some(before) = before {
        tell(data, model, before, cx);
    }
    start_clock(data, model, bar::UNDO, cx);
}

/// A bookmark went into a folder, which can be undone.
pub(super) fn filed(data: &Data, model: &Model, filed: Filed, cx: &mut App) {
    settle(data, model, cx);
    data.update(cx, |d, _| {
        d.shelf.next();
        d.shelf.undoable = Some(Undoable::Filed(filed));
    });
    start_clock(data, model, bar::UNDO, cx);
}

/// Says what was done, for a moment.
fn say(data: &Data, model: &Model, words: String, cx: &mut App) {
    settle(data, model, cx);
    data.update(cx, |d, _| {
        d.shelf.next();
        d.shelf.told = Some(words);
    });
    start_clock(data, model, bar::TOLD, cx);
}

/// Undoes what was done last. Says whether there was anything.
pub(super) fn undo(data: &Data, model: &Model, cx: &mut App) -> bool {
    let undoable = data.update(cx, |d, cx| {
        let shelf = &mut d.shelf;
        let undoable = shelf.undoable.take()?;
        (shelf.clock, shelf.ends) = (None, None);
        if let Undoable::Taken { what, .. } = &undoable {
            let keys = what.keys().to_vec();
            shelf.bring_back(&keys);
        }
        cx.notify();
        Some(undoable)
    });
    owe(model.read(cx).engine().window_id(), None);
    match undoable {
        Some(Undoable::Filed(filed)) => {
            super::bookmarks::take_back(data, model, filed, cx);
            true
        }
        other => other.is_some(),
    }
}

fn gathered(hand: &Hand, data: &Data, cx: &App) -> Option<Picked> {
    (!data.read(cx).shelf.picking.is_empty()).then(|| (hand.gather)(cx))
}

fn remove_picked(data: &Data, model: &Model, hand: &Hand, cx: &mut App) {
    let Some(taken) = gathered(hand, data, cx).and_then(|picked| picked.taken) else { return };
    let count = data.update(cx, |d, _| {
        let count = d.shelf.picking.len();
        d.shelf.picking.clear();
        count
    });
    take(data, model, taken, count, false, cx);
}

fn open_picked(data: &Data, model: &Model, hand: &Hand, cx: &mut App) {
    let Some(picked) = gathered(hand, data, cx) else { return };
    let count = picked.opens.len();
    if count > OPENS_AT_ONCE && !data.read(cx).shelf.asked {
        return data.update(cx, |d, cx| {
            d.shelf.asked = true;
            cx.notify();
        });
    }
    model.update(cx, |model, cx| {
        let calls: Vec<Call> = match picked.opens {
            Opens::Pages(urls) => urls
                .into_iter()
                .map(|url| Call::TabsCreate { url: Some(url), opener: None, peek: None, background: Some(true) })
                .collect(),
            Opens::Files(ids) => ids
                .into_iter()
                .map(|download_id| Call::DownloadsAct { download_id, action: merlin_protocol::vocabulary::DownloadAction::Open })
                .collect(),
        };
        for call in calls {
            if !model.run(call, cx) {
                break;
            }
        }
    });
    data.update(cx, |d, _| _ = d.shelf.picking.clear());
    say(data, model, opened_words(count), cx);
}

fn copy_picked(data: &Data, model: &Model, hand: &Hand, cx: &mut App) {
    let Some(picked) = gathered(hand, data, cx) else { return };
    let count = picked.links.len();
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(picked.links.join("\n")));
    data.update(cx, |d, _| _ = d.shelf.picking.clear());
    say(data, model, copied_words(count), cx);
}

#[derive(Clone, Debug, PartialEq)]
enum Says {
    Picked { count: usize, open: usize, links: usize, remove: bool, asked: bool },
    Done(String),
    Undo(String),
}

const WORDS: Face = Face { variant: TextVariant::Body, tone: Role::TextPrimary, weight: Weight::Medium, size: None };

/// The bar over the foot of the list.
fn the_bar(data: &Data, model: &Model, hand: &Hand, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let picked = gathered(hand, data, cx);
    let says = data.read(cx).shelf.says(picked.as_ref());
    let label = if picked.is_some() { "For the rows you picked" } else { "What was done" };
    let (looked, owner) = (data.clone(), model.clone());
    let (data, model, hand) = (data.clone(), model.clone(), hand.clone());
    let act = move |work: fn(&Data, &Model, &Hand, &mut App)| {
        let (data, model, hand) = (data.clone(), model.clone(), hand.clone());
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| work(&data, &model, &hand, cx)
    };
    foot_bar(
        "library-bar",
        label,
        says,
        move |over, _, cx| look(&looked, &owner, over, cx),
        window,
        cx,
        move |says, _, window, cx| {
            let theme = theme(cx);
            let row = || div().flex().flex_row().items_center().flex_none().gap(pt(shape::BAR_GAP));
            let button = |id: &'static str, label: String| Button::new(id, label).size(ButtonSize::Small);
            let words = |id: &'static str, words: String, window: &mut Window, cx: &mut App| {
                div().flex_none().pr(pt(shape::BAR_GAP)).child(rolling(id, words, WORDS, &theme, window, cx))
            };
            match says {
                Says::Picked { count, open, links, remove, asked } => {
                    let opens = if *asked { format!("Open all {open}?") } else { "Open".to_owned() };
                    row()
                        .child(words("picked-count", picked_words(*count), window, cx))
                        .child(button("picked-open", opens).disabled(*open == 0).on_click(act(open_picked)))
                        .child(button("picked-copy", "Copy Links".into()).disabled(*links == 0).on_click(act(copy_picked)))
                        .child(button("picked-remove", "Remove".into()).disabled(!remove).on_click(act(remove_picked)))
                        .child(
                            IconButton::new("picked-none", "Pick None", "xmark")
                                .size(IconButtonSize::Small)
                                .radius(Radius::Pill)
                                .on_click(act(|data, _, _, cx| pick_none(data, cx))),
                        )
                        .into_any_element()
                }
                Says::Done(done) => {
                    let since = use_since("bar-tick", done.clone(), false, window, cx).unwrap_or_default();
                    let (drawn, moving) = tick_at(since, theme.reduce_motion);
                    if moving {
                        window.request_animation_frame();
                    }
                    row()
                        .pr(pt(shape::BAR_RIGHT))
                        .child(tick(drawn, IconSize::Regular, Role::TextAccent, &theme))
                        .child(text(done.clone(), TextVariant::Body, None, &theme).weight(Weight::Medium).whitespace_nowrap())
                        .into_any_element()
                }
                Says::Undo(done) => row()
                    .child(words("undo-count", done.clone(), window, cx))
                    .child(button("library-undo", "Undo".into()).on_click(act(|data, model, _, cx| _ = undo(data, model, cx))))
                    .into_any_element(),
            }
        },
    )
}

/// The row that is `down` the window, or the nearest that can be seen.
pub(super) fn row_under(rows: &ListState, down: Pixels) -> Option<usize> {
    let first = rows.logical_scroll_top().item_ix;
    let mut near = None;
    for index in first..rows.item_count() {
        let Some(place) = rows.bounds_for_item(index) else { break };
        near = Some(index);
        if place.bottom() > down {
            break;
        }
    }
    near
}

/// Runs the list along while something is held near an edge of it, `since`
/// the last time. Says whether it still runs.
pub(super) fn run_list(rows: &ListState, down: Pixels, since: Duration) -> bool {
    let view = rows.viewport_bounds();
    let speed = run_along((down - view.top()).into(), view.size.height.into(), shape::ORDER_EDGE, order::RUNS);
    let by = speed * since.min(duration::FRAME * 3).as_secs_f32();
    rows.scroll_by(pt(by));
    speed != 0.0
}

/// The pointer has drawn as far as `down`: every row up to there is picked,
/// or let go.
fn reach(data: &Data, hand: &Hand, down: Pixels, cx: &mut App) {
    let Some(under) = row_under(&hand.rows, down) else { return };
    // A day's heading stands for the row after it.
    let key = (under..(under + 2).min(hand.rows.item_count())).find_map(|index| (hand.row_at)(index, cx));
    let Some(key) = key else { return };
    let order = (hand.order)(cx);
    data.update(cx, |d, cx| {
        if d.shelf.picking.stroke(&key, &order) {
            cx.notify();
        }
    });
}

/// A list with what lies over it, its bar, and what hears the pointer draw
/// over its rows.
#[allow(clippy::too_many_arguments, reason = "the list and what goes with it")]
pub(super) fn body(
    id: &'static str,
    list: impl IntoElement,
    over: Vec<AnyElement>,
    data: &Data,
    model: &Model,
    hand: &Hand,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let bar = the_bar(data, model, hand, window, cx);
    if !data.read(cx).shelf.picking.is_empty() {
        // Escape lets the rows go before it closes the Library.
        let held = data.clone();
        let let_go = Rc::new(move |reason, _: &mut Window, cx: &mut App| {
            if reason == CloseReason::Escape {
                pick_none(&held, cx);
            }
        });
        dismiss::register("library-picking", true, let_go, window, cx);
    }
    let strokes = data.read(cx).shelf.picking.stroking().then(|| {
        if let Some((down, last)) = data.read(cx).shelf.stroke {
            let now = Instant::now();
            if run_list(&hand.rows, down, now - last) {
                reach(data, hand, down, cx);
                window.request_animation_frame();
            }
            data.update(cx, |d, _| d.shelf.stroke = Some((down, now)));
        }
        let (moving, hand, ending) = (data.clone(), hand.clone(), data.clone());
        stroke_ends(
            move |at, window, cx| {
                moving.update(cx, |d, _| d.shelf.stroke = Some((at.y, Instant::now())));
                reach(&moving, &hand, at.y, cx);
                window.refresh();
            },
            move |_, cx| {
                ending.update(cx, |d, cx| {
                    d.shelf.picking.end_stroke();
                    d.shelf.stroke = None;
                    cx.notify();
                })
            },
        )
    });
    div()
        .id(id)
        .relative()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .child(list)
        .children(over)
        .children(bar)
        .children(strokes)
        .into_any_element()
}

/// Keys for the whole list: ⌘A, ⌘Z and Delete. Says whether one was meant.
pub(super) fn hear_key(data: &Data, model: &Model, hand: &Hand, event: &KeyDownEvent, cx: &mut App) -> bool {
    let (key, modifiers) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
    let command = modifiers == gpui::Modifiers { platform: true, ..Default::default() };
    match key {
        "a" if command => {
            let order = (hand.order)(cx);
            data.update(cx, |d, cx| {
                d.shelf.picking.all(order);
                cx.notify();
            });
            true
        }
        "z" if command => undo(data, model, cx),
        "backspace" | "delete" if (command || !modifiers.modified()) && !data.read(cx).shelf.picking.is_empty() => {
            remove_picked(data, model, hand, cx);
            true
        }
        _ => false,
    }
}

/// A row of a list in the Library.
pub(super) struct Slot {
    /// Unlike any other row's.
    pub id: String,
    /// What it is picked by, if it can be, and whether the rows next to it
    /// are picked too.
    pub pick: Option<String>,
    pub joined: (bool, bool),
    /// What goes when it is taken out.
    pub take: Option<Taken>,
    pub title: String,
    /// How far in the pointer can push it aside.
    pub by_hand: Option<f32>,
    pub edge: RowEdge,
    /// It only just came where a bar stood for it.
    pub arriving: Arriving,
}

/// Picks a row, or lets it go; everything up to it, if it is to reach.
pub(crate) type PickIt = Rc<dyn Fn(bool, &mut App)>;

/// What a row is drawn with.
pub(super) struct Parts {
    /// Its icon, which is what it is picked with.
    pub mark: AnyElement,
    /// It is pointed at.
    pub hovered: bool,
    pub pick: Option<PickIt>,
    pub arriving: Arriving,
}

/// What a press on a row does when it picks it rather than opening it: with
/// Command, or with Shift for everything up to it.
pub(crate) fn picks(pick: &Option<PickIt>, held: gpui::Modifiers, cx: &mut App) -> bool {
    let Some(pick) = pick.as_ref().filter(|_| held.platform || held.shift) else { return false };
    pick(held.shift, cx);
    true
}

type DrawRow<'a> = Box<dyn FnOnce(Parts, &mut Window, &mut App) -> AnyElement + 'a>;

fn pick_row(data: &Data, hand: &Hand, key: &str, reach: bool, cx: &mut App) {
    let order = (hand.order)(cx);
    data.update(cx, |d, cx| {
        d.shelf.picking.press(key, reach, &order);
        d.shelf.asked = false;
        cx.notify();
    });
}

/// A row with what every list's rows can do.
#[allow(clippy::too_many_arguments, reason = "what a row is, whose it is, and how it is drawn")]
pub(super) fn slot(
    slot: Slot,
    icon: AnyElement,
    data: &Data,
    model: &Model,
    hand: &Hand,
    window: &mut Window,
    cx: &mut App,
    draw: DrawRow<'_>,
) -> AnyElement {
    let theme = theme(cx);
    let id = ElementId::Name(slot.id.clone().into());
    let passage = slot.take.as_ref().and_then(|taken| data.read(cx).shelf.passage(&taken.keys()[0]));
    let over = Interaction::of(&id, window, cx);
    let part = |name: &'static str| ElementId::from((id.clone(), name));
    // The keyboard on any of its buttons shows them all.
    let scope = window.use_keyed_state(part("scope"), cx, |_, cx| cx.focus_handle()).read(cx).clone();
    let hovered = over.hovered(cx) || (window.last_input_was_keyboard() && scope.contains_focused(window, cx));
    let picked = slot.pick.as_ref().is_some_and(|key| data.read(cx).shelf.picking.has(key));
    if slot.arriving.moving() {
        window.request_animation_frame();
    }
    let icon = slot.arriving.icon(icon, &theme);
    let pick = slot.pick.clone().map(|key| -> PickIt {
        let (data, hand) = (data.clone(), hand.clone());
        Rc::new(move |reach, cx| pick_row(&data, &hand, &key, reach, cx))
    });
    let (mark, wash) = match pick.clone() {
        Some(pick) => {
            let mark = PickMark {
                id: part("pick"),
                label: SharedString::from(format!("Pick {}", slot.title)),
                icon,
                picked,
                offered: hovered,
                on_pick: Rc::new(move |reach, _, cx| pick(reach, cx)),
            };
            let wash = pick_wash(part("wash"), picked, slot.joined, slot.edge, &theme, window, cx);
            (pick_mark(mark, &theme, window, cx), wash)
        }
        None => (icon, None),
    };
    let row = draw(Parts { mark, hovered, pick, arriving: slot.arriving }, window, cx);
    let takes = slot.take.map(|taken| -> PickIt {
        let (data, model) = (data.clone(), model.clone());
        Rc::new(move |pushed, cx| take(&data, &model, taken.clone(), 1, pushed, cx))
    });
    let pushes = takes.clone().map(|takes| Pushes { by_hand: slot.by_hand, on_off: Rc::new(move |_, cx| takes(true, cx)) });
    let row = over
        .watch_hover(div().id(part("slot")).track_focus(&scope))
        .relative()
        .w_full()
        .flex_none()
        .capture_key_down(move |event, window, cx| {
            let (key, modifiers) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
            let command = modifiers == gpui::Modifiers { platform: true, ..Default::default() };
            if let Some(takes) =
                takes.as_ref().filter(|_| matches!(key, "backspace" | "delete") && (command || !modifiers.modified()))
            {
                takes(true, cx);
                window.prevent_default();
                cx.stop_propagation();
            }
        })
        .children(wash)
        .child(row);
    let row = swipe_off(part("swipe"), passage, pushes, slot.edge, row, window, cx);
    departing(part("off"), passage, theme.reduce_motion, row, window, cx)
}

impl LibraryData {
    /// Which of the two next to a row are picked as well.
    pub(super) fn joined(&self, above: Option<&str>, below: Option<&str>) -> (bool, bool) {
        let picked = |key: Option<&str>| key.is_some_and(|key| self.shelf.picking.has(key));
        (picked(above), picked(below))
    }
}

/// Bars where the two lines of a row will be, for lists whose rows have a
/// name and something smaller under it, beside an icon `icon` across.
pub(super) fn standing(light: &ListLight, inset: f32, icon: f32, theme: &Theme) -> Vec<AnyElement> {
    (0..BARS)
        .map(|index| {
            let (title, detail) = bars_of(index);
            let words = div()
                .flex()
                .flex_col()
                .gap(pt(space::SM - space::HAIR))
                .child(merlin_ui::skeleton::bar(title, light, theme))
                .child(merlin_ui::skeleton::bar(detail, light, theme));
            div()
                .h(pt(shape::ROW))
                .px(pt(inset))
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(space::SM + space::HAIR))
                .child(merlin_ui::skeleton::bone(icon, icon, light, theme))
                .child(words)
                .into_any_element()
        })
        .collect()
}

/// As many as a list this tall shows, and how long they are.
pub(super) const BARS: usize = 12;
const TITLES: [f32; 5] = [172.0, 128.0, 190.0, 110.0, 150.0];
const DETAILS: [f32; 5] = [96.0, 74.0, 112.0, 84.0, 102.0];

pub(super) fn bars_of(index: usize) -> (f32, f32) {
    (TITLES[index % TITLES.len()], DETAILS[index % DETAILS.len()])
}

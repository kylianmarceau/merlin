//! History, by day and a page at a time: when each page was opened, what it
//! was and where. Pages can be picked, pushed aside and put back. A ruler
//! beside the list has a mark for every day there is history for.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use gpui::{AnyElement, App, Context, ElementId, SharedString, Task, Window, div, prelude::*};
use merlin_protocol::validate::Answer;
use merlin_protocol::{HistoryDay, HistoryItem, Request};
use merlin_state::library::{Taken, day_label, repeats_visit, visits};
use merlin_theme::motion::lists::ruler as motion;
use merlin_theme::tokens::{geometry, lists as shape, space};
use merlin_theme::{Role, Theme};
use merlin_ui::button::{Button, ButtonVariant, IconButton, IconButtonSize};
use merlin_ui::feedback::{NoticeTone, empty_state, notice};
use merlin_ui::give::{stretchy_rows, use_give};
use merlin_ui::glide::natural_width;
use merlin_ui::leaving::{Passage, departing};
use merlin_ui::motion::SpringValue;
use merlin_ui::picking::RowEdge;
use merlin_ui::press::Interaction;
use merlin_ui::roll::{Face, rolling};
use merlin_ui::rows::{RunAction, hears_space};
use merlin_ui::ruler::{Day, ruler};
use merlin_ui::skeleton::{ListLight, bar, bone};
use merlin_ui::style::{Radius, TextVariant, Tokens, Weight, pt, text, theme};
use merlin_ui::waiting::{TilesSize, tiles_while};

use super::shelf::{self, Arrivals, BARS, Hand, Opens, Parts, Picked, Rows, Shelf, Slot, bars_of};
use super::{Data, Library, Model, header, load_failed, now_ms, open_url};
use crate::sidebar_bookmarks::page_icon;

/// A day's heading, and a visit's row.
const HEADING: f32 = space::MD + space::XS + merlin_theme::tokens::font::line::CAPTION;
const TALL: f32 = shape::ROW;
/// The bars that stand for a time and a day while pages are being read.
const TIME: f32 = 30.0;
const DAY: f32 = 48.0;
const DAY_MS: f64 = 86_400_000.0;

const COUNT: Face = Face { variant: TextVariant::Caption, tone: Role::TextTertiary, weight: Weight::Regular, size: None };

pub(super) enum HistoryRow {
    Day { key: String, long: String, count: usize },
    Visit { index: usize, time: String },
}

/// The list on its way to a day.
struct Travel {
    down: SpringValue,
    /// Where it was put last. If it is elsewhere, someone scrolled.
    put: Option<(usize, f32)>,
}

/// What has been read of the history.
#[derive(Default)]
pub(super) struct Visits {
    pub text: String,
    items: Vec<HistoryItem>,
    rows: Vec<HistoryRow>,
    list: Rows,
    arrivals: Arrivals,
    last_heading: Option<usize>,
    done: bool,
    loading: bool,
    pub error: Option<String>,
    /// Each new search outdates the answers still on their way.
    pub generation: u64,
    pub debounce: Option<Task<()>>,
    /// Every day there is history for, newest first.
    days: Vec<HistoryDay>,
    /// The day the list is to go to as soon as it has been read.
    wanted: Option<String>,
    travel: Option<Travel>,
}

impl Visits {
    fn key(&self, index: usize) -> String {
        let item = &self.items[index];
        format!("{}\n{}", item.url, item.time)
    }

    /// The visits that show, in order, by what they are picked by.
    fn keys(&self, shelf: &Shelf) -> Vec<String> {
        let shown = |row: &HistoryRow| match row {
            HistoryRow::Visit { index, .. } if !shelf.gone(&self.items[*index].url) => Some(self.key(*index)),
            _ => None,
        };
        self.rows.iter().filter_map(shown).collect()
    }

    /// Every row's own key, headings included.
    fn row_keys(&self) -> Vec<String> {
        let key = |row: &HistoryRow| match row {
            HistoryRow::Day { key, .. } => key.clone(),
            HistoryRow::Visit { index, .. } => self.key(*index),
        };
        self.rows.iter().map(key).collect()
    }

    /// The pages of a day, by address.
    fn day_pages(&self, heading: usize) -> impl Iterator<Item = &str> {
        self.rows[heading + 1..].iter().map_while(|row| match row {
            HistoryRow::Visit { index, .. } => Some(self.items[*index].url.as_str()),
            HistoryRow::Day { .. } => None,
        })
    }

    /// A day's heading goes with the last of its pages, and comes back with
    /// the first.
    fn day_passage(&self, heading: usize, shelf: &Shelf) -> Option<Passage> {
        if shelf.still() {
            return None;
        }
        let mut passages = Vec::new();
        for page in self.day_pages(heading) {
            passages.push(shelf.passage(page)?);
        }
        let back = passages.iter().find(|passage| !passage.gone());
        back.or_else(|| passages.last()).copied()
    }

    /// How many pages of a day show.
    fn day_count(&self, heading: usize, all: usize, shelf: &Shelf) -> usize {
        if shelf.still() { all } else { self.day_pages(heading).filter(|page| !shelf.gone(page)).count() }
    }

    /// The visit next to row `at`, if it is one and shows.
    fn next_visit(&self, at: usize, up: bool, shelf: &Shelf) -> Option<String> {
        let mut at = at;
        loop {
            at = if up { at.checked_sub(1)? } else { at + 1 };
            let HistoryRow::Visit { index, .. } = self.rows.get(at)? else { return None };
            if !shelf.gone(&self.items[*index].url) {
                return Some(self.key(*index));
            }
        }
    }

    /// Index only the new visits. Keep the original data so deleting one URL
    /// can reveal visits previously folded under it as redirects.
    fn index(&mut self, start: usize) {
        if start == 0 {
            self.rows.clear();
            self.last_heading = None;
        }
        let mut dates = merlin_macos::dates::HistoryDates::default();
        for (index, item) in self.items.iter().enumerate().skip(start) {
            if let Some(HistoryRow::Visit { index: last, .. }) = self.rows.last()
                && repeats_visit(&self.items[*last], item)
            {
                continue;
            }
            let key = dates.day_key(item.time);
            if let Some(HistoryRow::Day { key: current, count, .. }) = self.last_heading.and_then(|i| self.rows.get_mut(i))
                && *current == key
            {
                *count += 1;
            } else {
                self.last_heading = Some(self.rows.len());
                self.rows.push(HistoryRow::Day { key, long: dates.long_day(item.time), count: 1 });
            }
            self.rows.push(HistoryRow::Visit { index, time: dates.time_of_day(item.time) });
        }
    }

    /// The browser has forgotten these pages.
    pub fn drop_pages(&mut self, urls: &[String], shelf: &mut Shelf) {
        let old = self.row_keys();
        self.items.retain(|item| !urls.contains(&item.url));
        self.index(0);
        let new = self.row_keys();
        self.list.change(&old, &new);
        shelf.forget(urls);
    }

    fn tall(&self, row: usize, shelf: &Shelf) -> f32 {
        match &self.rows[row] {
            HistoryRow::Visit { index, .. } if shelf.gone(&self.items[*index].url) => 0.0,
            HistoryRow::Visit { .. } => TALL,
            HistoryRow::Day { .. } if self.day_passage(row, shelf).is_some_and(Passage::gone) => 0.0,
            HistoryRow::Day { .. } => HEADING,
        }
    }

    /// How far down the list a row is.
    fn down_to(&self, row: usize, shelf: &Shelf) -> f32 {
        (0..row.min(self.rows.len())).map(|row| self.tall(row, shelf)).sum()
    }

    /// The row that is `down` the list, and how far into it that is.
    fn row_down(&self, down: f32, shelf: &Shelf) -> (usize, f32) {
        let mut left = down.max(0.0);
        for row in 0..self.rows.len() {
            let tall = self.tall(row, shelf);
            if left < tall {
                return (row, left);
            }
            left -= tall;
        }
        (self.rows.len(), 0.0)
    }

    fn heading(&self, day: &str) -> Option<usize> {
        self.rows.iter().position(|row| matches!(row, HistoryRow::Day { key, .. } if key == day))
    }

    /// The day the list shows: the last one whose heading is near its top.
    fn day_on_show(&self, shelf: &Shelf) -> Option<&str> {
        let top = self.list.top()?;
        let (mut row, mut left) = (top.item_ix, f32::from(top.offset_in_item) + space::XXL);
        while row + 1 < self.rows.len() && left >= self.tall(row, shelf) {
            left -= self.tall(row, shelf);
            row += 1;
        }
        self.rows[..(row + 1).min(self.rows.len())].iter().rev().find_map(|row| match row {
            HistoryRow::Day { key, .. } => Some(key.as_str()),
            HistoryRow::Visit { .. } => None,
        })
    }

    /// Sends the list to the heading of `day`, if it has been read.
    fn travel_to(&mut self, day: &str, shelf: &Shelf, reduce: bool) -> bool {
        let (Some(row), Some(top)) = (self.heading(day), self.list.top()) else { return false };
        let to = self.down_to(row, shelf);
        let whole = self.down_to(self.rows.len(), shelf) + super::FOOT;
        let to = f64::from(to.min((whole - self.list.height()).max(0.0)));
        if reduce {
            let (row, into) = self.row_down(to as f32, shelf);
            self.list.put(row, into);
            self.travel = None;
            return true;
        }
        let from = f64::from(self.down_to(top.item_ix, shelf) + f32::from(top.offset_in_item));
        let travel = self
            .travel
            .get_or_insert_with(|| Travel { down: SpringValue::at(motion::travels(), from).resting_within(0.5, 5.0), put: None });
        travel.down.aim(to);
        true
    }

    /// Takes the list along. Says whether it is still on its way.
    fn step(&mut self, shelf: &Shelf, now: Instant) -> bool {
        let Some(mut travel) = self.travel.take() else { return false };
        let at = self.list.top().map(|top| (top.item_ix, f32::from(top.offset_in_item)));
        if travel.put.is_some_and(|put| at != Some(put)) {
            return false;
        }
        let (row, into) = self.row_down(travel.down.tick(now) as f32, shelf);
        self.list.put(row, into);
        travel.put = self.list.top().map(|top| (top.item_ix, f32::from(top.offset_in_item)));
        let moving = travel.down.moving();
        self.travel = moving.then_some(travel);
        moving
    }
}

/// How much is read.
#[derive(Clone, Copy, Debug)]
enum Reads {
    Newest,
    /// The page before this moment, or everything back to that one.
    Before(f64, Option<f64>),
}

/// Reads the newest page of history, or the one it is searched for.
pub(super) fn load(data: &Data, model: &Model, cx: &mut App) {
    read(data, model, Reads::Newest, cx);
    if !data.read(cx).visits.days.is_empty() {
        return;
    }
    let days = model.read(cx).engine().clone().request(&Request::HistoryDays {}, cx);
    let data = data.clone();
    cx.spawn(async move |cx| {
        // A browser that can't count them leaves the days that were read.
        if let Ok(Answer::HistoryDays(days)) = days.await {
            data.update(cx, |d, cx| {
                d.visits.days = days;
                cx.notify();
            });
        }
    })
    .detach();
}

fn read(data: &Data, model: &Model, reads: Reads, cx: &mut App) {
    let (text, mine) = data.update(cx, |d, cx| {
        if let Reads::Newest = reads {
            d.visits.generation += 1;
            (d.visits.wanted, d.visits.travel) = (None, None);
        }
        d.visits.loading = true;
        cx.notify();
        (d.visits.text.clone(), d.visits.generation)
    });
    let (before, until) = match reads {
        Reads::Newest => (None, None),
        Reads::Before(before, until) => (Some(before), until),
    };
    let answer = model.read(cx).engine().clone().request(&Request::HistorySearch { text, before, until }, cx);
    let (data, model) = (data.clone(), model.clone());
    cx.spawn(async move |cx| {
        let answer = answer.await;
        let reduce = cx.update(|cx| theme(cx).reduce_motion);
        let wanted = data.update(cx, |d, cx| {
            if d.visits.generation != mine {
                return None;
            }
            let visits = &mut d.visits;
            visits.loading = false;
            let mut came = 0;
            match answer {
                Ok(Answer::History(page)) => {
                    came = page.items.len();
                    if before.is_some() {
                        let (start, rows) = (visits.items.len(), visits.rows.len());
                        visits.items.extend(page.items);
                        visits.index(start);
                        // On its way to a day the list goes past them all.
                        if until.is_none() {
                            visits.arrivals.more(rows);
                        }
                    } else {
                        visits.items = page.items;
                        visits.list = Rows::default();
                        visits.index(0);
                    }
                    visits.done = page.done;
                    visits.error = None;
                }
                Ok(other) => visits.error = Some(format!("history.search answered {other:?}")),
                Err(error) => visits.error = Some(error.0),
            }
            cx.notify();
            let day = visits.wanted.take()?;
            // The pointer may have gone further meanwhile.
            (!visits.travel_to(&day, &d.shelf, reduce) && came > 0).then_some(day)
        });
        if let Some(day) = wanted {
            cx.update(|cx| go_to(&data, &model, &day, cx));
        }
    })
    .detach();
}

/// Takes the list to `day`, reading everything back to it first if need be.
fn go_to(data: &Data, model: &Model, day: &str, cx: &mut App) {
    let reduce = theme(cx).reduce_motion;
    let reads = data.update(cx, |d, cx| {
        cx.notify();
        if d.visits.travel_to(day, &d.shelf, reduce) {
            d.visits.wanted = None;
            return None;
        }
        let waits = d.visits.wanted.replace(day.to_owned()).is_some() && d.visits.loading;
        let mut dates = merlin_macos::dates::HistoryDates::default();
        let start = d.visits.days.iter().find(|other| dates.day_key(other.start) == day)?.start;
        let before = d.visits.items.last()?.time;
        (!waits && !d.visits.loading).then_some(Reads::Before(before, Some(start)))
    });
    if let Some(reads) = reads {
        read(data, model, reads, cx);
    }
}

/// What the rows picked are, and how they are taken out.
fn gather(data: &Data, cx: &App) -> Picked {
    let d = data.read(cx);
    let mut pages: Vec<String> = Vec::new();
    for (index, item) in d.visits.items.iter().enumerate() {
        if d.shelf.picking.has(&d.visits.key(index)) && !pages.contains(&item.url) {
            pages.push(item.url.clone());
        }
    }
    Picked { opens: Opens::Pages(pages.clone()), links: pages.clone(), taken: Some(Taken::History(pages)) }
}

/// Bars where a day's heading and its pages will be.
fn standing(theme: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let light = ListLight::now("history-light", window, cx);
    let heading = div().h(pt(HEADING)).px(pt(space::SM)).pb(pt(space::XS)).flex().items_end().child(bar(DAY, &light, theme));
    let rows = (0..BARS).map(|index| {
        let (title, host) = bars_of(index);
        div()
            .h(pt(TALL))
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(space::MD))
            .px(pt(space::SM + space::HAIR))
            .child(div().w(pt(geometry::TIME_COLUMN)).flex_none().child(bar(TIME, &light, theme)))
            .child(bone(geometry::FAVICON, geometry::FAVICON, &light, theme))
            .child(div().flex_1().min_w_0().child(bar(title, &light, theme)))
            .child(div().w(pt(geometry::HISTORY_HOST)).flex_none().child(bar(host, &light, theme)))
            .child(div().w(pt(geometry::CONTROL)).flex_none())
    });
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .pl(pt(space::MD))
        .pr(pt(shape::RULER))
        .child(light.frame())
        .child(heading)
        .children(rows)
        .into_any_element()
}

/// The ruler, once there is more than one day to go to.
fn days(data: &Data, model: &Model, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let mut dates = merlin_macos::dates::HistoryDates::default();
    let (today, yesterday) = (dates.day_key(now_ms()), dates.day_key(now_ms() - DAY_MS));
    let d = data.read(cx);
    let (visits_, shelf) = (&d.visits, &d.shelf);
    // What a day's heading says counts for the ruler too, except for the
    // last day read, which may not be all there.
    let mut read: HashMap<&str, usize> = HashMap::new();
    let mut days: Vec<(String, String, usize)> = Vec::new();
    for (row, heading) in visits_.rows.iter().enumerate() {
        let HistoryRow::Day { key, long, count } = heading else { continue };
        let count = visits_.day_count(row, *count, shelf);
        if Some(row) != visits_.last_heading || visits_.done {
            read.insert(key, count);
        }
        days.push((key.clone(), long.clone(), count));
    }
    if visits_.text.is_empty() && !visits_.days.is_empty() {
        let day = |day: &HistoryDay| {
            let key = dates.day_key(day.start);
            let count = read.get(key.as_str()).copied().unwrap_or(day.visits as usize);
            (key, dates.long_day(day.start), count)
        };
        days = visits_.days.iter().map(day).collect();
    }
    days.retain(|(_, _, count)| *count > 0);
    let at = visits_.day_on_show(shelf).and_then(|day| days.iter().position(|(key, _, _)| key == day)).unwrap_or(0);
    if days.len() < 2 || visits_.rows.is_empty() {
        return None;
    }
    let marks: Rc<[Day]> = days
        .iter()
        .map(|(key, long, count)| Day { name: day_label(key, &today, &yesterday, long).into(), visits: *count })
        .collect();
    let (data, model) = (data.clone(), model.clone());
    let keys: Vec<String> = days.into_iter().map(|(key, _, _)| key).collect();
    Some(ruler("history-days", marks, at, Rc::new(move |day, _, cx| go_to(&data, &model, &keys[day], cx)), window, cx))
}

pub(super) fn history<T>(library: &Library, model: &Model, window: &mut Window, cx: &mut Context<T>) -> (AnyElement, Hand) {
    let theme = theme(cx);
    let data = library.data.clone();
    let (count, done, loading, error, searched, before, showing) = {
        let (visits, shelf) = (&data.read(cx).visits, &data.read(cx).shelf);
        (
            visits.rows.len(),
            visits.done,
            visits.loading,
            visits.error.clone(),
            !visits.text.is_empty(),
            visits.items.last().map(|i| i.time),
            shelf.still() || !visits.keys(shelf).is_empty(),
        )
    };
    let mut list: Vec<AnyElement> = Vec::new();
    if let Some(error) = error.clone() {
        if count == 0 && !loading {
            let (retry, retry_model) = (data.clone(), model.clone());
            list.push(load_failed("history", error, move |cx| load(&retry, &retry_model, cx), window, cx));
        } else if count > 0 {
            list.push(notice("history-error", NoticeTone::Error, error, window, cx).into_any_element());
        }
    }
    if !loading && (count == 0 || (done && !showing)) && error.is_none() {
        let (title, detail) =
            if searched { ("Nothing matches", "Try other words.") } else { ("No history yet", "Pages you visit appear here.") };
        list.push(empty_state("clock", title, Some(detail.into()), None, window, cx).into_any_element());
    }
    let waiting = loading && count == 0;
    let bars = data.update(cx, |d, cx| d.visits.arrivals.bars(waiting, window, cx)).then(|| standing(&theme, window, cx));
    let waits = tiles_while("history-loading", loading && count > 0, TilesSize::Large, window, cx);
    let footer = count > 0 && (waits.is_some() || !done);
    let rows = data.update(cx, |d, _| d.visits.list.state(count + usize::from(footer)));
    if data.update(cx, |d, _| d.visits.step(&d.shelf, Instant::now())) {
        window.request_animation_frame();
    }
    let hand = {
        let (order, row_at, picked) = (data.clone(), data.clone(), data.clone());
        Hand {
            rows: rows.clone(),
            order: Rc::new(move |cx| order.read(cx).visits.keys(&order.read(cx).shelf)),
            row_at: Rc::new(move |at, cx| match row_at.read(cx).visits.rows.get(at)? {
                HistoryRow::Visit { index, .. } => Some(row_at.read(cx).visits.key(*index)),
                HistoryRow::Day { .. } => None,
            }),
            gather: Rc::new(move |cx| gather(&picked, cx)),
        }
    };
    let (row_data, row_model, row_hand) = (data.clone(), model.clone(), hand.clone());
    let mut dates = merlin_macos::dates::HistoryDates::default();
    let reduce = theme.reduce_motion;
    let give = use_give("library-history-give", &rows, window, cx);
    let row_of = move |index: usize, window: &mut Window, cx: &mut App| match row_data.read(cx).visits.rows.get(index) {
        Some(HistoryRow::Day { key, long, count }) => {
            let today = dates.day_key(now_ms());
            let yesterday = dates.day_key(now_ms() - DAY_MS);
            let (visits_, shelf) = (&row_data.read(cx).visits, &row_data.read(cx).shelf);
            let (passage, count) = (visits_.day_passage(index, shelf), visits_.day_count(index, *count, shelf));
            let (label, key) = (day_label(key, &today, &yesterday, long), key.clone());
            let many = rolling(SharedString::from(format!("history-count-{key}")), visits(count), COUNT, &theme, window, cx);
            let heading = div()
                .w_full()
                .h(pt(HEADING))
                .flex_none()
                .flex()
                .flex_row()
                .items_end()
                .px(pt(space::SM))
                .pb(pt(space::XS))
                .child(div().flex_1().child(text(label, TextVariant::Group, None, &theme)))
                .child(many);
            departing(ElementId::Name(format!("history-day-{key}").into()), passage, reduce, heading, window, cx)
        }
        Some(HistoryRow::Visit { index: visit, time }) => {
            let (visit, time) = (*visit, time.clone());
            let (down, strength) = row_data.read(cx).visits.arrivals.rise(index, reduce, window);
            let row = history_row(&row_data, &row_model, &row_hand, index, visit, time, window, cx);
            if strength >= 1.0 { row } else { div().relative().top(pt(down)).opacity(strength).child(row).into_any_element() }
        }
        None => match tiles_while("history-loading", loading, TilesSize::Large, window, cx) {
            Some(waits) => div().flex().justify_center().p(pt(space::MD)).child(waits).into_any_element(),
            None => {
                let (more, more_model) = (row_data.clone(), row_model.clone());
                Button::new("history-older", "Show Older")
                    .variant(ButtonVariant::Ghost)
                    .on_click(move |_, _, cx| {
                        if let Some(before) = before {
                            read(&more, &more_model, Reads::Before(before, None), cx);
                        }
                    })
                    .into_any_element()
            }
        },
    };
    let scroll = gpui::list(rows, stretchy_rows(row_of)).size_full().pl(pt(space::MD)).pr(pt(shape::RULER)).pb(pt(super::FOOT));
    let scroll = give.around(scroll);
    let over = bars.into_iter().chain(days(&data, model, window, cx)).collect();
    let body = shelf::body("library-history", scroll, over, &data, model, &hand, window, cx);
    let all = div()
        .size_full()
        .flex()
        .flex_col()
        .child(header(&library.history_field, None))
        .children(list)
        .child(body)
        .into_any_element();
    (all, hand)
}

/// A visit: when, what and where, with a remove button on hover.
#[allow(clippy::too_many_arguments, reason = "where the row is, and what it shows")]
fn history_row(
    data: &Data,
    model: &Model,
    hand: &Hand,
    at: usize,
    visit: usize,
    time: String,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let d = data.read(cx);
    let (item, key) = (d.visits.items[visit].clone(), d.visits.key(visit));
    let (above, below) = (d.visits.next_visit(at, true, &d.shelf), d.visits.next_visit(at, false, &d.shelf));
    let title = if item.title.is_empty() { item.url.clone() } else { item.title.clone() };
    let slot = Slot {
        id: format!("history-{}-{}", item.url, item.time),
        joined: d.joined(above.as_deref(), below.as_deref()),
        pick: Some(key),
        take: Some(Taken::History(vec![item.url.clone()])),
        title: title.clone(),
        // A drag from the icon draws over rows instead.
        by_hand: Some(geometry::TIME_COLUMN + space::XXL * 2.0),
        edge: RowEdge::default(),
        arriving: d.visits.arrivals.row(at, theme(cx).reduce_motion),
    };
    let icon = page_icon(model, &item.url, cx);
    let (row_data, row_model) = (data.clone(), model.clone());
    let draw = move |parts: Parts, window: &mut Window, cx: &mut App| {
        let theme = theme(cx);
        let Parts { mark, hovered, pick, arriving } = parts;
        let id = ElementId::Name(format!("history-open-{}-{}", item.url, item.time).into());
        let interaction = Interaction::of(&id, window, cx);
        let bin = ElementId::Name(format!("history-remove-{}-{}", item.url, item.time).into());
        let label = if item.domain.is_empty() { title.clone() } else { format!("{title}, {}", item.domain) };
        let words = |words: String, variant: TextVariant, tone: Role, stood: f32, window: &mut Window, cx: &mut App| {
            let set = || text(words.clone(), variant, Some(tone), &theme).weight(Weight::Regular);
            let own = if arriving.moving() { natural_width(set().whitespace_nowrap(), window, cx) } else { 0.0 };
            arriving.words(set().truncate().into_any_element(), own, stood, &theme)
        };
        let (stood, host_stood) = bars_of(at);
        let when = words(time, TextVariant::Label, Role::TextSecondary, TIME, window, cx);
        let what = words(title.clone(), TextVariant::Body, Role::TabText, stood, window, cx);
        let host = words(item.domain.clone(), TextVariant::Label, Role::TextSecondary, host_stood, window, cx);
        let (open_model, url, picks) = (row_model.clone(), item.url.clone(), pick.clone());
        let open = div()
            .id(id)
            .role(gpui::Role::Button)
            .track_focus(&interaction.focus)
            .aria_label(SharedString::from(label))
            .flex_1()
            .min_w_0()
            .self_stretch()
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(space::MD))
            .px(pt(space::SM + space::HAIR))
            .cursor_pointer()
            .on_click(move |event, _, cx| {
                if !shelf::picks(&picks, event.modifiers(), cx) {
                    open_url(&open_model, url.clone(), cx);
                }
            })
            .child(div().w(pt(geometry::TIME_COLUMN)).flex_none().child(when))
            .child(mark)
            .child(div().flex_1().min_w_0().child(what))
            .child(div().w(pt(geometry::HISTORY_HOST)).max_w(gpui::relative(0.33)).flex_none().child(host));
        let space = pick.map(|pick| -> RunAction { Rc::new(move |_, cx| pick(false, cx)) });
        let open = hears_space(open, &interaction.focus, space);
        let taken = Taken::History(vec![item.url.clone()]);
        let bin = IconButton::new(bin, format!("Remove {title} from history"), "trash")
            .size(IconButtonSize::Small)
            .on_click(move |_, _, cx| shelf::take(&row_data, &row_model, taken.clone(), 1, false, cx));
        let bin =
            div().w(pt(geometry::CONTROL)).flex_none().flex().items_center().when(!hovered, |slot| slot.opacity(0.0)).child(bin);
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .h(pt(TALL))
            .radius(Radius::Row)
            .fill(if hovered { Role::FillHover } else { Role::FillTransparent }, &theme)
            .child(open)
            .child(bin)
            .into_any_element()
    };
    shelf::slot(slot, icon, data, model, hand, window, cx, Box::new(draw))
}

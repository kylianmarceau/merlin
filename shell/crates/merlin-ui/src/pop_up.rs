//! A pop-up: the value chosen, with ⌃⌄. Pressed, the value itself unfolds
//! into the list of choices, its own row staying where the value was, and
//! folds back around the one that is taken.
//!
//! It answers as the Mac's own pop-up menus do: a click, or press, drag and
//! let go; the arrow keys, Home and End; the first letters of a choice;
//! Return or Space to take one, Escape or a press outside to leave it.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, AvailableSpace, ClickEvent, ElementId, Entity, FocusHandle, FontWeight, KeyDownEvent, MouseButton, Pixels,
    Point, Role as AxRole, ScrollEvent, SharedString, Window, canvas, deferred, div, point, prelude::*,
};
use merlin_theme::chrome::{menu_ink, panel_theme};
use merlin_theme::motion::controls::choices as motion;
use merlin_theme::motion::curve;
use merlin_theme::tokens::{controls as shape, font, geometry, opacity, space};
use merlin_theme::{Role, Theme};

use crate::button::warmed;
use crate::dismiss;
use crate::icon::{IconSize, IconWeight, icon, icon_ink};
use crate::leaving::Ghost;
use crate::motion::SpringValue;
use crate::popover::Frame;
use crate::press::Interaction;
use crate::style::{Radius, Space, TextVariant, ThemeScope, Tokens, Weight, color, pt, text, text_size_width, theme};
use crate::surface::{Elevation, Level, PopoverSurface};

type OnChange = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;

/// The chosen value with ⌃⌄, as Ardia's settings rows have, and the list it
/// unfolds into.
#[derive(IntoElement)]
pub struct PopUp {
    id: ElementId,
    label: SharedString,
    value: SharedString,
    options: Vec<(SharedString, SharedString)>,
    disabled: bool,
    on_change: Option<OnChange>,
}

debug_fields!(PopUp { id, label, value, options, disabled });

impl PopUp {
    /// `options` are (value, title) pairs.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
        options: Vec<(SharedString, SharedString)>,
    ) -> Self {
        Self { id: id.into(), label: label.into(), value: value.into(), options, disabled: false, on_change: None }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_change(mut self, handler: impl Fn(SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// Where the list rests: its pane, the left edge of the words in it, and how
/// far its rows are scrolled when there are more than fit.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rest {
    pane: Frame,
    words: f32,
    scrolled: f32,
}

/// What decides where the list rests.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    button: Frame,
    /// The left edge of the button's words, and how wide the widest choice is.
    words: f32,
    widest: f32,
    count: usize,
    window: (f32, f32),
}

/// How tall the list is with every row in it.
fn whole(count: usize) -> f32 {
    count as f32 * shape::CHOICE + 2.0 * shape::CHOICES_INSET
}

impl Place {
    /// The list with the row `chosen` over the button, words over words,
    /// as far as the window has room for it.
    fn rest(&self, chosen: usize) -> Rest {
        let (wide, _) = self.window;
        let left = self.words - shape::CHOICE_TICK - shape::CHOICES_INSET;
        let needs = self.widest + shape::CHOICE_TICK + shape::CHOICE_END + 2.0 * shape::CHOICES_INSET;
        let width =
            needs.max(self.button.x + self.button.width + shape::CHOICES_INSET - left).min(wide - 2.0 * shape::CHOICES_ENDS);
        let x = left.min(wide - shape::CHOICES_ENDS - width).max(shape::CHOICES_ENDS);

        let (whole, high, low) = (whole(self.count), shape::CHOICES_ENDS, self.window.1 - shape::CHOICES_ENDS);
        let tall = whole.min(shape::CHOICES_TALL).min((low - high).max(0.0));
        let before = shape::CHOICES_INSET + chosen as f32 * shape::CHOICE;
        // Where the whole list would start for the row to be over the button.
        let start = self.button.y + self.button.height / 2.0 - shape::CHOICE / 2.0 - before;
        // A long one shows as many rows before the chosen one as after it,
        // and is shorter when that keeps the row where it is.
        let top = start + (before + shape::CHOICE / 2.0 - tall / 2.0).clamp(0.0, whole - tall);
        let gives = if whole > tall { tall / 2.0 } else { 0.0 };
        let (above, below) = ((high - top).clamp(0.0, gives), (top + tall - low).clamp(0.0, gives));
        let tall = tall - above.max(below);
        let y = (top + above).clamp(high, (low - tall).max(high));
        Rest {
            pane: Frame::new(x, y, width, tall),
            words: x + shape::CHOICES_INSET + shape::CHOICE_TICK,
            scrolled: (y - start).clamp(0.0, whole - tall),
        }
    }
}

fn mix(from: f32, to: f32, share: f64) -> f32 {
    from + (to - from) * share as f32
}

/// The pane `way` of the way from the button to where the list rests.
fn between(button: Frame, rest: Frame, way: f64) -> Frame {
    let edges = |frame: Frame| (frame.x, frame.y, frame.x + frame.width, frame.y + frame.height);
    let (a, b) = (edges(button), edges(rest));
    let (left, top, right, foot) = (mix(a.0, b.0, way), mix(a.1, b.1, way), mix(a.2, b.2, way), mix(a.3, b.3, way));
    Frame::new(left, top, (right - left).max(0.0), (foot - top).max(0.0))
}

/// Letters typed close together, which find a choice by how it starts.
#[derive(Debug, Default)]
struct Typed {
    letters: String,
    last: Option<Instant>,
}

impl Typed {
    fn going(&self, now: Instant) -> bool {
        self.last.is_some_and(|last| now.duration_since(last) < motion::TYPED)
    }

    /// The choice `letter` leads to, from `lit`: the first that starts with
    /// what was typed. One letter again and again goes through those that
    /// start with it.
    fn find(&mut self, letter: &str, titles: &[SharedString], lit: Option<usize>, now: Instant) -> Option<usize> {
        if !self.going(now) {
            self.letters.clear();
        }
        self.last = Some(now);
        self.letters.push_str(&letter.to_lowercase());
        let starts = |with: &str| {
            let with = with.to_owned();
            move |title: &SharedString| title.to_lowercase().starts_with(&with)
        };
        if let Some(found) = titles.iter().position(starts(&self.letters)) {
            return Some(found);
        }
        let first = self.letters.chars().next()?;
        if !self.letters.chars().all(|other| other == first) {
            return None;
        }
        let with = starts(&first.to_string());
        let from = lit.map_or(0, |lit| lit + 1);
        (from..titles.len()).chain(0..from.min(titles.len())).find(|row| with(&titles[*row]))
    }
}

/// What the list is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stage {
    #[default]
    Shut,
    Open,
    /// A row was taken: it blinks.
    Taken(Instant),
    /// It folds back into the button.
    Folds(Instant),
}

/// The list between frames.
#[derive(Debug)]
struct List {
    stage: Stage,
    way: SpringValue,
    opened: Option<Instant>,
    /// The row that stays where the value is.
    around: usize,
    /// The row the pointer or the keys are at. It has the keyboard.
    lit: Option<usize>,
    /// Where it rests, and what that was worked out from.
    rest: Option<(Place, Rest)>,
    /// The press that opened it, until the button is let go.
    press: Option<(Point<Pixels>, Instant)>,
    /// Where the pointer last was: only one that moves picks a row.
    pointer: Option<Point<Pixels>>,
    typed: Typed,
    rows: Vec<FocusHandle>,
}

impl Default for List {
    fn default() -> Self {
        Self {
            stage: Stage::Shut,
            way: SpringValue::at(motion::opens(), 0.0),
            opened: None,
            around: 0,
            lit: None,
            rest: None,
            press: None,
            pointer: None,
            typed: Typed::default(),
            rows: Vec::new(),
        }
    }
}

/// The list in one frame.
#[derive(Clone, Copy, Debug)]
struct Seen {
    way: f64,
    /// Since it opened, until its last row has come.
    since: Option<Duration>,
    /// How far the other rows have gone, and the light on the one it is at.
    gone: f64,
    light: f32,
    moving: bool,
}

impl List {
    fn shown(&self) -> bool {
        self.stage != Stage::Shut
    }

    fn open(&self) -> bool {
        self.stage == Stage::Open
    }

    fn unfold(&mut self, chosen: usize, press: Option<Point<Pixels>>, now: Instant) {
        self.stage = Stage::Open;
        self.way = SpringValue::at(motion::opens(), 0.0);
        self.way.aim(1.0);
        self.opened = Some(now);
        (self.around, self.lit, self.rest) = (chosen, Some(chosen), None);
        self.press = press.map(|at| (at, now));
        self.pointer = press;
        self.typed = Typed::default();
    }

    /// Folds back around the row it came from.
    fn fold(&mut self, now: Instant) {
        if self.open() {
            self.stage = Stage::Folds(now);
            self.press = None;
        }
    }

    /// Folds around `row`, which was taken.
    fn take(&mut self, row: usize, now: Instant) {
        if self.open() {
            self.stage = Stage::Taken(now);
            (self.around, self.lit, self.press) = (row, Some(row), None);
        }
    }

    /// Where it rests for the button as it is now. Once it folds, where it
    /// rested last.
    fn place(&mut self, place: Place) -> Rest {
        match self.rest {
            Some((of, rest)) if of == place || !self.open() => rest,
            _ => {
                let rest = place.rest(self.around);
                self.rest = Some((place, rest));
                rest
            }
        }
    }

    fn scroll(&mut self, by: f32) {
        if let Some((place, rest)) = &mut self.rest {
            let most = (whole(place.count) - rest.pane.height).max(0.0);
            rest.scrolled = (rest.scrolled + by).clamp(0.0, most);
        }
    }

    /// Goes to `row`, and brings it into view.
    fn go(&mut self, row: usize) {
        self.lit = Some(row);
        if let Some((_, rest)) = &self.rest {
            let top = shape::CHOICES_INSET + row as f32 * shape::CHOICE;
            let (above, below) = (top - shape::CHOICES_INSET, top + shape::CHOICE + shape::CHOICES_INSET);
            let by = (above - rest.scrolled).min(0.0) + (below - rest.pane.height - rest.scrolled).max(0.0);
            self.scroll(by);
        }
    }

    /// The row under `at`.
    fn row_at(&self, at: Point<Pixels>) -> Option<usize> {
        let (place, rest) = self.rest?;
        let (x, y) = (f32::from(at.x), f32::from(at.y));
        let pane = rest.pane;
        if x < pane.x || x > pane.x + pane.width || y < pane.y || y > pane.y + pane.height {
            return None;
        }
        let row = (y - pane.y - shape::CHOICES_INSET + rest.scrolled) / shape::CHOICE;
        (row >= 0.0 && (row as usize) < place.count).then_some(row as usize)
    }

    /// The pointer went to `at`. Says whether another row is lit.
    fn point(&mut self, at: Point<Pixels>) -> bool {
        if self.pointer == Some(at) || !self.open() {
            return false;
        }
        self.pointer = Some(at);
        let row = self.row_at(at);
        let changed = row.is_some() && row != self.lit;
        if row.is_some() {
            self.lit = row;
        }
        changed
    }

    /// Whether the press that opened it, let go at `at`, was a drag to a row
    /// rather than a click.
    fn dragged(&mut self, at: Point<Pixels>, now: Instant) -> bool {
        self.press.take().is_some_and(|(from, since)| {
            let far = (f32::from(at.x - from.x)).hypot(f32::from(at.y - from.y)) > motion::DRAG;
            far || now.duration_since(since) > motion::HELD
        })
    }

    fn step(&mut self, reduce: bool, now: Instant) -> Seen {
        if let Stage::Taken(at) = self.stage
            && (reduce || now.duration_since(at) >= motion::TAKEN)
        {
            self.stage = Stage::Folds(now);
        }
        if let Stage::Folds(_) = self.stage {
            self.way.aim_on(motion::folds(), 0.0);
        }
        if reduce {
            self.way.jump(self.way.target());
        }
        let way = self.way.tick(now);
        let (gone, light) = match self.stage {
            Stage::Taken(at) if now.duration_since(at) < motion::BLINK => (0.0, 0.0),
            Stage::Folds(since) => {
                let gone = (now.duration_since(since).as_secs_f64() / motion::GOES.as_secs_f64()).min(1.0);
                (curve::EXIT.ease(gone), 1.0 - gone as f32)
            }
            _ => (0.0, 1.0),
        };
        let last = motion::AFTER + motion::NEXT * motion::MOST + motion::COMES;
        let since = self.opened.map(|opened| now.duration_since(opened)).filter(|since| !reduce && *since < last);
        if matches!(self.stage, Stage::Folds(_)) && !self.way.moving() {
            self.stage = Stage::Shut;
        }
        let moving = self.way.moving() || since.is_some() || matches!(self.stage, Stage::Taken(_) | Stage::Folds(_));
        Seen { way, since, gone, light, moving }
    }
}

/// How far a row has come that is `away` rows from the one that stays.
fn come(away: usize, since: Option<Duration>) -> f64 {
    let Some(since) = since.filter(|_| away > 0) else { return 1.0 };
    let after = motion::AFTER + motion::NEXT * (away as u32).min(motion::MOST);
    curve::SLIDE.ease((since.saturating_sub(after).as_secs_f64() / motion::COMES.as_secs_f64()).min(1.0))
}

/// What the list is drawn from.
struct Choices {
    id: ElementId,
    label: SharedString,
    options: Vec<(SharedString, SharedString)>,
    chosen: Option<usize>,
    list: Entity<List>,
    button: FocusHandle,
    change: OnChange,
}

impl Choices {
    /// Takes `row`: the change is made at once, and the list folds around it.
    fn take(&self, row: usize, window: &mut Window, cx: &mut App) {
        if !self.list.read(cx).open() {
            return;
        }
        self.list.update(cx, |list, cx| {
            list.take(row, Instant::now());
            cx.notify();
        });
        window.focus(&self.button, cx);
        if let Some((value, _)) = self.options.get(row).filter(|_| Some(row) != self.chosen) {
            (self.change)(value.clone(), window, cx);
        }
    }

    /// Leaves it without taking anything.
    fn leave(&self, window: &mut Window, cx: &mut App) {
        if !self.list.read(cx).open() {
            return;
        }
        self.list.update(cx, |list, cx| {
            list.fold(Instant::now());
            cx.notify();
        });
        window.focus(&self.button, cx);
    }

    fn unfold(&self, press: Option<Point<Pixels>>, window: &mut Window, cx: &mut App) {
        let chosen = self.chosen.unwrap_or(0);
        let row = self.list.update(cx, |list, cx| {
            list.rows.resize_with(self.options.len(), || cx.focus_handle());
            list.unfold(chosen, press, Instant::now());
            cx.notify();
            list.rows.get(chosen).cloned()
        });
        // After the press has given the button the focus.
        if let Some(row) = row {
            window.defer(cx, move |window, cx| window.focus(&row, cx));
        }
    }

    /// Lights the row that has the keyboard.
    fn go(&self, row: usize, window: &mut Window, cx: &mut App) {
        let handle = self.list.update(cx, |list, cx| {
            list.go(row);
            cx.notify();
            list.rows.get(row).cloned()
        });
        if let Some(handle) = handle {
            window.focus(&handle, cx);
        }
    }

    /// A key while the list is open. Says whether it was one of the list's.
    fn key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
        let keys = &event.keystroke;
        if keys.modifiers.platform || keys.modifiers.control || keys.modifiers.function && keys.key.len() == 1 {
            return false;
        }
        let now = Instant::now();
        let (lit, typing) = {
            let list = self.list.read(cx);
            (list.lit, list.typed.going(now))
        };
        let last = self.options.len().saturating_sub(1);
        let page = (shape::CHOICES_TALL / shape::CHOICE) as usize - 2;
        let to = match keys.key.as_str() {
            "up" if keys.modifiers.alt => 0,
            "down" if keys.modifiers.alt => last,
            "up" => lit.map_or(last, |lit| lit.saturating_sub(1)),
            "down" => lit.map_or(0, |lit| (lit + 1).min(last)),
            "home" => 0,
            "end" => last,
            "pageup" => lit.map_or(0, |lit| lit.saturating_sub(page)),
            "pagedown" => lit.map_or(last, |lit| (lit + page).min(last)),
            "tab" => {
                self.leave(window, cx);
                return true;
            }
            // The row that has the keyboard is pressed as they are let go.
            "enter" => return lit.is_none(),
            "space" if !typing => return lit.is_none(),
            _ => {
                let Some(letter) = keys.key_char.as_deref().filter(|letter| !letter.chars().any(char::is_control)) else {
                    return false;
                };
                let titles: Vec<SharedString> = self.options.iter().map(|(_, title)| title.clone()).collect();
                let found = self.list.update(cx, |list, _| list.typed.find(letter, &titles, lit, now));
                match found {
                    Some(found) => found,
                    None => return true,
                }
            }
        };
        self.go(to, window, cx);
        true
    }
}

/// How wide a choice's words are, in the button and in the list alike.
fn wide(title: &SharedString, window: &Window) -> f32 {
    text_size_width(title, TextVariant::Body, Weight::Medium, TextVariant::Body.style().size, window)
}

/// The list, for a button at `button`: everything in it is placed in the
/// window.
fn unfolded(choices: &Rc<Choices>, button: Frame, theme: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let view = window.viewport_size();
    let words = button.x + space::XS;
    let widest = choices.options.iter().map(|(_, title)| wide(title, window)).fold(0.0, f32::max);
    let window_size = (f32::from(view.width), f32::from(view.height));
    let place = Place { button, words, widest, count: choices.options.len(), window: window_size };
    let now = Instant::now();
    let (seen, rest, around, lit, open, handles) = choices.list.update(cx, |list, cx| {
        list.rows.resize_with(choices.options.len(), || cx.focus_handle());
        let rest = list.place(place);
        let seen = list.step(theme.reduce_motion, now);
        (seen, rest, list.around, list.lit, list.open(), list.rows.clone())
    });
    if seen.moving {
        window.request_animation_frame();
    }

    let pane = between(button, rest.pane, seen.way);
    let (near, shade) = (seen.way.clamp(0.0, 1.0), (seen.way / motion::PLATE).clamp(0.0, 1.0) as f32);
    let round = mix(button.height / 2.0, Radius::Bubble.value(), near);
    // The row that stays goes from the button's middle to its place.
    let over = button.y + button.height / 2.0 - shape::CHOICE / 2.0 - around as f32 * shape::CHOICE;
    let first = mix(over, rest.pane.y + shape::CHOICES_INSET - rest.scrolled, seen.way) - pane.y;
    let left = mix(words, rest.words, seen.way) - pane.x - shape::CHOICES_INSET;
    let rows = choices.options.iter().zip(&handles).enumerate().map(|(index, ((_, title), handle))| {
        let stays = index == around;
        let come = come(index.abs_diff(around), seen.since);
        let strength = if stays { 1.0 } else { come * (1.0 - seen.gone) } as f32;
        let from = (1.0 - come) as f32 * if index > around { -shape::CHOICE_FROM } else { shape::CHOICE_FROM };
        let light = if lit == Some(index) { seen.light * shade } else { 0.0 };
        let ink = theme.colors.text_primary.towards(menu_ink(theme), light);
        let accent = theme.colors.accent;
        let taken = choices.clone();
        let ticked = choices.chosen == Some(index);
        let mark = ticked.then(|| {
            div()
                .absolute()
                .left(pt(left - shape::CHOICE_TICK))
                .w(pt(shape::CHOICE_TICK))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .opacity(near as f32 * (1.0 - seen.gone as f32))
                .child(icon_ink("checkmark", ink, IconSize::Chevron.points(), IconWeight::Bold, window, cx))
        });
        div()
            .id(("choice", index))
            .role(AxRole::MenuItemRadio)
            .aria_label(title.clone())
            .aria_selected(ticked)
            .track_focus(handle)
            .absolute()
            .left(pt(shape::CHOICES_INSET))
            .right(pt(shape::CHOICES_INSET))
            .top(pt(first + index as f32 * shape::CHOICE + from))
            .h(pt(shape::CHOICE))
            .rounded(pt(Radius::Bubble.value() - shape::CHOICES_INSET))
            .opacity(strength)
            .when(light > 0.0, |row| row.bg(color(accent.with_alpha(accent.a * light))))
            .children(mark)
            .child(
                div().absolute().left(pt(left)).right(pt(space::XS)).h_full().flex().flex_row().items_center().child(
                    text(title.clone(), TextVariant::Body, None, theme)
                        .font_weight(FontWeight(font::weight::MEDIUM))
                        .text_color(color(ink))
                        .truncate(),
                ),
            )
            .on_click(move |_, window, cx| taken.take(index, window, cx))
    });
    let rows = div().size_full().relative().children(rows.collect::<Vec<_>>());

    let (scrolls, moves, lets, drops, leaves, presses) =
        (choices.clone(), choices.clone(), choices.clone(), choices.clone(), choices.clone(), choices.clone());
    let list = div()
        .id("choices")
        .role(AxRole::Menu)
        .aria_label(choices.label.clone())
        .absolute()
        .left(pt(pane.x))
        .top(pt(pane.y))
        .w(pt(pane.width))
        .h(pt(pane.height))
        .occlude()
        .child(
            div()
                .absolute()
                .inset_0()
                .opacity(shade)
                .child(PopoverSurface::new().fill(Role::SurfacePopoverSolid).radius(round).elevation(Elevation::Menu)),
        )
        .child(div().absolute().inset_0().rounded(pt(round)).overflow_hidden().child(rows))
        .on_scroll(move |event: &ScrollEvent, window, cx| {
            let by = -f32::from(event.delta.pixel_delta(pt(shape::CHOICE)).y);
            scrolls.list.update(cx, |list, cx| {
                list.scroll(by);
                // The row that came under the pointer is the one it is at.
                if let Some(row) = list.row_at(event.position) {
                    list.lit = Some(row);
                }
                cx.notify();
            });
            focus_lit(&scrolls, window, cx);
            cx.stop_propagation();
        })
        .on_mouse_move(move |event, window, cx| {
            if moves.list.update(cx, |list, _| list.point(event.position)) {
                moves.list.update(cx, |_, cx| cx.notify());
                focus_lit(&moves, window, cx);
            }
        })
        .on_mouse_up(MouseButton::Left, move |event, window, cx| {
            let (dragged, row) =
                lets.list.update(cx, |list, _| (list.dragged(event.position, Instant::now()), list.row_at(event.position)));
            if let Some(row) = row.filter(|_| dragged) {
                lets.take(row, window, cx);
            }
        })
        .on_mouse_up_out(MouseButton::Left, move |event, window, cx| {
            if drops.list.update(cx, |list, _| list.dragged(event.position, Instant::now())) {
                drops.leave(window, cx);
            }
        });
    // Anything pressed elsewhere only shuts the list.
    let around = open.then(|| {
        div().id("around-choices").absolute().inset_0().occlude().on_any_mouse_down(move |_, window, cx| {
            leaves.leave(window, cx);
            cx.stop_propagation();
        })
    });
    let whole = div()
        .size_full()
        .relative()
        .capture_key_down(move |event, window, cx| {
            if presses.list.read(cx).open() && presses.key(event, window, cx) {
                cx.stop_propagation();
            }
        })
        .children(around)
        .child(Ghost::new(!open, list));
    ThemeScope::new(panel_theme(theme), whole).into_any_element()
}

/// Gives the keyboard to the row that is lit.
fn focus_lit(choices: &Choices, window: &mut Window, cx: &mut App) {
    let list = choices.list.read(cx);
    if let Some(handle) = list.lit.and_then(|lit| list.rows.get(lit)).cloned() {
        window.focus(&handle, cx);
    }
}

impl RenderOnce for PopUp {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let focused = window.last_input_was_keyboard() && interaction.focus.is_focused(window);
        let chosen = self.options.iter().position(|(value, _)| *value == self.value);
        let current = chosen.map_or_else(|| self.value.clone(), |row| self.options[row].1.clone());
        let over = !self.disabled && interaction.hovered(cx);
        let plate = warmed(&self.id, Role::FillControl, Role::FillControlHover, over, &theme, window, cx);
        let list = window.use_keyed_state((self.id.clone(), "choices"), cx, |_, _| List::default());
        let (shown, open) = (list.read(cx).shown(), list.read(cx).open());
        // The list shows the words while it is out, and the mark fades with it.
        let bare = (1.0 - list.read(cx).way.value() / motion::PLATE).clamp(0.0, 1.0) as f32;
        // Inside the hairline that shows the keyboard is here.
        let frame: Rc<Cell<Frame>> = Rc::default();
        let inside = frame.clone();
        let measured = canvas(move |bounds, _, _| inside.set(Frame::of(bounds)), |_, (), _, _| {}).absolute().inset_0();
        let button = div()
            .id(self.id.clone())
            .role(AxRole::ComboBox)
            .aria_label(SharedString::from(format!("{}: {current}", self.label)))
            .aria_disabled(self.disabled)
            .aria_expanded(open)
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap_t(Space::Sm)
            .max_w_full()
            .min_h(pt(geometry::CONTROL))
            .pad_left(Space::Xs)
            .radius(Radius::Pill)
            .border(pt(geometry::HAIRLINE))
            .border_color(color(theme.colors.get(if focused && !shown { Role::FocusRing } else { Role::FillTransparent })))
            .when(self.disabled, |b| b.opacity(opacity::DISABLED))
            .when(!self.disabled, |b| b.cursor_pointer())
            .child(measured)
            .child(
                text(current, TextVariant::Body, None, &theme)
                    .font_weight(FontWeight(font::weight::MEDIUM))
                    .truncate()
                    .flex_shrink_1()
                    .when(shown, |words| words.opacity(0.0)),
            )
            .child(
                div()
                    .flex_none()
                    .size(pt(geometry::ICON_LARGE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .radius(Radius::Pill)
                    .bg(plate)
                    .when(shown, |mark| mark.opacity(bare))
                    .child(icon(
                        "chevron.up.chevron.down",
                        Role::IconPrimary,
                        IconSize::Chevron,
                        IconWeight::Semibold,
                        &theme,
                        window,
                        cx,
                    )),
            );
        let button = interaction.wire(button, !self.disabled);
        let whole = div().relative().min_w_0().max_w_full().flex().flex_col();
        let (Some(change), false) = (self.on_change, self.disabled || self.options.is_empty()) else {
            return whole.child(button);
        };
        let choices = Rc::new(Choices {
            id: self.id,
            label: self.label,
            options: self.options,
            chosen,
            list,
            button: interaction.focus.clone(),
            change,
        });
        let (pressed, clicked, keyed) = (choices.clone(), choices.clone(), choices.clone());
        let button = button
            .on_mouse_down(MouseButton::Left, move |event, window, cx| pressed.unfold(Some(event.position), window, cx))
            .on_click(move |event, window, cx| {
                // The press has opened it, before the list was there to hear
                // the button let go.
                let opened =
                    matches!(event, ClickEvent::Mouse(_)) && clicked.list.update(cx, |list, _| list.press.take().is_some());
                if !opened {
                    clicked.unfold(None, window, cx);
                }
            })
            .on_key_down(move |event, window, cx| {
                let keys = &event.keystroke;
                if !keyed.list.read(cx).shown() && matches!(keys.key.as_str(), "up" | "down") && !keys.modifiers.modified() {
                    keyed.unfold(None, window, cx);
                    cx.stop_propagation();
                }
            });
        if !shown {
            return whole.child(button);
        }
        if open {
            let leaving = choices.clone();
            let close: dismiss::OnClose = Rc::new(move |_, window, cx| leaving.leave(window, cx));
            dismiss::register((choices.id.clone(), "dismiss"), true, close, window, cx);
        }
        let list = canvas(
            move |_, window, cx| {
                let mut list = unfolded(&choices, frame.get(), &theme, window, cx);
                let view = window.viewport_size();
                list.prepaint_as_root(point(Pixels::ZERO, Pixels::ZERO), view.map(AvailableSpace::Definite), window, cx);
                list
            },
            |_, mut list, window, cx| list.paint(window, cx),
        );
        whole.child(button).child(deferred(list.absolute().size_0()).with_priority(Level::Popover.order() as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUTTON: Frame = Frame::new(600.0, 300.0, 120.0, 28.0);

    fn place(count: usize) -> Place {
        Place { button: BUTTON, words: 604.0, widest: 96.0, count, window: (1000.0, 800.0) }
    }

    fn middle(rest: Rest, row: usize) -> f32 {
        rest.pane.y + shape::CHOICES_INSET - rest.scrolled + (row as f32 + 0.5) * shape::CHOICE
    }

    fn titles(words: &[&'static str]) -> Vec<SharedString> {
        words.iter().map(|word| SharedString::from(*word)).collect()
    }

    #[test]
    fn the_chosen_row_lies_over_the_value() {
        for chosen in 0..4 {
            let rest = place(4).rest(chosen);
            assert_eq!(rest.words, 604.0);
            assert_eq!(middle(rest, chosen), 314.0);
            assert!(rest.pane.x < BUTTON.x && rest.pane.x + rest.pane.width > BUTTON.x + BUTTON.width);
        }
    }

    #[test]
    fn it_stays_inside_the_window() {
        let low = Place { button: Frame { y: 760.0, ..BUTTON }, ..place(4) };
        let rest = low.rest(0);
        assert_eq!(rest.pane.y + rest.pane.height, 800.0 - shape::CHOICES_ENDS);
        let high = Place { button: Frame { y: 20.0, ..BUTTON }, ..place(4) };
        assert_eq!(high.rest(3).pane.y, shape::CHOICES_ENDS);
        let wide = Place { widest: 500.0, ..place(4) };
        let rest = wide.rest(0);
        assert_eq!(rest.pane.x + rest.pane.width, 1000.0 - shape::CHOICES_ENDS);
        let narrow = Place { window: (200.0, 800.0), widest: 500.0, ..place(4) };
        assert_eq!(narrow.rest(0).pane.width, 200.0 - 2.0 * shape::CHOICES_ENDS);
    }

    #[test]
    fn a_long_one_is_scrolled_to_keep_the_chosen_row_still() {
        for chosen in [0, 3, 20, 57, 59] {
            let rest = place(60).rest(chosen);
            assert!(rest.pane.height > shape::CHOICES_TALL / 2.0 && rest.pane.height <= shape::CHOICES_TALL);
            assert!((middle(rest, chosen) - 314.0).abs() < 0.01, "{chosen}: {rest:?}");
            assert!(rest.pane.y >= shape::CHOICES_ENDS && rest.pane.y + rest.pane.height <= 800.0);
        }
    }

    #[test]
    fn the_first_letters_find_a_choice() {
        let (titles, now) = (titles(&["Danish", "Dutch", "English", "Estonian", "French"]), Instant::now());
        let mut typed = Typed::default();
        assert_eq!(typed.find("e", &titles, Some(0), now), Some(2));
        assert_eq!(typed.find("s", &titles, Some(2), now + Duration::from_millis(200)), Some(3));
        // A while later it is a new word.
        assert_eq!(typed.find("F", &titles, Some(3), now + Duration::from_secs(3)), Some(4));
        assert_eq!(typed.find("x", &titles, Some(4), now + Duration::from_secs(6)), None);
    }

    #[test]
    fn one_letter_again_goes_on_to_the_next() {
        let (titles, now) = (titles(&["Danish", "Dutch", "English"]), Instant::now());
        let mut typed = Typed::default();
        assert_eq!(typed.find("d", &titles, None, now), Some(0));
        assert_eq!(typed.find("d", &titles, Some(0), now), Some(1));
        assert_eq!(typed.find("d", &titles, Some(1), now), Some(0));
    }

    fn opened(chosen: usize, now: Instant) -> List {
        let mut list = List::default();
        list.unfold(chosen, Some(point(pt(650.0), pt(314.0))), now);
        list.place(place(4));
        list
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(pt(x), pt(y))
    }

    #[test]
    fn it_unfolds_and_folds_around_the_row_taken() {
        let now = Instant::now();
        let mut list = opened(1, now);
        let run = |list: &mut List, from: u64, to: u64| {
            (from / 8..to / 8).map(|step| list.step(false, now + Duration::from_millis(step * 8))).collect::<Vec<_>>()
        };
        let out = run(&mut list, 0, 1200);
        assert!(out[0].way < 0.2 && out.last().unwrap().way == 1.0 && !out.last().unwrap().moving);
        list.take(3, now + Duration::from_millis(1200));
        let back = run(&mut list, 1200, 1200 + motion::FOLDED.as_millis() as u64);
        assert_eq!(back[0].light, 0.0, "it blinks");
        assert_eq!(back[7].light, 1.0);
        assert!(back.last().unwrap().way < 0.02, "{:?}", back.last());
        assert_eq!(list.around, 3);
        run(&mut list, 1620, 2400);
        assert!(!list.shown());
    }

    #[test]
    fn a_click_leaves_it_open_and_a_drag_takes_the_row() {
        let now = Instant::now();
        let soon = now + Duration::from_millis(80);
        assert!(!opened(1, now).dragged(at(651.0, 314.0), soon));
        assert!(opened(1, now).dragged(at(651.0, 340.0), soon));
        assert!(opened(1, now).dragged(at(650.0, 314.0), now + Duration::from_millis(600)));
    }

    #[test]
    fn only_a_pointer_that_moves_lights_a_row() {
        let mut list = opened(1, Instant::now());
        assert!(!list.point(at(650.0, 314.0)), "it was there when the list opened");
        assert!(list.point(at(650.0, 340.0)));
        assert_eq!(list.lit, Some(2));
        assert!(!list.point(at(20.0, 20.0)));
        assert_eq!(list.lit, Some(2));
    }

    #[test]
    fn the_keys_bring_a_row_into_view() {
        let mut list = List::default();
        list.unfold(0, None, Instant::now());
        let place = place(60);
        list.place(place);
        for row in [59, 0, 30] {
            list.go(row);
            let rest = list.rest.unwrap().1;
            let top = rest.pane.y + shape::CHOICES_INSET - rest.scrolled + row as f32 * shape::CHOICE;
            assert!(top >= rest.pane.y && top + shape::CHOICE <= rest.pane.y + rest.pane.height, "{row}");
        }
    }

    #[test]
    fn with_less_motion_it_is_simply_there() {
        let now = Instant::now();
        let mut list = opened(0, now);
        let seen = list.step(true, now);
        assert!(seen.way == 1.0 && seen.since.is_none() && !seen.moving);
        list.take(2, now);
        let seen = list.step(true, now);
        assert_eq!(seen.way, 0.0);
        assert!(!list.shown());
    }
}

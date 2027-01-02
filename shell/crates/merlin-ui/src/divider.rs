//! The gap between two pages side by side. Pointed at, a grip grows in it;
//! dragged, both pages follow with the first one's share in a small pill,
//! and it catches at a third, half and two thirds. A page pushed near its
//! edge dims, and goes when let go.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::accesskit::Action;
use gpui::{
    AnyElement, App, Bounds, Corners, CursorStyle, DispatchPhase, ElementId, Entity, MouseButton, MouseMoveEvent, MouseUpEvent,
    Pixels, Window, canvas, div, prelude::*,
};
use merlin_state::split_motion::Inset;
use merlin_theme::chrome::{GlassRole, panel_theme};
use merlin_theme::motion::{controls::divider as motion, spring};
use merlin_theme::tokens::controls as shape;
use merlin_theme::{Rgba, Role};

use crate::feel::tick_trackpad;
use crate::motion::{SpringValue, use_spring, use_wake};
use crate::press::Interaction;
use crate::roll::{Face, rolling};
use crate::style::{Radius, TextVariant, ThemeScope, Tokens, Weight, color, pt, theme};
use crate::surface::{Elevation, Panel};

type OnMoved = Rc<dyn Fn(Moved, &mut Window, &mut App)>;

/// The share rests once it is this close, and this slow: a third of a point
/// in a large window.
const STILL: (f64, f64) = (0.000_2, 0.004);

/// What became of a divider that was moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Moved {
    /// The first page has this share now.
    Shares(f64),
    /// This page was pushed away: the other has all the room.
    Away(usize),
}

/// A hand on it: where it took hold, and the share then.
#[derive(Clone, Copy, Debug)]
struct Hold {
    at: f32,
    from: f64,
    moved: bool,
}

/// Where the divider is between two pages.
#[derive(Debug)]
pub struct Divider {
    /// The pages it is between, and the share they were last said to have.
    of: String,
    told: f64,
    share: SpringValue,
    hold: Option<Hold>,
    caught: Option<usize>,
    /// The pill shows until then.
    says: Option<Instant>,
    /// A page was pushed away.
    pushed: bool,
    /// How much a page near its end says that it may go, 0 to 1: only under a
    /// hand, and on its way out. Left there, it is a page like any other.
    warns: SpringValue,
}

impl Default for Divider {
    fn default() -> Self {
        let warns = SpringValue::at(motion::pill(), 0.0);
        Self { of: String::new(), told: 0.5, share: at_rest(0.5), hold: None, caught: None, says: None, pushed: false, warns }
    }
}

fn at_rest(share: f64) -> SpringValue {
    SpringValue::at(spring::slide(), share).resting_within(STILL.0, STILL.1)
}

/// How near each page is to going, 0 to 1, as the first has `share`.
fn nearness(share: f64) -> [f32; 2] {
    let (from, to) = motion::DIMS;
    [share, 1.0 - share].map(|left| ((from - left) / (from - to)).clamp(0.0, 1.0) as f32)
}

impl Divider {
    /// It is between the pages `of`, the first of which has the share `told`.
    /// Other pages simply have theirs; the same ones glide there.
    pub fn follow(&mut self, of: &str, told: f64, reduce: bool) {
        if self.of != of {
            *self = Self { of: of.to_owned(), told, share: at_rest(told), ..Self::default() };
        } else if self.told != told {
            self.told = told;
            if self.hold.is_none() {
                self.go(spring::slide(), told, reduce);
            }
        }
    }

    /// The pages are no longer side by side; true when one was pushed away.
    pub fn closes(&mut self, now: Instant) -> bool {
        (self.hold, self.says) = (None, None);
        self.warns.tick(now);
        self.pushed
    }

    /// Back to the share it was last said to have: the page didn't go.
    pub fn stays(&mut self, reduce: bool) {
        self.pushed = false;
        self.warn(false, reduce);
        self.go(spring::slide(), self.told, reduce);
    }

    /// The first page's share at `now`.
    pub fn share(&mut self, now: Instant) -> f64 {
        self.warns.tick(now);
        self.share.tick(now)
    }

    /// It is on its way somewhere.
    pub fn moving(&self) -> bool {
        self.share.moving() || self.warns.moving()
    }

    /// How much each page is dimmed for being about to go, 0 to 1, as the
    /// first has `share`.
    pub fn dims(&self, share: f64) -> [f32; 2] {
        nearness(share).map(|near| near * self.warns.value().clamp(0.0, 1.0) as f32)
    }

    fn warn(&mut self, on: bool, reduce: bool) {
        let to = f64::from(u8::from(on));
        if reduce { self.warns.jump(to) } else { self.warns.aim(to) }
    }

    fn go(&mut self, spring: merlin_theme::motion::Spring, share: f64, reduce: bool) {
        if reduce {
            self.share = at_rest(share);
        } else {
            self.share.aim_on(spring, share);
        }
    }

    fn grab(&mut self, at: f32) {
        self.hold = Some(Hold { at, from: self.share.target(), moved: false });
    }

    /// The hand is at `at`, and the pages have `room` points between them.
    /// True when it has just caught.
    fn drag(&mut self, at: f32, room: f32, reduce: bool) -> bool {
        let Some(hold) = &mut self.hold else { return false };
        hold.moved |= at != hold.at;
        if !hold.moved {
            return false;
        }
        let room = f64::from(room.max(1.0));
        let wanted = (hold.from + f64::from(at - hold.at) / room).clamp(motion::LEAST, 1.0 - motion::LEAST);
        self.warn(true, reduce);
        let near = |place: &f64| (place - wanted).abs() * room < f64::from(motion::CATCHES);
        let caught = motion::PLACES.iter().position(near);
        let ticks = caught.is_some() && caught != self.caught;
        self.caught = caught;
        self.go(motion::held(), caught.map_or(wanted, |place| motion::PLACES[place]), reduce);
        ticks
    }

    fn let_go(&mut self, now: Instant, reduce: bool) -> Option<Moved> {
        let hold = self.hold.take()?;
        self.caught = None;
        if !hold.moved {
            return None;
        }
        let share = self.share.target();
        let away = [share, 1.0 - share].iter().position(|left| *left < motion::GOES);
        self.pushed = away.is_some();
        if away.is_none() {
            self.warn(false, reduce);
            self.says = Some(now + motion::SAYS);
        }
        Some(away.map_or(Moved::Shares(share), Moved::Away))
    }

    /// Springs to half and half.
    fn half(&mut self, reduce: bool, now: Instant) -> Moved {
        self.hold = None;
        self.go(motion::half(), 0.5, reduce);
        self.says = Some(now + motion::SAYS_STEPPED);
        Moved::Shares(0.5)
    }

    /// One step of the keyboard's.
    fn step(&mut self, on: bool, reduce: bool, now: Instant) -> Moved {
        let by = if on { motion::STEP } else { -motion::STEP };
        let share = (self.share.target() + by).clamp(motion::LEAST_STEPPED, 1.0 - motion::LEAST_STEPPED);
        self.go(motion::step(), share, reduce);
        self.says = Some(now + motion::SAYS_STEPPED);
        Moved::Shares(share)
    }
}

/// How a divider lies over the area the two pages fill.
#[derive(Clone, Copy, Debug)]
pub struct Lies {
    /// The middle of the gap, and how wide it is.
    pub middle: Inset,
    pub gap: f32,
    /// One page above the other.
    pub stacked: bool,
    /// It can be moved: both pages are in place.
    pub live: bool,
}

/// The divider `id` of two pages. `on_moved` hears where it was left.
pub fn divider(
    id: impl Into<ElementId>,
    state: &Entity<Divider>,
    lies: Lies,
    on_moved: impl Fn(Moved, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Lies { middle, gap, stacked, live } = lies;
    let (id, theme) = (id.into(), panel_theme(&theme(cx)));
    let reduce = theme.reduce_motion;
    let interaction = Interaction::of(&id, window, cx);
    let on_moved: OnMoved = Rc::new(on_moved);
    let (target, held, says) = {
        let it = state.read(cx);
        (it.share.target(), it.hold.is_some(), it.says)
    };
    let says = says.filter(|until| live && *until > Instant::now());
    use_wake((id.clone(), "says"), says, window, cx);
    let focused = window.last_input_was_keyboard() && interaction.focus.is_focused(window);
    let hot = live && (held || focused || interaction.hovered(cx));
    let grip = use_spring((id.clone(), "grip"), spring::hint(), f64::from(u8::from(hot)), reduce, window, cx) as f32;
    let pill_shows = live && held || says.is_some();
    let seen = use_spring((id.clone(), "pill"), motion::pill(), f64::from(u8::from(pill_shows)), reduce, window, cx) as f32;

    let length = Rc::new(Cell::new(0.0_f32));
    let along = move |at: gpui::Point<Pixels>| f32::from(if stacked { at.y } else { at.x });
    let cursor = if stacked { CursorStyle::ResizeUpDown } else { CursorStyle::ResizeLeftRight };
    let follow = {
        let (state, length, on_moved) = (state.clone(), length.clone(), on_moved.clone());
        let measured = length.clone();
        canvas(
            move |bounds: Bounds<Pixels>, _, _| {
                measured.set(f32::from(if stacked { bounds.size.height } else { bounds.size.width }));
            },
            move |_, _, window, cx| {
                if state.read(cx).hold.is_some() {
                    window.set_window_cursor_style(cursor);
                }
                let moving = state.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || !event.dragging() || moving.read(cx).hold.is_none() {
                        return;
                    }
                    let room = length.get() - gap;
                    if moving.update(cx, |it, _| it.drag(along(event.position), room, reduce)) {
                        tick_trackpad(cx);
                    }
                    window.refresh();
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || event.button != MouseButton::Left || state.read(cx).hold.is_none() {
                        return;
                    }
                    if let Some(moved) = state.update(cx, |it, _| it.let_go(Instant::now(), reduce)) {
                        on_moved(moved, window, cx);
                    }
                    window.refresh();
                });
            },
        )
        .absolute()
        .inset_0()
    };

    let share = gpui::relative(middle.share as f32);
    let middle = |off: f32| pt(middle.points as f32 + off);
    let (wide, long) = (shape::GRIP, shape::GRIP_FROM + (shape::GRIP_LONG - shape::GRIP_FROM) * grip);
    let handle = div()
        .flex_none()
        .rounded(pt(wide / 2.0))
        .fill(Role::TextPrimary, &theme)
        .opacity(grip.clamp(0.0, 1.0))
        .map(|handle| if stacked { handle.w(pt(long)).h(pt(wide)) } else { handle.w(pt(wide)).h(pt(long)) });
    let pill = (seen > 0.0).then(|| {
        let words = format!("{}%", (target * 100.0).round());
        let face = Face { variant: TextVariant::Label, tone: Role::TextPrimary, weight: Weight::Semibold, size: None };
        let words = rolling((id.clone(), "share"), words, face, &theme, window, cx);
        let (own_wide, own_high) = shape::SHARE;
        let pill =
            Panel::new().glass(GlassRole::Command).radius(Radius::Pill).elevation(Elevation::Popover).child(ThemeScope::new(
                theme.clone(),
                div().w(pt(own_wide)).h(pt(own_high)).flex().items_center().justify_center().child(words),
            ));
        // Above the hand's usual place, and never past the pages' edges.
        let rise = own_high + shape::SHARE_ABOVE;
        div()
            .absolute()
            .map(|at| {
                if stacked {
                    at.left(gpui::relative(0.5)).ml(pt(-own_wide / 2.0)).top(share).mt(middle(-rise))
                } else {
                    at.top(gpui::relative(0.5)).mt(pt(-rise)).left(share).ml(middle(-own_wide / 2.0))
                }
            })
            .opacity(seen.clamp(0.0, 1.0))
            .scale(shape::SHARE_FROM + (1.0 - shape::SHARE_FROM) * seen)
            .child(pill)
    });
    let reach = gap + shape::GRIP_REACH * 2.0;
    let (pressed, turned) = (state.clone(), state.clone());
    let (on_half, on_key) = (on_moved.clone(), on_moved.clone());
    let step = {
        let state = state.clone();
        move |on: bool, window: &mut Window, cx: &mut App| {
            let moved = state.update(cx, |it, _| it.step(on, reduce, Instant::now()));
            on_key(moved, window, cx);
            window.refresh();
        }
    };
    let (on_more, on_less) = (step.clone(), step.clone());
    let strip = div()
        .id(id.clone())
        .role(gpui::Role::Splitter)
        .aria_label("Divider")
        .aria_value(format!("{}%", (target * 100.0).round()))
        .aria_numeric_value(target)
        .aria_numeric_value_step(motion::STEP)
        .aria_min_numeric_value(motion::LEAST_STEPPED)
        .aria_max_numeric_value(1.0 - motion::LEAST_STEPPED)
        .on_a11y_action(Action::Increment, move |_, window, cx| on_more(true, window, cx))
        .on_a11y_action(Action::Decrement, move |_, window, cx| on_less(false, window, cx))
        .absolute()
        .flex()
        .items_center()
        .justify_center()
        .map(|strip| {
            if stacked {
                strip.left_0().right_0().h(pt(reach)).top(share).mt(middle(-reach / 2.0))
            } else {
                strip.top_0().bottom_0().w(pt(reach)).left(share).ml(middle(-reach / 2.0))
            }
        })
        .child(handle);
    // Closing, there is nothing to take hold of any more.
    if !live {
        return div().absolute().inset_0().child(strip).children(pill).into_any_element();
    }
    let strip = strip
        .occlude()
        .cursor(cursor)
        // The page keeps the keyboard, and the window stays where it is.
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            cx.stop_propagation();
            window.prevent_default();
            pressed.update(cx, |it, _| it.grab(along(event.position)));
            window.refresh();
        })
        .on_click(move |event, window, cx| {
            if event.click_count() == 2 {
                let moved = turned.update(cx, |it, _| it.half(reduce, Instant::now()));
                on_half(moved, window, cx);
                window.refresh();
            }
        })
        .on_key_down(move |event, window, cx| {
            let on = match event.keystroke.key.as_str() {
                "right" if !stacked => true,
                "left" if !stacked => false,
                "down" if stacked => true,
                "up" if stacked => false,
                _ => return,
            };
            cx.stop_propagation();
            step(on, window, cx);
        });
    let strip = interaction.watch_hover(strip.track_focus(&interaction.focus));

    div().absolute().inset_0().child(follow).child(strip).children(pill).into_any_element()
}

/// How far from its middle the middle of what still shows of a page is, with
/// the page `side` of two and the first having `share`: part of its own
/// length, as it goes over its edge (`split_motion::divided`).
pub fn middle_shown(share: f64, side: usize) -> f32 {
    let left = if side == 0 { share } else { 1.0 - share };
    let hidden = (1.0 - left.max(0.0) / motion::GOES).max(0.0) as f32;
    if side == 0 { hidden / 2.0 } else { -hidden / 2.0 }
}

/// What covers a page about to go, `dim` of the way: its own colour, and
/// its icon, drawn `size` large and `off` so much of the page from its
/// middle, which is `stacked` down it.
pub fn leaving_page(
    dim: f32,
    colour: Rgba,
    corners: Corners<Pixels>,
    (off, stacked): (f32, bool),
    icon: impl IntoElement,
    size: f32,
) -> AnyElement {
    let scale = shape::LEAVES_ICON / size * (shape::LEAVES_FROM + shape::LEAVES_GROWS * dim);
    let mut sheet = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(color(colour.with_alpha(shape::LEAVES_DIM * dim)))
        .child(
            div()
                .relative()
                .map(|at| if stacked { at.top(gpui::relative(off)) } else { at.left(gpui::relative(off)) })
                .opacity(dim)
                .scale(scale)
                .child(icon),
        );
    sheet.style().corner_radii = gpui::CornersRefinement {
        top_left: Some(corners.top_left.into()),
        top_right: Some(corners.top_right.into()),
        bottom_right: Some(corners.bottom_right.into()),
        bottom_left: Some(corners.bottom_left.into()),
    };
    sheet.into_any_element()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const FRAME: Duration = Duration::from_micros(16_667);

    fn at(share: f64) -> Divider {
        let mut divider = Divider::default();
        divider.follow("a b", share, false);
        divider
    }

    fn rest(divider: &mut Divider, from: Instant) -> f64 {
        (0..240).map(|frame| divider.share(from + FRAME * frame)).last().unwrap()
    }

    #[test]
    fn it_follows_the_hand_and_catches_with_one_tick() {
        let (mut divider, start) = (at(0.5), Instant::now());
        divider.grab(500.0);
        assert!(!divider.drag(500.0, 1000.0, false), "nothing has moved");
        assert!(!divider.drag(560.0, 1000.0, false));
        assert!((rest(&mut divider, start) - 0.56).abs() < 1e-6);
        assert!(divider.drag(658.0, 1000.0, false), "it catches at two thirds");
        assert!(!divider.drag(661.0, 1000.0, false), "and ticks once");
        assert!((rest(&mut divider, start + FRAME * 240) - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!(divider.let_go(start, false), Some(Moved::Shares(2.0 / 3.0)));
        assert_eq!(divider.let_go(start, false), None, "it was let go already");
    }

    #[test]
    fn a_click_moves_nothing_and_a_page_pushed_to_its_edge_goes() {
        let (mut divider, now) = (at(0.5), Instant::now());
        divider.grab(500.0);
        assert_eq!(divider.let_go(now, true), None);
        for (to, side) in [(180.0, 0), (830.0, 1)] {
            divider.grab(500.0);
            divider.drag(to, 1000.0, true);
            assert_eq!(divider.let_go(now, true), Some(Moved::Away(side)));
            divider = at(0.5);
        }
        divider.grab(500.0);
        divider.drag(-4000.0, 1000.0, true);
        assert_eq!(divider.share(now), motion::LEAST, "a strip of it stays");
    }

    #[test]
    fn keys_step_it_within_a_quarter_and_a_double_click_springs_to_half() {
        let (mut divider, now) = (at(0.5), Instant::now());
        for _ in 0..8 {
            divider.step(true, true, now);
        }
        assert_eq!(divider.share(now), 0.75);
        assert_eq!(divider.half(false, now), Moved::Shares(0.5));
        let shares: Vec<f64> = (0..120).map(|frame| divider.share(now + FRAME * frame)).collect();
        assert!(shares.iter().any(|share| *share < 0.498), "a little past it");
        assert!((shares[119] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn other_pages_have_their_own_share_and_the_same_ones_glide() {
        let (mut divider, now) = (at(0.3), Instant::now());
        divider.follow("a b", 0.6, false);
        assert!(divider.share(now) < 0.35 && divider.moving());
        divider.follow("a c", 0.4, false);
        assert_eq!((divider.share(now), divider.moving()), (0.4, false));
    }

    #[test]
    fn the_icon_stays_in_the_middle_of_what_shows() {
        assert_eq!([middle_shown(0.5, 0), middle_shown(0.3, 0), middle_shown(0.3, 1)], [0.0; 3]);
        // Half of it is out over its edge: the middle of the rest is a
        // quarter of it further in.
        assert!((middle_shown(0.11, 0) - 0.25).abs() < 1e-6);
        assert!((middle_shown(0.89, 1) + 0.25).abs() < 1e-6);
    }

    #[test]
    fn a_page_dims_only_near_its_end_and_under_a_hand() {
        assert_eq!(nearness(0.5), [0.0, 0.0]);
        assert_eq!(nearness(0.1), [1.0, 0.0]);
        assert!((nearness(0.75)[1] - 0.5).abs() < 1e-6);

        let (mut divider, start) = (at(0.25), Instant::now());
        let dims = |divider: &mut Divider, from: u32| {
            let share = rest(divider, start + FRAME * from);
            divider.dims(share)
        };
        assert_eq!(dims(&mut divider, 0), [0.0, 0.0], "left there, it is a page like any other");
        divider.grab(250.0);
        divider.drag(240.0, 1000.0, false);
        assert!(divider.moving() && (dims(&mut divider, 240)[0] - 0.6).abs() < 0.01);
        assert_eq!(divider.let_go(start, false), Some(Moved::Shares(0.24)));
        assert!(divider.moving(), "it clears softly");
        assert_eq!(dims(&mut divider, 480), [0.0, 0.0]);
        // One pushed away stays dimmed until it is gone, or comes back.
        divider.grab(240.0);
        divider.drag(150.0, 1000.0, true);
        assert_eq!(divider.let_go(start, true), Some(Moved::Away(0)));
        assert!(divider.closes(start) && divider.dims(0.15)[0] == 1.0);
        divider.stays(true);
        assert_eq!(divider.dims(0.25), [0.0, 0.0]);
    }
}

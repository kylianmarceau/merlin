//! Lists with some give. Past an end a list follows the fingers less and
//! less, as elsewhere on the Mac, and its rows draw apart: the further a row
//! is from that end, the further it goes. Let go, they close up again with
//! the speed they had.
//!
//! [`use_give`] hears the trackpad over what scrolls, and each row wrapped
//! in [`stretchy`] finds out where it goes as it is laid out. A wheel's
//! notches stop at the ends, and with Reduce Motion everything does.

use std::cell::Cell;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, Element, ElementId, Entity, GlobalElementId, Hitbox, HitboxBehavior,
    InspectorElementId, IntoElement, LayoutId, ListState, MouseMoveEvent, Pixels, ScrollDelta, ScrollEvent, ScrollHandle,
    ScrollPhase, Window, point,
};
use merlin_theme::motion::lists::give as motion;

use crate::feel::Pace;
use crate::motion::SpringValue;
use crate::style::{pt, theme};

thread_local! {
    /// How the list being laid out is pulled.
    static PULLED: Cell<Option<Pulled>> = const { Cell::new(None) };
}

/// A list from `top` in the window, this high, that is `by` points past an
/// end: past its top, going down, above zero.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pulled {
    top: f32,
    height: f32,
    by: f32,
}

impl Pulled {
    /// How far a row goes that rests between `top` and `bottom`.
    fn moves(self, top: f32, bottom: f32) -> f32 {
        let from_end = if self.by > 0.0 { top - self.top } else { self.top + self.height - bottom };
        let far = (from_end / self.height.max(1.0)).clamp(0.0, 1.0);
        self.by * (motion::NEAREST + (1.0 - motion::NEAREST) * far)
    }
}

/// How far a list this high goes when it is pulled `by` points past an end.
fn follows(by: f32, height: f32) -> f32 {
    if height <= 0.0 {
        return 0.0;
    }
    by.signum() * (1.0 - 1.0 / (by.abs() * motion::FOLLOWS / height + 1.0)) * height
}

/// How far a list can go before it meets an end.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Room {
    up: f32,
    down: f32,
}

impl Room {
    /// How much of a move by `dy` is past an end.
    fn past(self, dy: f32) -> f32 {
        if dy > 0.0 { (dy - self.up.max(0.0)).max(0.0) } else { (dy + self.down.max(0.0)).min(0.0) }
    }
}

/// What scrolls: an area with a handle, or a long list.
#[derive(Clone, Debug)]
pub enum Over {
    Area(ScrollHandle),
    List(ListState),
}

impl From<&ScrollHandle> for Over {
    fn from(area: &ScrollHandle) -> Self {
        Self::Area(area.clone())
    }
}

impl From<&ListState> for Over {
    fn from(list: &ListState) -> Self {
        Self::List(list.clone())
    }
}

impl Over {
    fn room(&self) -> Room {
        match self {
            Self::Area(area) => {
                // Events since the last frame may have taken it past an end,
                // which the next one puts right.
                let most = f32::from(area.max_offset().y);
                let up = (-f32::from(area.offset().y)).clamp(0.0, most.max(0.0));
                Room { up, down: most - up }
            }
            Self::List(list) => {
                let up = -f32::from(list.scroll_px_offset_for_scrollbar().y);
                // How far down it can still go isn't known until every row is
                // measured, only that it can.
                let all_seen = || match list.item_count().checked_sub(1) {
                    Some(last) => list
                        .bounds_for_item(last)
                        .is_some_and(|last| up <= 0.0 && last.bottom() <= list.viewport_bounds().bottom()),
                    None => true,
                };
                let ends = list.is_scrolled_to_end().unwrap_or_else(all_seen);
                Room { up, down: if ends { 0.0 } else { f32::INFINITY } }
            }
        }
    }

    fn height(&self) -> f32 {
        f32::from(match self {
            Self::Area(area) => area.bounds().size.height,
            Self::List(list) => list.viewport_bounds().size.height,
        })
    }

    /// Whether there is more than can be seen at once.
    fn scrolls(&self) -> bool {
        let room = self.room();
        room.up > 0.0 || room.down > 0.0
    }

    /// Moves what it holds down by `dy`.
    fn scroll(&self, dy: f32) {
        match self {
            Self::Area(area) => {
                let at = area.offset();
                area.set_offset(point(at.x, at.y + pt(dy)));
            }
            Self::List(list) => list.scroll_by(pt(-dy)),
        }
    }
}

/// What is left of a scroll event for the list itself.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Left {
    /// All of it, as far as the list goes.
    All,
    /// This much. The pull had the rest.
    Only(f32),
}

/// What the fingers on the trackpad are doing to a list.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Gesture {
    /// Nothing, or it is another's.
    #[default]
    None,
    /// They have come down on it.
    Fresh,
    Along,
    /// They go sideways, which is no pull.
    Across,
    /// They have let go, and it runs on.
    Thrown,
    /// It has met an end, so the rest of the throw goes nowhere.
    Spent,
}

/// One event from a trackpad.
#[derive(Clone, Copy, Debug)]
struct Heard {
    dx: f32,
    dy: f32,
    gesture: ScrollPhase,
    momentum: ScrollPhase,
    now: Instant,
}

/// A list between frames.
#[derive(Debug)]
pub struct Stretch {
    /// How far the fingers have pulled it past an end, before it gives way.
    pull: SpringValue,
    gesture: Gesture,
    place: f32,
    pace: Pace,
    /// When the gesture began, by the trackpad's clock and by this one.
    began: Option<(Duration, Instant)>,
    last: Option<Instant>,
}

impl Default for Stretch {
    fn default() -> Self {
        Self {
            pull: SpringValue::at(motion::closes(), 0.0),
            gesture: Gesture::None,
            place: 0.0,
            pace: Pace::default(),
            began: None,
            last: None,
        }
    }
}

impl Stretch {
    /// When `event` happened: they can arrive in bursts.
    fn time(&mut self, event: &ScrollEvent) -> Instant {
        let arrived = Instant::now();
        let Some(at) = event.timestamp else { return arrived };
        let (then, here) = match self.began {
            Some(began) if event.gesture_phase != ScrollPhase::Began => began,
            _ => *self.began.insert((at, arrived)),
        };
        here + at.saturating_sub(then)
    }

    /// Closes up, going on at `speed` points a second first.
    fn closes(&mut self, speed: f32) {
        let mut pull = SpringValue::at(motion::closes(), self.pull.value()).resting_within(motion::CLOSED, motion::STILL);
        pull.aim(0.0);
        pull.push(f64::from(speed));
        self.pull = pull;
    }

    fn pulled(&self) -> bool {
        self.pull.value() != 0.0
    }

    fn feed(&mut self, dy: f32, now: Instant) {
        self.place += dy;
        self.pace.feed(self.place, now);
    }

    fn hear(&mut self, heard: Heard, room: Room) -> Left {
        let Heard { dx, dy, gesture, momentum, now } = heard;
        self.last = Some(now);
        match gesture {
            ScrollPhase::Began => {
                self.gesture = Gesture::Fresh;
                (self.place, self.pace) = (0.0, Pace::start(0.0, now));
            }
            ScrollPhase::Ended | ScrollPhase::Cancelled => return self.let_go(now),
            ScrollPhase::MayBegin => return Left::All,
            _ => {}
        }
        if momentum != ScrollPhase::None {
            return self.runs_on(dy, momentum, room, now);
        }
        if gesture == ScrollPhase::None {
            return Left::All;
        }
        if !matches!(self.gesture, Gesture::Along | Gesture::Across) {
            if dx == 0.0 && dy == 0.0 {
                return Left::All;
            }
            self.gesture = if dx.abs() > dy.abs() { Gesture::Across } else { Gesture::Along };
        }
        if self.gesture == Gesture::Across {
            return Left::All;
        }
        self.feed(dy, now);
        // Caught on its way back, it goes on from there.
        let pulled = self.pull.value() as f32;
        if pulled == 0.0 {
            let past = room.past(dy);
            if past != 0.0 {
                self.pull.jump(f64::from(past));
            }
            return Left::All;
        }
        let to = pulled + dy;
        // Back where it came from, the list takes over again.
        let over = to * pulled <= 0.0;
        self.pull.jump(if over { 0.0 } else { f64::from(to) });
        Left::Only(if over { to } else { 0.0 })
    }

    /// The fingers have left the trackpad.
    fn let_go(&mut self, now: Instant) -> Left {
        let along = matches!(self.gesture, Gesture::Fresh | Gesture::Along);
        if along && self.pulled() {
            self.gesture = Gesture::Spent;
            self.closes(self.pace.speed(now));
            return Left::Only(0.0);
        }
        self.gesture = if along { Gesture::Thrown } else { Gesture::None };
        Left::All
    }

    fn runs_on(&mut self, dy: f32, momentum: ScrollPhase, room: Room, now: Instant) -> Left {
        let left = if self.gesture == Gesture::Spent { Left::Only(0.0) } else { Left::All };
        if self.gesture == Gesture::Thrown {
            self.feed(dy, now);
            if room.past(dy) != 0.0 {
                self.gesture = Gesture::Spent;
                self.closes((self.pace.speed(now) * motion::THROWN).clamp(-motion::FASTEST, motion::FASTEST));
            }
        }
        if matches!(momentum, ScrollPhase::Ended | ScrollPhase::Cancelled) {
            self.gesture = Gesture::None;
        }
        left
    }

    /// Another gesture has begun somewhere else, or this one's end was never
    /// heard.
    fn lost(&mut self) {
        self.gesture = Gesture::None;
        if self.pulled() && !self.pull.moving() {
            self.closes(0.0);
        }
    }
}

/// What a list needs to give at its ends. See [`use_give`].
#[derive(Clone, Debug)]
pub struct Give {
    stretch: Option<Entity<Stretch>>,
    over: Over,
    height: Option<f32>,
    pull: f32,
}

/// Lets what scrolls in `over` be pulled past its ends. Wrap it with
/// [`Give::around`], and its rows with [`stretchy`].
pub fn use_give(id: impl Into<ElementId>, over: impl Into<Over>, window: &mut Window, cx: &mut App) -> Give {
    let over = over.into();
    if theme(cx).reduce_motion {
        return Give { stretch: None, over, height: None, pull: 0.0 };
    }
    let stretch = window.use_keyed_state(id, cx, |_, _| Stretch::default());
    let (pull, moving) = stretch.update(cx, |stretch, _| (stretch.pull.tick(Instant::now()) as f32, stretch.pull.moving()));
    if moving {
        window.request_animation_frame();
    }
    Give { stretch: Some(stretch), over, height: None, pull }
}

impl Give {
    /// How high the list is at rest, when it grows as it is pulled.
    #[must_use]
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Only with more in it than can be seen at once: what always fits its
    /// place stands still.
    #[must_use]
    pub fn when_it_scrolls(mut self) -> Self {
        if !self.over.scrolls() {
            self.stretch = None;
        }
        self
    }

    /// How far its furthest row has gone, down above zero.
    pub fn by(&self) -> f32 {
        if self.stretch.is_none() {
            return 0.0;
        }
        follows(self.pull, self.height.unwrap_or_else(|| self.over.height()))
    }

    /// `child` is the area that scrolls.
    pub fn around(self, child: impl IntoElement) -> Giving {
        Giving { by: self.by(), give: self, child: child.into_any_element() }
    }
}

/// An area that scrolls and can be pulled past its ends.
pub struct Giving {
    give: Give,
    by: f32,
    child: AnyElement,
}

impl std::fmt::Debug for Giving {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Giving").field("give", &self.give).field("by", &self.by).finish_non_exhaustive()
    }
}

impl Element for Giving {
    type RequestLayoutState = ();
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Hitbox> {
        // Under what it holds, so that what lies over the list keeps its own.
        let hitbox = self.give.stretch.is_some().then(|| window.insert_hitbox(bounds, HitboxBehavior::Normal));
        let height = self.give.height.unwrap_or(f32::from(bounds.size.height));
        let pulled = (self.by != 0.0).then_some(Pulled { top: f32::from(bounds.top()), height, by: self.by });
        let outer = PULLED.replace(pulled);
        self.child.prepaint(window, cx);
        PULLED.set(outer);
        hitbox
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut Option<Hitbox>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let (Some(stretch), Some(hitbox)) = (self.give.stretch.clone(), hitbox.take()) {
            listen(stretch, self.give.over.clone(), hitbox, window);
        }
        self.child.paint(window, cx);
    }
}

/// Hears the trackpad before the list does, and takes what pulls it.
fn listen(stretch: Entity<Stretch>, over: Over, hitbox: Hitbox, window: &mut Window) {
    let view = window.current_view();
    let moves = stretch.clone();
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        let ScrollDelta::Pixels(delta) = event.delta else { return };
        if phase != DispatchPhase::Capture {
            return;
        }
        let inside = hitbox.should_handle_scroll(window);
        let left = stretch.update(cx, |stretch, cx| {
            let was = stretch.pull.clone();
            let begins = matches!(event.gesture_phase, ScrollPhase::Began | ScrollPhase::MayBegin);
            let left = if inside || (stretch.gesture != Gesture::None && !begins) {
                let now = stretch.time(event);
                let heard = Heard {
                    dx: f32::from(delta.x),
                    dy: f32::from(delta.y),
                    gesture: event.gesture_phase,
                    momentum: event.momentum_phase,
                    now,
                };
                stretch.hear(heard, over.room())
            } else {
                stretch.lost();
                Left::All
            };
            if stretch.pull != was {
                cx.notify();
            }
            left
        });
        if let Left::Only(rest) = left {
            if rest != 0.0 {
                over.scroll(rest);
                cx.notify(view);
            }
            cx.stop_propagation();
        }
    });
    // With two fingers down the pointer stands still: if it moves and
    // nothing has been heard for a while, they were lifted unheard.
    window.on_mouse_event(move |_: &MouseMoveEvent, phase, _, cx| {
        if phase != DispatchPhase::Capture || !moves.read(cx).pulled() {
            return;
        }
        moves.update(cx, |stretch, cx| {
            let quiet = stretch.last.is_none_or(|last| last.elapsed() > motion::UNHEARD);
            if quiet && !stretch.pull.moving() {
                stretch.lost();
                cx.notify();
            }
        });
    });
}

/// A row of a list that gives. See [`use_give`].
pub fn stretchy(row: impl IntoElement) -> Stretchy {
    Stretchy(row.into_any_element())
}

/// What draws the rows of a long list that gives.
pub fn stretchy_rows(
    mut row: impl FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static,
) -> impl FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static {
    move |index, window, cx| stretchy(row(index, window, cx)).into_any_element()
}

pub struct Stretchy(AnyElement);

impl std::fmt::Debug for Stretchy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stretchy").finish_non_exhaustive()
    }
}

impl Element for Stretchy {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.0.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let by = PULLED.get().map_or(0.0, |pulled| pulled.moves(f32::from(bounds.top()), f32::from(bounds.bottom())));
        window.with_element_offset(point(pt(0.0), pt(by)), |window| self.0.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT_TOP: Room = Room { up: 0.0, down: 400.0 };
    const AT_FOOT: Room = Room { up: 400.0, down: 0.0 };

    struct Hand {
        stretch: Stretch,
        now: Instant,
    }

    impl Hand {
        fn new() -> Self {
            Self { stretch: Stretch::default(), now: Instant::now() }
        }

        fn event(&mut self, dx: f32, dy: f32, gesture: ScrollPhase, momentum: ScrollPhase, room: Room) -> Left {
            self.now += Duration::from_millis(16);
            self.stretch.hear(Heard { dx, dy, gesture, momentum, now: self.now }, room)
        }

        fn drag(&mut self, dy: f32, room: Room) -> Left {
            self.event(0.0, dy, ScrollPhase::Changed, ScrollPhase::None, room)
        }

        fn lift(&mut self, room: Room) -> Left {
            self.event(0.0, 0.0, ScrollPhase::Ended, ScrollPhase::None, room)
        }

        fn run(&mut self, dy: f32, room: Room) -> Left {
            self.event(0.0, dy, ScrollPhase::None, ScrollPhase::Changed, room)
        }

        /// Lets it swing for a while, and says how far it went each way.
        fn swing(&mut self) -> (f64, f64) {
            let (mut least, mut most) = (self.stretch.pull.value(), self.stretch.pull.value());
            for _ in 0..240 {
                self.now += Duration::from_millis(8);
                let at = self.stretch.pull.tick(self.now);
                (least, most) = (least.min(at), most.max(at));
            }
            assert!(!self.stretch.pull.moving(), "it comes to rest");
            assert_eq!(self.stretch.pull.value(), 0.0, "where it was");
            (least, most)
        }
    }

    #[test]
    fn the_further_it_is_pulled_the_less_it_follows() {
        let at = |by| follows(by, 600.0);
        assert!((at(1.0) - motion::FOLLOWS).abs() < 0.01, "a little more than half at first");
        assert!(at(200.0) < 2.0 * at(100.0) && at(200.0) > at(100.0));
        assert!(at(100_000.0) < 600.0, "never past its own height");
        assert_eq!(at(-80.0), -at(80.0));
        assert_eq!(follows(50.0, 0.0), 0.0, "not laid out yet");
    }

    #[test]
    fn rows_further_from_the_end_go_further() {
        let down = Pulled { top: 100.0, height: 400.0, by: 60.0 };
        let rows = [100.0, 130.0, 300.0, 470.0].map(|top| down.moves(top, top + 30.0));
        assert!(rows.windows(2).all(|pair| pair[1] > pair[0]), "{rows:?}");
        assert!((rows[0] - 60.0 * motion::NEAREST).abs() < 0.001);
        let up = Pulled { by: -60.0, ..down };
        let rows = [100.0, 130.0, 300.0, 470.0].map(|top| up.moves(top, top + 30.0));
        assert!(rows.windows(2).all(|pair| pair[1] > pair[0]), "{rows:?}");
        assert!((rows[3] + 60.0 * motion::NEAREST).abs() < 0.001, "the last one is at the end");
    }

    #[test]
    fn a_list_scrolls_as_ever_until_it_meets_an_end() {
        let mut hand = Hand::new();
        hand.event(0.0, 0.0, ScrollPhase::Began, ScrollPhase::None, AT_TOP);
        assert_eq!(hand.drag(-20.0, AT_TOP), Left::All);
        assert!(!hand.stretch.pulled());
        // 20 down with 15 to go: 5 of it is past the end.
        assert_eq!(hand.drag(20.0, Room { up: 15.0, down: 385.0 }), Left::All);
        assert_eq!(hand.stretch.pull.value(), 5.0);
    }

    #[test]
    fn what_was_pulled_comes_back_before_the_list_scrolls() {
        let mut hand = Hand::new();
        hand.drag(30.0, AT_TOP);
        assert_eq!(hand.drag(10.0, AT_TOP), Left::Only(0.0));
        assert_eq!(hand.stretch.pull.value(), 40.0);
        assert_eq!(hand.drag(-25.0, AT_TOP), Left::Only(0.0));
        assert_eq!(hand.drag(-25.0, AT_TOP), Left::Only(-10.0), "the list has the rest");
        assert!(!hand.stretch.pulled());
    }

    #[test]
    fn let_go_it_closes_up_with_the_speed_it_had() {
        let mut still = Hand::new();
        still.drag(-60.0, AT_FOOT);
        still.now += Duration::from_millis(400);
        assert_eq!(still.lift(AT_FOOT), Left::Only(0.0));
        assert_eq!(still.swing().0, -60.0, "held still, it comes straight back");

        let mut fast = Hand::new();
        for _ in 0..5 {
            fast.drag(-12.0, AT_FOOT);
        }
        fast.lift(AT_FOOT);
        assert!(fast.swing().0 < -61.0, "it goes on a little first");
        // What the trackpad sends after that is the throw's, which has been had.
        assert_eq!(fast.run(-40.0, AT_FOOT), Left::Only(0.0));
        assert!(!fast.stretch.pulled());
    }

    #[test]
    fn a_throw_that_meets_an_end_knocks_it_once() {
        let mut hand = Hand::new();
        hand.drag(-30.0, AT_TOP);
        assert_eq!(hand.lift(AT_TOP), Left::All);
        for _ in 0..4 {
            assert_eq!(hand.run(-30.0, Room { up: 100.0, down: 300.0 }), Left::All);
        }
        assert_eq!(hand.run(-30.0, AT_FOOT), Left::All);
        assert!(hand.stretch.pull.moving());
        assert_eq!(hand.run(-28.0, AT_FOOT), Left::Only(0.0), "the rest of it goes nowhere");
        let (least, most) = hand.swing();
        assert!(least < -10.0 && most < 4.0, "{least} {most}");
        hand.event(0.0, 0.0, ScrollPhase::None, ScrollPhase::Ended, AT_FOOT);
        assert_eq!(hand.stretch.gesture, Gesture::None);
    }

    #[test]
    fn a_wheel_and_a_sideways_swipe_stop_at_the_end() {
        let mut hand = Hand::new();
        assert_eq!(hand.event(0.0, 40.0, ScrollPhase::None, ScrollPhase::None, AT_TOP), Left::All);
        assert!(!hand.stretch.pulled(), "a wheel has no fingers to let go");
        hand.event(0.0, 0.0, ScrollPhase::Began, ScrollPhase::None, AT_TOP);
        hand.event(20.0, 6.0, ScrollPhase::Changed, ScrollPhase::None, AT_TOP);
        hand.drag(30.0, AT_TOP);
        assert!(!hand.stretch.pulled(), "it changes Space");
    }

    #[test]
    fn caught_on_its_way_back_it_is_pulled_from_there() {
        let mut hand = Hand::new();
        hand.drag(80.0, AT_TOP);
        hand.now += Duration::from_millis(400);
        hand.lift(AT_TOP);
        for _ in 0..8 {
            hand.now += Duration::from_millis(8);
            hand.stretch.pull.tick(hand.now);
        }
        let there = hand.stretch.pull.value();
        assert!(there > 5.0 && there < 80.0, "on its way: {there}");
        hand.event(0.0, 0.0, ScrollPhase::Began, ScrollPhase::None, AT_TOP);
        assert_eq!(hand.drag(10.0, AT_TOP), Left::Only(0.0));
        assert!((hand.stretch.pull.value() - there - 10.0).abs() < 0.001);
    }
}

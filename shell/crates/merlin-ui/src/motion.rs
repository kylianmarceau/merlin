//! Motion for GPUI elements (`motion.ts`'s hooks): springs kept in element
//! state, stepped once a frame as React Native steps its springs.

use std::time::{Duration, Instant};

use gpui::{App, ElementId, Window};
use merlin_theme::motion::{BOUNCE_TO, Curve, Presence, Spring, SpringAnimation, curve, duration, spring, timed};

/// React Native's first step after a spring starts: one 60 Hz frame.
const FIRST_FRAME: Duration = Duration::from_micros(16_667);

/// A value that springs to wherever it is sent.
#[derive(Clone, Debug, PartialEq)]
pub struct SpringValue {
    animation: SpringAnimation,
    last: Option<Instant>,
}

impl SpringValue {
    /// At rest at `value`.
    pub fn at(spring: Spring, value: f64) -> Self {
        Self { animation: SpringAnimation::new(spring, value, value, 0.0), last: None }
    }

    pub fn value(&self) -> f64 {
        self.animation.value
    }

    pub fn target(&self) -> f64 {
        self.animation.to
    }

    pub fn velocity(&self) -> f64 {
        self.animation.velocity
    }

    /// A knock: it speeds up by `velocity` a second and swings back.
    pub fn push(&mut self, velocity: f64) {
        self.animation.push(velocity);
        self.last = None;
    }

    pub fn moving(&self) -> bool {
        !self.animation.done
    }

    /// Sends it to `to` with the same spring, keeping its speed.
    pub fn aim(&mut self, to: f64) {
        if self.animation.to != to {
            self.animation.retarget(to);
            self.last = None;
        }
    }

    /// Sends it to `to` on another spring, keeping its speed.
    pub fn aim_on(&mut self, spring: Spring, to: f64) {
        if self.animation.to != to {
            self.animation.spring = spring;
            self.aim(to);
        }
    }

    /// Lets it rest once this close and this slow.
    pub fn resting_within(mut self, displacement: f64, speed: f64) -> Self {
        self.animation = self.animation.resting_within(displacement, speed);
        self
    }

    /// Puts it at rest at `to` at once (reduced motion).
    pub fn jump(&mut self, to: f64) {
        *self = Self::at(self.animation.spring, to);
    }

    /// Moves it and where it is going by `by`, keeping its speed: the place
    /// it is measured from has moved.
    pub fn carry(&mut self, by: f64) {
        self.animation.from += by;
        self.animation.to += by;
        self.animation.value += by;
    }

    /// Advances to `now` and returns the value.
    pub fn tick(&mut self, now: Instant) -> f64 {
        if !self.moving() {
            self.last = None;
            return self.value();
        }
        let delta = self.last.map_or(FIRST_FRAME, |last| now.saturating_duration_since(last));
        self.last = Some(now);
        self.animation.step(delta)
    }
}

/// A spring kept in the element state under `id`, sent towards `target`
/// and drawn this frame; another frame follows while it moves. With
/// `reduce` it jumps there.
pub fn use_spring(id: impl Into<ElementId>, spring: Spring, target: f64, reduce: bool, window: &mut Window, cx: &mut App) -> f64 {
    let state = window.use_keyed_state(id, cx, |_, _| SpringValue::at(spring, target));
    let (value, moving) = state.update(cx, |value, _| {
        if reduce {
            value.jump(target);
        } else {
            value.aim(target);
        }
        (value.tick(Instant::now()), value.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    value
}

/// How far down a pressed control is: 0 at rest, 1 all the way. It goes
/// down fast, stays a moment however short the click, and comes back a
/// little past its rest.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dip {
    held: bool,
    /// Pressed since it was last drawn. The least time down counts from the
    /// first frame that shows it, so a click that keeps the app busy still shows.
    fresh: bool,
    until: Option<Instant>,
    spring: Option<SpringValue>,
}

impl Dip {
    pub fn press(&mut self) {
        self.held = true;
        self.fresh = true;
    }

    pub fn release(&mut self) {
        self.held = false;
    }

    /// The pointer or key is still down.
    pub fn held(&self) -> bool {
        self.held
    }

    /// Nothing to draw and nothing on its way.
    pub fn resting(&self) -> bool {
        !self.held && !self.fresh && self.until.is_none() && self.spring.is_none()
    }

    /// How far down it is at `now`, and whether another frame is needed.
    pub fn tick(&mut self, now: Instant, reduce: bool) -> (f64, bool) {
        if reduce {
            *self = Self { held: self.held, ..Self::default() };
            return (0.0, false);
        }
        if std::mem::take(&mut self.fresh) {
            self.until = Some(now + duration::PRESS_HOLD);
        }
        let waiting = self.until.is_some_and(|until| now < until);
        let down = self.held || waiting;
        if !waiting {
            self.until = None;
        }
        if down && self.spring.is_none() {
            self.spring = Some(SpringValue::at(spring::press(), 0.0).resting_within(0.01, 0.05));
        }
        let Some(value) = &mut self.spring else { return (0.0, false) };
        if down {
            value.aim_on(spring::press(), 1.0);
        } else {
            value.aim_on(spring::release(), 0.0);
        }
        let dip = value.tick(now);
        let moving = value.moving();
        if !down && !moving {
            self.spring = None;
        }
        (dip, moving || waiting)
    }
}

/// A value thrown to `from` each time `count` grows, springing back to 0
/// (an arrow nudged by its click). Still with `reduce`.
pub fn use_kick(
    id: impl Into<ElementId>,
    count: u64,
    from: f64,
    spring: Spring,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> f64 {
    let state = window.use_keyed_state(id, cx, |_, _| (count, SpringValue::at(spring, 0.0)));
    let (value, moving) = state.update(cx, |(last, value), _| {
        if count > *last && !reduce {
            *value = SpringValue::at(spring, from).resting_within(from.abs() / 200.0, from.abs() / 20.0);
        }
        *last = count;
        if reduce {
            value.jump(0.0);
        } else {
            value.aim(0.0);
        }
        (value.tick(Instant::now()), value.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    value
}

/// A centred pop-up's way in and out: it springs up as it opens and drops
/// back faster as it closes, drawn until it has gone. Its progress, 0
/// hidden to 1 shown, for [`presence::POPUP`]. Unlike [`use_presence`] it
/// starts hidden, so one already open on its first frame still arrives.
///
/// [`presence::POPUP`]: merlin_theme::motion::presence::POPUP
pub fn use_popup(id: impl Into<ElementId>, open: bool, reduce: bool, window: &mut Window, cx: &mut App) -> Option<f64> {
    let state = window.use_keyed_state(id, cx, |_, _| PopupValue::default());
    if !open && !state.read(cx).mounted() {
        return None;
    }
    let (progress, moving) = state.update(cx, |popup, _| popup.tick(open, Instant::now(), reduce));
    if moving {
        window.request_animation_frame();
    }
    progress
}

/// [`use_popup`]'s state.
#[derive(Clone, Debug, PartialEq)]
pub struct PopupValue(SpringValue);

impl Default for PopupValue {
    fn default() -> Self {
        Self(SpringValue::at(spring::appear(), 0.0))
    }
}

impl PopupValue {
    /// Too faint to see: gone.
    const GONE: f64 = 0.01;

    pub fn mounted(&self) -> bool {
        self.0.value() != 0.0 || self.0.moving()
    }

    /// Its progress at `now`, or `None` once it has gone, and whether
    /// another frame is needed.
    pub fn tick(&mut self, open: bool, now: Instant, reduce: bool) -> (Option<f64>, bool) {
        if reduce {
            self.0.jump(if open { 1.0 } else { 0.0 });
        } else if open {
            self.0.aim_on(spring::appear(), 1.0);
        } else {
            self.0.aim_on(spring::leave(), 0.0);
        }
        let progress = self.0.tick(now);
        if !open && progress <= Self::GONE {
            self.0.jump(0.0);
            return (None, false);
        }
        (Some(progress), self.0.moving())
    }
}

/// The scale of something new as it first shows (`useArrival`): from a
/// little smaller up to full size on the pop spring when `fresh`, else
/// full size. Only its first frame decides; with `reduce` it is full size.
pub fn use_arrival(id: impl Into<ElementId>, fresh: bool, reduce: bool, window: &mut Window, cx: &mut App) -> f64 {
    let start = if fresh && !reduce { merlin_theme::motion::APPEAR_FROM } else { 1.0 };
    let state = window.use_keyed_state(id, cx, |_, _| SpringValue::at(spring::pop(), start));
    let (value, moving) = state.update(cx, |value, _| {
        if reduce {
            value.jump(1.0);
        } else {
            value.aim(1.0);
        }
        (value.tick(Instant::now()), value.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    value
}

/// A glyph popping as it turns on (`usePop`): it jumps to a larger size
/// and settles back on the pop spring when `on` becomes true for the same
/// `subject`; switching subject (another tab) changes nothing.
pub fn use_pop<S: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    on: bool,
    subject: S,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> f64 {
    let state = window.use_keyed_state(id, cx, |_, _| (on, subject.clone(), SpringValue::at(spring::pop(), 1.0)));
    let (value, moving) = state.update(cx, |(was_on, was_subject, value), _| {
        let turned_on = on && !*was_on && subject == *was_subject;
        *was_on = on;
        *was_subject = subject;
        if turned_on && !reduce {
            value.jump(merlin_theme::motion::POP_FROM);
        }
        if reduce {
            value.jump(1.0);
        } else {
            value.aim(1.0);
        }
        (value.tick(Instant::now()), value.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    value
}

/// The new tab page's search card as the page opens (`useSettle`): from
/// 99% on a slow, soft spring, fading in over 150 ms. Still with `reduce`.
/// Its (opacity, scale).
pub fn use_settle(id: impl Into<ElementId>, reduce: bool, window: &mut Window, cx: &mut App) -> (f64, f64) {
    let state = window.use_keyed_state(id, cx, |_, _| {
        let mut fade = Tween::at(if reduce { 1.0 } else { 0.0 });
        fade.aim(1.0, duration::BASE, curve::ENTER);
        (fade, SpringValue::at(spring::settle(), if reduce { 1.0 } else { merlin_theme::motion::SETTLE_FROM }))
    });
    let (opacity, scale, moving) = state.update(cx, |(fade, size), _| {
        size.aim(1.0);
        let now = Instant::now();
        let opacity = fade.tick(now);
        let scale = size.tick(now);
        (opacity, scale, fade.moving() || size.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    (opacity, scale)
}

/// A slow one-way drift from 0 to 1 over `length` (`useStartDrift`),
/// starting again from 0 whenever `still` changes; 0 while still.
pub fn use_drift(id: impl Into<ElementId>, still: bool, length: Duration, window: &mut Window, cx: &mut App) -> f64 {
    let state = window.use_keyed_state(id, cx, |_, _| (!still, Tween::at(0.0)));
    let (value, moving) = state.update(cx, |(was_still, tween), _| {
        if *was_still != still {
            *was_still = still;
            *tween = Tween::at(0.0);
            if !still {
                tween.aim(1.0, length, curve::SINE_IN_OUT);
            }
        }
        (tween.tick(Instant::now()), tween.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    value
}

/// The swipe arrow's (x, scale, opacity) (`useSwipeArrow`): while the
/// swipe goes it follows `progress` out to `reach`, giving less and less
/// past it as a rubber band does; let go `ready`, it pops and fades;
/// short of it, it springs back out. `swipe` is (progress, ready, ended).
pub fn use_swipe_arrow(
    id: impl Into<ElementId>,
    swipe: Option<(f64, bool, bool)>,
    reach: f64,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> (f64, f64, f64) {
    let state = window.use_keyed_state(id, cx, |_, _| {
        (None::<(f64, bool, bool)>, SpringValue::at(spring::SNAPPY, 0.0), Tween::at(1.0), Tween::at(0.0))
    });
    let (values, moving) = state.update(cx, |(seen, x, scale, shown), _| {
        if let Some((progress, ready, ended)) = swipe
            && *seen != swipe
        {
            *seen = swipe;
            if !ended {
                x.jump(merlin_theme::motion::rubber_band(progress.max(0.0) * reach, 0.0, reach, reach / 2.0));
                *scale = Tween::at(1.0);
                *shown = Tween::at(1.0);
            } else {
                shown.aim(0.0, timed(if ready { duration::BASE } else { duration::FAST }, reduce), curve::EXIT);
                if ready {
                    scale.aim(merlin_theme::motion::POP_FROM, timed(duration::BASE, reduce), curve::EXIT);
                } else if reduce {
                    x.jump(0.0);
                } else {
                    x.aim(0.0);
                }
            }
        }
        let now = Instant::now();
        let values = (x.tick(now), scale.tick(now), shown.tick(now));
        (values, x.moving() || scale.moving() || shown.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    values
}

/// A value eased along a curve over a set time (`Animated.timing`).
#[derive(Clone, Debug, PartialEq)]
pub struct Tween {
    from: f64,
    to: f64,
    length: Duration,
    curve: Curve,
    started: Option<Instant>,
    value: f64,
}

impl Tween {
    /// At rest at `value`.
    pub fn at(value: f64) -> Self {
        Self { from: value, to: value, length: Duration::ZERO, curve: Curve::Linear, started: None, value }
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn target(&self) -> f64 {
        self.to
    }

    pub fn moving(&self) -> bool {
        self.value != self.to
    }

    /// Runs from where it is to `to` over `length`.
    pub fn aim(&mut self, to: f64, length: Duration, curve: Curve) {
        if self.to == to {
            return;
        }
        *self = Self { from: self.value, to, length, curve, started: None, value: self.value };
        if length.is_zero() {
            self.value = to;
        }
    }

    /// Advances to `now` and returns the value. The first frame after an
    /// aim is its start.
    pub fn tick(&mut self, now: Instant) -> f64 {
        if !self.moving() {
            return self.value;
        }
        let started = *self.started.get_or_insert(now);
        let t = now.saturating_duration_since(started).as_secs_f64() / self.length.as_secs_f64().max(f64::EPSILON);
        self.value = if t >= 1.0 { self.to } else { self.from + (self.to - self.from) * self.curve.ease(t) };
        self.value
    }
}

/// A value kept under `id` that eases to `target` over `length`; another
/// frame follows while it moves. With `reduce` it jumps.
pub fn use_tween(
    id: impl Into<ElementId>,
    target: f64,
    length: Duration,
    curve: Curve,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> f64 {
    let state = window.use_keyed_state(id, cx, |_, _| Tween::at(target));
    let (value, moving) = state.update(cx, |tween, _| {
        tween.aim(target, timed(length, reduce), curve);
        (tween.tick(Instant::now()), tween.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    value
}

/// A 0 to 1 value easing with hover or selection, for row highlights
/// (`useEased`).
pub fn use_eased(id: impl Into<ElementId>, on: bool, reduce: bool, window: &mut Window, cx: &mut App) -> f64 {
    use_tween(id, if on { 1.0 } else { 0.0 }, duration::FAST, curve::MOVE, reduce, window, cx)
}

/// A 0 to 1 value fading in quickly with hover and out more slowly, for
/// controls that show only under the pointer (`useHoverFade`).
pub fn use_hover_fade(id: impl Into<ElementId>, on: bool, reduce: bool, window: &mut Window, cx: &mut App) -> f64 {
    let (length, curve) = if on { (duration::HOVER_IN, curve::ENTER) } else { (duration::HOVER_OUT, curve::EXIT) };
    use_tween(id, if on { 1.0 } else { 0.0 }, length, curve, reduce, window, cx)
}

/// An overlay's way in and out (`usePresence`): it springs or eases in,
/// eases out, and stays drawn until it has gone.
#[derive(Clone, Debug, PartialEq)]
pub struct PresenceValue {
    open: bool,
    spring: Option<SpringValue>,
    tween: Tween,
}

impl PresenceValue {
    pub fn new(open: bool) -> Self {
        let value = if open { 1.0 } else { 0.0 };
        Self { open, spring: None, tween: Tween::at(value) }
    }

    /// Opens or closes it.
    pub fn set(&mut self, open: bool, kind: Presence, reduce: bool) {
        if self.open == open {
            return;
        }
        self.open = open;
        let now = self.value();
        if open && kind.spring_in && !reduce {
            let mut value = SpringValue::at(spring::appear(), now);
            value.aim(1.0);
            self.spring = Some(value);
        } else {
            self.spring = None;
            self.tween = Tween::at(now);
            let (length, ease) = if open { (kind.enter, curve::ENTER) } else { (kind.exit, curve::EXIT) };
            self.tween.aim(if open { 1.0 } else { 0.0 }, timed(length, reduce), ease);
        }
    }

    pub fn value(&self) -> f64 {
        self.spring.as_ref().map_or(self.tween.value(), SpringValue::value)
    }

    pub fn moving(&self) -> bool {
        self.spring.as_ref().map_or(self.tween.moving(), SpringValue::moving)
    }

    /// Still to be drawn: open, or on its way out.
    pub fn mounted(&self) -> bool {
        self.open || self.moving()
    }

    pub fn tick(&mut self, now: Instant) -> f64 {
        match &mut self.spring {
            Some(spring) => spring.tick(now),
            None => self.tween.tick(now),
        }
    }
}

/// An overlay's progress under `id`, 0 hidden to 1 shown, or `None` once
/// it has gone.
pub fn use_presence(
    id: impl Into<ElementId>,
    open: bool,
    kind: Presence,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<f64> {
    let state = window.use_keyed_state(id, cx, |_, _| PresenceValue::new(open));
    let (value, moving, mounted) = state.update(cx, |presence, _| {
        presence.set(open, kind, reduce);
        (presence.tick(Instant::now()), presence.moving(), presence.mounted())
    });
    if moving {
        window.request_animation_frame();
    }
    mounted.then_some(value)
}

/// Something that grows in and shrinks out (a badge): what it last was, and
/// how much of it shows, 0 to 1, until it has gone. One there from the
/// first frame doesn't grow. `lengths` are the ways in and out.
pub fn use_shown<T: Clone + 'static>(
    id: impl Into<ElementId>,
    value: Option<T>,
    lengths: (Duration, Duration),
    curve: Curve,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<(T, f64)> {
    let on = value.is_some();
    let state = window.use_keyed_state(id, cx, |_, _| (None::<T>, Tween::at(if on { 1.0 } else { 0.0 })));
    let (shown, moving) = state.update(cx, |(last, tween), _| {
        if value.is_some() {
            *last = value;
        }
        let (target, length) = if on { (1.0, lengths.0) } else { (0.0, lengths.1) };
        tween.aim(target, timed(length, reduce), curve);
        let progress = tween.tick(Instant::now());
        if !on && !tween.moving() {
            *last = None;
        }
        (last.clone().map(|last| (last, progress)), tween.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    shown
}

/// Holds the last value given, so content stays drawn while it animates out
/// (`useLatest`).
pub fn use_latest<T: Clone + 'static>(
    id: impl Into<ElementId>,
    value: Option<T>,
    window: &mut Window,
    cx: &mut App,
) -> Option<T> {
    let state = window.use_keyed_state(id, cx, |_, _| value.clone());
    state.update(cx, |last, _| {
        if value.is_some() {
            last.clone_from(&value);
        }
        last.clone()
    })
}

/// One step of a keyframed run: to `to` over `length` along `curve`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub to: f64,
    pub length: Duration,
    pub curve: Curve,
}

impl Segment {
    pub const fn new(to: f64, length: Duration, curve: Curve) -> Self {
        Self { to, length, curve }
    }
}

/// A run of segments from `from` (`Animated.sequence`): the value
/// `elapsed` in, and whether it has finished.
pub fn sequence(from: f64, segments: &[Segment], elapsed: Duration) -> (f64, bool) {
    let mut start = from;
    let mut left = elapsed;
    for segment in segments {
        if left < segment.length {
            let t = left.as_secs_f64() / segment.length.as_secs_f64();
            return (start + (segment.to - start) * segment.curve.ease(t), false);
        }
        left -= segment.length;
        start = segment.to;
    }
    (start, true)
}

/// A run of segments repeated for ever (`Animated.loop`): the first time
/// from `from`, then from where the run ends.
pub fn looped(from: f64, segments: &[Segment], elapsed: Duration) -> f64 {
    let period: Duration = segments.iter().map(|segment| segment.length).sum();
    if period.is_zero() || elapsed < period {
        return sequence(from, segments, elapsed).0;
    }
    let end = segments.last().map_or(from, |segment| segment.to);
    let into = Duration::from_secs_f64(elapsed.as_secs_f64() % period.as_secs_f64());
    sequence(end, segments, into).0
}

/// How long since `key` last changed under `id` (the moment an effect
/// re-ran in React), or `None` before the first change when `skip_first`.
pub fn use_since<K: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    key: K,
    skip_first: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<Duration> {
    let state = window.use_keyed_state(id, cx, |_, _| (key.clone(), if skip_first { None } else { Some(Instant::now()) }));
    state.update(cx, |(last, since), _| {
        if *last != key {
            *last = key;
            *since = Some(Instant::now());
        }
        since.map(|at| at.elapsed())
    })
}

/// A badge's bounce as its `count` grows: 1, a third larger, and back.
pub fn use_bounce(id: impl Into<ElementId>, count: u32, reduce: bool, window: &mut Window, cx: &mut App) -> f64 {
    let state = window.use_keyed_state(id, cx, |_, _| (count, None::<Instant>));
    let since = state.update(cx, |(last, since), _| {
        if count > *last {
            *since = Some(Instant::now());
        }
        *last = count;
        since.map(|at| at.elapsed())
    });
    let Some(since) = since.filter(|since| !reduce && *since < duration::BOUNCE) else { return 1.0 };
    window.request_animation_frame();
    let up = duration::BOUNCE.mul_f64(0.3);
    let up = Segment { to: BOUNCE_TO, length: up, curve: Curve::CubicOut };
    let back = Segment { to: 1.0, length: duration::BOUNCE.mul_f64(0.7), curve: Curve::CubicOut };
    sequence(1.0, &[up, back], since).0
}

/// Turning from one page of an ordered set to another: how far the new one
/// has arrived, 0 to 1, and which way it comes from, 1 from further on and
/// -1 from further back.
pub fn use_travel(id: impl Into<ElementId>, place: usize, reduce: bool, window: &mut Window, cx: &mut App) -> (f64, f64) {
    let state = window.use_keyed_state(id, cx, |_, _| (place, 0.0, Tween::at(1.0)));
    let (arrived, way, moving) = state.update(cx, |(last, way, tween), _| {
        if *last != place {
            *way = if place > *last { 1.0 } else { -1.0 };
            *last = place;
            *tween = Tween::at(0.0);
            tween.aim(1.0, timed(duration::SLOW, reduce), curve::GLIDE);
        }
        (tween.tick(Instant::now()), *way, tween.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    (arrived, way)
}

/// Draws the window again once `at` has come, for something that stands still
/// until then. Asked for the same moment again it changes nothing, and with
/// `None`, or once it is no longer drawn, it lets go.
pub fn use_wake(id: impl Into<ElementId>, at: Option<Instant>, window: &mut Window, cx: &mut App) {
    let state = window.use_keyed_state(id, cx, |_, _| (None::<Instant>, None::<gpui::Task<()>>));
    state.update(cx, |(due, timer), cx| {
        let close = |a: Instant, b: Instant| a.max(b).duration_since(a.min(b)) < duration::FRAME;
        if due.zip(at).is_some_and(|(due, at)| close(due, at)) || (due.is_none() && at.is_none()) {
            return;
        }
        *due = at;
        *timer = at.map(|at| {
            let wait = at.saturating_duration_since(Instant::now());
            window.spawn(cx, async move |cx| {
                cx.background_executor().timer(wait).await;
                let _ = cx.update(|window, _| window.refresh());
            })
        });
    });
}

/// Keep pending rows interactive only as long as their existing grace
/// period permits. A single wakeup replaces per-frame polling. Clearing
/// the pending flag or removing the element drops the timer.
pub fn use_deadline(
    id: impl Into<ElementId>,
    pending: bool,
    visible: bool,
    delay: Duration,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let state = window.use_keyed_state(id, cx, |_, _| (None::<Instant>, None::<gpui::Task<()>>));
    state.update(cx, |(since, timer), cx| {
        if !pending {
            *since = None;
            *timer = None;
            return false;
        }
        let elapsed = since.get_or_insert_with(Instant::now).elapsed();
        if elapsed >= delay {
            return true;
        }
        if !visible {
            *timer = None;
        } else if timer.is_none() {
            *timer = Some(window.spawn(cx, async move |cx| {
                cx.background_executor().timer(delay - elapsed).await;
                let _ = cx.update(|window, _| window.refresh());
            }));
        }
        false
    })
}

/// A refused input's shake (`useShake`): its sideways shift and, with
/// reduced motion, a red flash instead, `elapsed` after the refusal.
pub fn shake_at(elapsed: Duration, reduce: bool) -> (f64, f64, bool) {
    use merlin_theme::motion::{SHAKE_REACH, SHAKE_SWINGS};
    if reduce {
        let flash =
            [Segment::new(1.0, duration::FAST, curve::ENTER), Segment::new(0.0, duration::SHAKE - duration::FAST, curve::EXIT)];
        let (value, done) = sequence(0.0, &flash, elapsed);
        return (0.0, value, done);
    }
    let step = duration::SHAKE / SHAKE_SWINGS.len() as u32;
    let swings: Vec<Segment> = SHAKE_SWINGS.iter().map(|share| Segment::new(share * SHAKE_REACH, step, curve::MOVE)).collect();
    let (x, done) = sequence(0.0, &swings, elapsed);
    (x, 0.0, done)
}

/// A playing tab's equaliser bars (`useEqualiser`), each rising and falling
/// on its own period; at rest when not playing.
pub fn equaliser_at(elapsed: Option<Duration>) -> [f64; 3] {
    use merlin_theme::motion::{EQUALISER_LOW, EQUALISER_REST};
    let Some(elapsed) = elapsed else { return EQUALISER_REST };
    std::array::from_fn(|i| {
        let d = duration::EQUALISER[i];
        looped(EQUALISER_REST[i], &[Segment::new(1.0, d, curve::MOVE), Segment::new(EQUALISER_LOW, d, curve::MOVE)], elapsed)
    })
}

/// An opacity breathing gently while busy (`useBreathe`).
pub fn breathe_at(elapsed: Option<Duration>) -> f64 {
    use merlin_theme::motion::BREATHE_LOW;
    let Some(elapsed) = elapsed else { return 1.0 };
    looped(
        1.0,
        &[Segment::new(BREATHE_LOW, duration::BREATHE, Curve::SinInOut), Segment::new(1.0, duration::BREATHE, Curve::SinInOut)],
        elapsed,
    )
}

/// The new tab page's area light, dimming once and coming back
/// (`useAreaLight`).
pub fn area_light_at(elapsed: Duration) -> (f64, bool) {
    use merlin_theme::motion::AREA_LIGHT_LOW;
    sequence(
        1.0,
        &[
            Segment::new(AREA_LIGHT_LOW, duration::AREA_LIGHT, Curve::SinInOut),
            Segment::new(1.0, duration::AREA_LIGHT, Curve::SinInOut),
        ],
        elapsed,
    )
}

/// The address field's loading bar (`useLoadingBar`): `fill` runs 0 to 1
/// while loading and on to 2 as it finishes, `comet` 0 to 1 over the
/// finish, and `opacity` shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoadingBar {
    pub fill: f64,
    pub opacity: f64,
    pub comet: f64,
}

/// Where a loading bar is: it waits a moment before showing, so a quick
/// load never flashes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LoadingPhase {
    Hidden,
    /// Loading, not shown yet.
    Waiting(Instant),
    /// Loading and shown since then.
    Loading(Instant),
    /// Finished at that moment, from where the fill and opacity were.
    Finishing(Instant, f64, f64),
}

impl LoadingPhase {
    /// What the bar shows at `now`, and whether it is still moving.
    pub fn sample(self, now: Instant, reduce: bool) -> (LoadingBar, bool) {
        use merlin_theme::motion::Curve::{CubicOut, QuadIn};
        let hidden = LoadingBar { fill: 0.0, opacity: 0.0, comet: 0.0 };
        match self {
            Self::Hidden | Self::Waiting(_) => (hidden, false),
            Self::Loading(since) => {
                if reduce {
                    return (LoadingBar { fill: 0.32, opacity: 1.0, comet: 0.0 }, false);
                }
                let t = now.saturating_duration_since(since);
                let (opacity, _) = sequence(0.0, &[Segment::new(1.0, duration::LOAD_SHOW, CubicOut)], t);
                let (fill, done) = sequence(
                    0.0,
                    &[Segment::new(0.32, duration::LOAD_START, CubicOut), Segment::new(1.0, duration::LOAD_CREEP, CubicOut)],
                    t,
                );
                (LoadingBar { fill, opacity, comet: 0.0 }, !done)
            }
            Self::Finishing(since, fill_from, opacity_from) => {
                let t = now.saturating_duration_since(since);
                let (rise, _) = sequence(opacity_from, &[Segment::new(1.0, duration::LOAD_SHOW, CubicOut)], t);
                let (fill, _) = sequence(fill_from, &[Segment::new(2.0, duration::LOAD_FINISH, CubicOut)], t);
                let (comet, _) = sequence(0.0, &[Segment::new(1.0, duration::LOAD_FINISH, CubicOut)], t);
                let hold = duration::LOAD_FINISH + duration::LOAD_HOLD;
                if t < hold {
                    return (LoadingBar { fill, opacity: rise, comet }, true);
                }
                let (opacity, done) = sequence(rise, &[Segment::new(0.0, duration::LOAD_FADE, QuadIn)], t - hold);
                (LoadingBar { fill, opacity, comet }, !done)
            }
        }
    }

    /// The phase after `loading` is seen at `now`.
    pub fn next(self, loading: bool, now: Instant, reduce: bool) -> Self {
        match (self, loading) {
            (Self::Hidden, true) => Self::Waiting(now),
            (Self::Waiting(since), true) if now.saturating_duration_since(since) >= duration::LOAD_DELAY => {
                Self::Loading(since + duration::LOAD_DELAY)
            }
            (Self::Finishing(..), true) => Self::Loading(now),
            (Self::Waiting(_), false) => Self::Hidden,
            (Self::Loading(_), false) if reduce => Self::Hidden,
            (phase @ Self::Loading(_), false) => {
                let (bar, _) = phase.sample(now, reduce);
                Self::Finishing(now, bar.fill, bar.opacity)
            }
            (phase, _) => phase,
        }
    }
}

/// The loading bar for a field under `id`.
pub fn use_loading_bar(id: impl Into<ElementId>, loading: bool, reduce: bool, window: &mut Window, cx: &mut App) -> LoadingBar {
    let state = window.use_keyed_state(id, cx, |_, _| (LoadingPhase::Hidden, None::<gpui::Task<()>>));
    let now = Instant::now();
    let (bar, moving) = state.update(cx, |(phase, timer), cx| {
        *phase = phase.next(loading, now, reduce);
        // Wake once at the reveal deadline. Dropping this element or
        // finishing a quick navigation cancels the outstanding wake.
        if let LoadingPhase::Waiting(since) = *phase {
            if timer.is_none() {
                let deadline = since + duration::LOAD_DELAY;
                *timer = Some(window.spawn(cx, async move |cx| {
                    cx.background_executor().timer(deadline.saturating_duration_since(Instant::now())).await;
                    let _ = cx.update(|window, _| window.refresh());
                }));
            }
        } else {
            *timer = None;
        }
        let (bar, moving) = phase.sample(now, reduce);
        if !moving && matches!(phase, LoadingPhase::Finishing(..)) {
            *phase = LoadingPhase::Hidden;
        }
        (bar, moving)
    });
    // Load completion comes from the tab model even when the bar is at rest.
    if moving {
        window.request_animation_frame();
    }
    bar
}

#[cfg(test)]
mod tests {
    use super::*;
    use merlin_theme::motion::spring;

    #[test]
    fn springs_to_its_target_and_rests_there() {
        let mut value = SpringValue::at(spring::press(), 1.0);
        value.aim(0.96);
        let start = Instant::now();
        let mut frames = 0;
        while value.moving() {
            frames += 1;
            value.tick(start + FIRST_FRAME * frames);
            assert!(frames < 200, "never rested");
        }
        assert_eq!(value.value(), 0.96);
        // The press spring never passes its rest.
        assert!(frames > 3);
    }

    #[test]
    fn a_new_target_keeps_its_speed() {
        // One soft enough to still be moving a frame after it is sent back.
        let mut value = SpringValue::at(spring::slide(), 1.0);
        value.aim(0.0);
        let start = Instant::now();
        value.tick(start);
        value.tick(start + FIRST_FRAME);
        let before = value.value();
        value.aim(1.0);
        value.tick(start + FIRST_FRAME * 2);
        // Still heading down for a moment: it kept its speed.
        assert!(value.value() < before);
    }

    /// Every (time, value) of `dip` from `start` until it rests.
    fn run(dip: &mut Dip, start: Instant) -> Vec<(Duration, f64)> {
        let mut seen = Vec::new();
        for frame in 0..200 {
            let at = FIRST_FRAME * frame;
            let (value, moving) = dip.tick(start + at, false);
            seen.push((at, value));
            if !moving && dip.resting() {
                return seen;
            }
        }
        panic!("never rested");
    }

    #[test]
    fn a_click_too_quick_to_draw_still_dips_and_springs_back() {
        let mut dip = Dip::default();
        assert!(dip.resting());
        // Down and up again between two frames.
        dip.press();
        dip.release();
        assert!(!dip.held() && !dip.resting());
        let seen = run(&mut dip, Instant::now());
        let deepest = seen.iter().map(|(_, v)| *v).fold(0.0, f64::max);
        assert!(deepest > 0.9 && deepest <= 1.0, "{deepest}");
        assert!(seen.iter().filter(|(at, _)| *at < duration::PRESS_HOLD).is_sorted_by(|a, b| a.1 <= b.1), "down while held");
        let past = seen.iter().map(|(_, v)| *v).fold(1.0, f64::min);
        assert!(past < -0.02 && past > -0.12, "a little past its rest: {past}");
        assert_eq!(seen.last().unwrap().1, 0.0);
        assert!(seen.last().unwrap().0 < Duration::from_millis(600), "{:?}", seen.last());
    }

    #[test]
    fn a_held_press_stays_down_without_drawing() {
        let mut dip = Dip::default();
        dip.press();
        let start = Instant::now();
        let frames = (0..60).take_while(|frame| dip.tick(start + FIRST_FRAME * *frame, false).1).count();
        assert!(frames < 30, "it rests while held: {frames}");
        assert_eq!(dip.tick(start + Duration::from_secs(5), false), (1.0, false));
        dip.release();
        assert!(dip.tick(start + Duration::from_secs(6), false).1);
    }

    #[test]
    fn a_press_is_still_with_reduced_motion() {
        let mut dip = Dip::default();
        dip.press();
        assert_eq!(dip.tick(Instant::now(), true), (0.0, false));
        assert!(dip.held());
        dip.release();
        assert_eq!(dip.tick(Instant::now(), true), (0.0, false));
        assert!(dip.resting());
    }

    #[test]
    fn a_popup_springs_in_from_hidden_and_leaves_faster() {
        let mut popup = PopupValue::default();
        let start = Instant::now();
        assert!(!popup.mounted());
        // Nothing to draw while it stays closed.
        assert_eq!(popup.tick(false, start, false), (None, false));
        let length = |popup: &mut PopupValue, open: bool, start: Instant| {
            let mut seen = Vec::new();
            for frame in 0..200 {
                let (progress, moving) = popup.tick(open, start + FIRST_FRAME * frame, false);
                seen.extend(progress);
                if !moving {
                    return seen;
                }
            }
            panic!("never rested");
        };
        let coming = length(&mut popup, true, start);
        assert!(coming[0] < 0.2, "its first frame is near hidden: {}", coming[0]);
        assert!(coming.iter().filter(|p| **p > 0.1 && **p < 0.9).count() >= 4, "it is seen on its way: {coming:?}");
        assert_eq!(coming.last(), Some(&1.0));
        let going = length(&mut popup, false, start + Duration::from_secs(9));
        assert!(going.len() < coming.len() && going.is_sorted_by(|a, b| a >= b), "{going:?}");
        assert!(!popup.mounted());
    }

    #[test]
    fn a_popup_reopened_on_its_way_out_turns_round_where_it_is() {
        let mut popup = PopupValue::default();
        let start = Instant::now();
        popup.tick(true, start, true);
        let mut last = 1.0;
        for frame in 0..4 {
            last = popup.tick(false, start + FIRST_FRAME * frame, false).0.expect("still leaving");
        }
        assert!(last < 0.9);
        let back = popup.tick(true, start + FIRST_FRAME * 4, false).0.expect("open");
        assert!((back - last).abs() < 0.2, "{last} to {back}");
        // Reduce Motion: there at once, gone at once.
        assert_eq!(popup.tick(true, start, true), (Some(1.0), false));
        assert_eq!(popup.tick(false, start, true), (None, false));
    }

    #[test]
    fn jumps_with_reduced_motion() {
        let mut value = SpringValue::at(spring::press(), 1.0);
        value.jump(0.5);
        assert!(!value.moving());
        assert_eq!(value.tick(Instant::now()), 0.5);
    }

    #[test]
    fn a_tween_eases_to_its_target_in_its_time() {
        let mut tween = Tween::at(0.0);
        tween.aim(1.0, Duration::from_millis(100), curve::MOVE);
        let start = Instant::now();
        assert_eq!(tween.tick(start), 0.0);
        let half = tween.tick(start + Duration::from_millis(50));
        assert!(half > 0.5 && half < 1.0, "{half}");
        assert_eq!(tween.tick(start + Duration::from_millis(100)), 1.0);
        assert!(!tween.moving());
    }

    #[test]
    fn a_presence_stays_mounted_until_it_has_gone() {
        use merlin_theme::motion::presence;
        let mut shown = PresenceValue::new(false);
        assert!(!shown.mounted());
        shown.set(true, presence::DIALOG, false);
        assert!(shown.mounted());
        let start = Instant::now();
        let mut frames = 0;
        while shown.moving() {
            frames += 1;
            shown.tick(start + FIRST_FRAME * frames);
            assert!(frames < 200);
        }
        assert_eq!(shown.value(), 1.0);
        shown.set(false, presence::DIALOG, false);
        assert!(shown.mounted());
        let later = start + FIRST_FRAME * (frames + 1);
        shown.tick(later);
        shown.tick(later + presence::DIALOG.exit);
        assert!(!shown.mounted());
        // Reduced motion: gone at once.
        shown.set(true, presence::POPOVER, true);
        assert_eq!(shown.value(), 1.0);
    }

    #[test]
    fn a_sequence_runs_its_segments_in_turn_and_a_loop_repeats() {
        let steps = [
            Segment::new(1.0, Duration::from_millis(100), Curve::Linear),
            Segment::new(0.0, Duration::from_millis(100), Curve::Linear),
        ];
        assert_eq!(sequence(0.0, &steps, Duration::from_millis(50)), (0.5, false));
        assert_eq!(sequence(0.0, &steps, Duration::from_millis(150)), (0.5, false));
        assert_eq!(sequence(0.0, &steps, Duration::from_millis(250)), (0.0, true));
        assert!((looped(0.0, &steps, Duration::from_millis(250)) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_shake_swings_and_settles_and_reduced_motion_flashes() {
        let (x, flash, done) = shake_at(duration::SHAKE / 14, false);
        assert!(x > 0.0 && flash == 0.0 && !done);
        assert_eq!(shake_at(duration::SHAKE, false), (0.0, 0.0, true));
        let (x, flash, _) = shake_at(duration::FAST, true);
        assert_eq!((x, flash), (0.0, 1.0));
    }

    #[test]
    fn stalled_and_reduced_motion_loads_rest_until_the_model_changes() {
        let start = Instant::now();
        let waiting = LoadingPhase::Hidden.next(true, start, false);
        assert!(!waiting.sample(start, false).1);
        let shown = start + duration::LOAD_DELAY;
        let loading = waiting.next(true, shown, false);
        assert!(!loading.sample(shown, true).1);
        assert_eq!(loading.next(false, shown, true), LoadingPhase::Hidden);
        let stalled = shown + duration::LOAD_START + duration::LOAD_CREEP;
        assert!(!loading.sample(stalled, false).1);
        let finish = loading.next(false, stalled, false);
        assert!(finish.sample(stalled, false).1);
        assert!(matches!(finish.next(true, stalled, false), LoadingPhase::Loading(_)));
    }

    #[test]
    fn a_loading_bar_waits_creeps_and_sweeps_out() {
        let start = Instant::now();
        let mut phase = LoadingPhase::Hidden.next(true, start, false);
        assert!(matches!(phase, LoadingPhase::Waiting(_)));
        // A quick load never shows.
        assert_eq!(phase.next(false, start + Duration::from_millis(50), false), LoadingPhase::Hidden);
        phase = phase.next(true, start + duration::LOAD_DELAY, false);
        let shown = start + duration::LOAD_DELAY + duration::LOAD_START;
        let (bar, moving) = phase.sample(shown, false);
        assert!((bar.fill - 0.32).abs() < 1e-9 && bar.opacity == 1.0 && moving);
        phase = phase.next(false, shown, false);
        let (bar, _) = phase.sample(shown + duration::LOAD_FINISH, false);
        assert_eq!((bar.fill, bar.comet, bar.opacity), (2.0, 1.0, 1.0));
        let end = shown + duration::LOAD_FINISH + duration::LOAD_HOLD + duration::LOAD_FADE;
        assert_eq!(phase.sample(end, false), (LoadingBar { fill: 2.0, opacity: 0.0, comet: 1.0 }, false));
    }
}

/// Where a flying icon is (`flyTo`): it rises from `from` and grows in,
/// then curves into `to`, shrinking and fading as it lands. With reduced
/// motion it only fades in and out where it started. Gives (x, y, scale,
/// opacity) `elapsed` in, and whether it has landed.
pub fn flight_at(elapsed: Duration, from: (f64, f64), to: (f64, f64), reduce: bool) -> ((f64, f64, f64, f64), bool) {
    use merlin_theme::motion::flight;
    if reduce {
        let fade = [Segment::new(1.0, duration::BASE, curve::ENTER), Segment::new(0.0, duration::SLOW, curve::EXIT)];
        let (opacity, done) = sequence(0.0, &fade, elapsed);
        return ((from.0, from.1, flight::START_SCALE, opacity), done);
    }
    let (rise, travel) = (duration::FLY_RISE, duration::FLY_TRAVEL);
    let (x, _) =
        sequence(from.0, &[Segment::new(from.0, rise, Curve::Linear), Segment::new(to.0, travel, Curve::CubicOut)], elapsed);
    let (y, _) = sequence(
        from.1,
        &[Segment::new(from.1 - flight::LIFT, rise, curve::ENTER), Segment::new(to.1, travel, Curve::CubicIn)],
        elapsed,
    );
    let (scale, _) = sequence(
        flight::START_SCALE,
        &[Segment::new(1.0, rise, Curve::BackOut(2.0)), Segment::new(flight::LAND_SCALE, travel, Curve::QuadIn)],
        elapsed,
    );
    let (opacity, done) = sequence(
        0.0,
        &[
            Segment::new(1.0, rise, curve::ENTER),
            Segment::new(1.0, travel - duration::FAST, Curve::Linear),
            Segment::new(0.0, duration::FAST, curve::EXIT),
        ],
        elapsed,
    );
    ((x, y, scale, opacity), done)
}

/// How long that takes.
pub fn flight_length(reduce: bool) -> Duration {
    if reduce { duration::BASE + duration::SLOW } else { duration::FLY_RISE + duration::FLY_TRAVEL }
}

/// Something knocked each time `count` grows: it sets off at `speed` points a
/// second and springs back to 0. Still with `reduce`.
pub fn use_knock(
    id: impl Into<ElementId>,
    count: u64,
    speed: f64,
    spring: Spring,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> f64 {
    let state = window.use_keyed_state(id, cx, |_, _| (count, SpringValue::at(spring, 0.0).resting_within(0.02, 1.0)));
    let (value, moving) = state.update(cx, |(last, value), _| {
        if count > *last && !reduce {
            value.push(speed);
        }
        *last = count;
        if reduce {
            value.jump(0.0);
        }
        (value.tick(Instant::now()), value.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    value
}

#[cfg(test)]
mod flight_tests {
    use super::*;

    #[test]
    fn a_flight_rises_then_lands_on_its_target() {
        let from = (100.0, 100.0);
        let to = (10.0, 300.0);
        let ((_, y, _, _), _) = flight_at(duration::FLY_RISE, from, to, false);
        assert!(y < from.1, "it rose");
        let ((x, y, scale, opacity), done) = flight_at(duration::FLY_RISE + duration::FLY_TRAVEL, from, to, false);
        assert!(done);
        assert_eq!((x, y), to);
        assert_eq!(opacity, 0.0);
        assert!(scale < 1.0);
        let ((x, y, _, _), done) = flight_at(duration::BASE, from, to, true);
        assert_eq!((x, y), from);
        assert!(!done);
    }
}

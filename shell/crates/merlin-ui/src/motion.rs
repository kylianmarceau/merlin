//! Motion for GPUI elements (`motion.ts`'s hooks): springs kept in element
//! state, stepped once a frame as React Native steps its springs.

use std::time::{Duration, Instant};

use gpui::{App, ElementId, Window};
use merlin_theme::motion::{
    Curve, Presence, Spring, SpringAnimation, curve, duration, spring, timed,
};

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
        Self {
            animation: SpringAnimation::new(spring, value, value, 0.0),
            last: None,
        }
    }

    pub fn value(&self) -> f64 {
        self.animation.value
    }

    pub fn target(&self) -> f64 {
        self.animation.to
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

    /// Puts it at rest at `to` at once (reduced motion).
    pub fn jump(&mut self, to: f64) {
        *self = Self::at(self.animation.spring, to);
    }

    /// Advances to `now` and returns the value.
    pub fn tick(&mut self, now: Instant) -> f64 {
        if !self.moving() {
            self.last = None;
            return self.value();
        }
        let delta = self
            .last
            .map_or(FIRST_FRAME, |last| now.saturating_duration_since(last));
        self.last = Some(now);
        self.animation.step(delta)
    }
}

/// A spring kept in the element state under `id`, sent towards `target`
/// and drawn this frame; another frame follows while it moves. With
/// `reduce` it jumps there.
pub fn use_spring(
    id: impl Into<ElementId>,
    spring: Spring,
    target: f64,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> f64 {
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
        Self {
            from: value,
            to: value,
            length: Duration::ZERO,
            curve: Curve::Linear,
            started: None,
            value,
        }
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
        *self = Self {
            from: self.value,
            to,
            length,
            curve,
            started: None,
            value: self.value,
        };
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
        let t = now.saturating_duration_since(started).as_secs_f64()
            / self.length.as_secs_f64().max(f64::EPSILON);
        self.value = if t >= 1.0 {
            self.to
        } else {
            self.from + (self.to - self.from) * self.curve.ease(t)
        };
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
pub fn use_eased(
    id: impl Into<ElementId>,
    on: bool,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> f64 {
    use_tween(
        id,
        if on { 1.0 } else { 0.0 },
        duration::FAST,
        curve::MOVE,
        reduce,
        window,
        cx,
    )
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
        Self {
            open,
            spring: None,
            tween: Tween::at(value),
        }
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
            let (length, ease) = if open {
                (kind.enter, curve::ENTER)
            } else {
                (kind.exit, curve::EXIT)
            };
            self.tween
                .aim(if open { 1.0 } else { 0.0 }, timed(length, reduce), ease);
        }
    }

    pub fn value(&self) -> f64 {
        self.spring
            .as_ref()
            .map_or(self.tween.value(), SpringValue::value)
    }

    pub fn moving(&self) -> bool {
        self.spring
            .as_ref()
            .map_or(self.tween.moving(), SpringValue::moving)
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
        (
            presence.tick(Instant::now()),
            presence.moving(),
            presence.mounted(),
        )
    });
    if moving {
        window.request_animation_frame();
    }
    mounted.then_some(value)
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
        let mut value = SpringValue::at(spring::press(), 1.0);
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
}

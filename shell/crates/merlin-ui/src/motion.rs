//! Motion for GPUI elements (`motion.ts`'s hooks): springs kept in element
//! state, stepped once a frame as React Native steps its springs.

use std::time::{Duration, Instant};

use gpui::{App, ElementId, Window};
use merlin_theme::motion::{Spring, SpringAnimation};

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
        let delta = self.last.map_or(FIRST_FRAME, |last| now.saturating_duration_since(last));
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
}

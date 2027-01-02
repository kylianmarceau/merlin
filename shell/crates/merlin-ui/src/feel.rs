//! What a hand feels: how fast a drag is going as it is let go, and the
//! trackpad's tick as something catches or snaps, which the platform gives.

use std::time::{Duration, Instant};

use gpui::{App, Global};
use merlin_theme::motion::drag;

/// How fast a drag is going, in points a second. The last moves weigh most,
/// and one that has stopped before it is let go has no speed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pace {
    last: Option<(f32, Instant)>,
    speed: f32,
}

impl Pace {
    /// Takes hold at `place`.
    pub fn start(place: f32, now: Instant) -> Self {
        Self { last: Some((place, now)), speed: 0.0 }
    }

    /// It has come to `place`.
    pub fn feed(&mut self, place: f32, now: Instant) {
        if let Some((from, then)) = self.last {
            let since = now.saturating_duration_since(then).max(Duration::from_millis(drag::LEAST_GAP));
            let speed = (place - from) / since.as_secs_f32();
            self.speed += (speed - self.speed) * drag::NEWEST;
        }
        self.last = Some((place, now));
    }

    /// Its speed as it is let go.
    pub fn speed(&self, now: Instant) -> f32 {
        match self.last {
            Some((_, then)) if now.saturating_duration_since(then) < drag::STOPPED => self.speed,
            _ => 0.0,
        }
    }
}

/// Gives one tick; the platform supplies it (`merlin-macos` on macOS). Only
/// trackpads that can press back feel it.
pub type GiveTick = fn();

#[derive(Clone, Copy, Default)]
struct Ticks(Option<GiveTick>);

impl Global for Ticks {}

/// Lets controls tick the trackpad with `tick`.
pub fn install_ticks(tick: GiveTick, cx: &mut App) {
    cx.set_global(Ticks(Some(tick)));
}

/// Ticks the trackpad once: something caught, or came to a new place.
pub fn tick_trackpad(cx: &App) {
    if let Some(Ticks(Some(tick))) = cx.try_global::<Ticks>() {
        tick();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_is_as_fast_as_its_last_moves_and_has_no_speed_once_it_stops() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut pace = Pace::start(0.0, start);
        for i in 1..=10 {
            pace.feed(i as f32 * 4.0, at(i * 16));
        }
        let speed = pace.speed(at(164));
        assert!((240.0..260.0).contains(&speed), "4 points every 16 ms: {speed}");
        assert_eq!(pace.speed(at(160 + 200)), 0.0, "held still before letting go");
        pace.feed(20.0, at(176));
        assert!(pace.speed(at(177)) < 0.0, "it has turned round");
    }

    #[test]
    fn two_moves_at_the_same_moment_dont_count_as_endless_speed() {
        let now = Instant::now();
        let mut pace = Pace::start(0.0, now);
        pace.feed(1.0, now);
        assert!(pace.speed(now).is_finite() && pace.speed(now) <= 250.0);
    }
}

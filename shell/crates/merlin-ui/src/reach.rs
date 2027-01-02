//! Something that reaches over to where it is going: its two edges move on
//! springs of their own, the one in front quicker, so it stretches on the
//! way and draws itself together as it lands. Switches, segmented choices,
//! the ring round a chosen picture and the tip under a button all move so.

use std::time::Instant;

use gpui::{App, ElementId, Window};
use merlin_theme::motion::controls::Gait;

use crate::motion::SpringValue;

/// The edges rest once this close, and this slow, in points.
const STILL: (f64, f64) = (0.02, 0.5);

/// Two edges on one axis.
#[derive(Clone, Debug, PartialEq)]
pub struct Reach {
    start: SpringValue,
    end: SpringValue,
}

impl Reach {
    /// At rest between `start` and `end`.
    pub fn at(start: f64, end: f64) -> Self {
        let spring = merlin_theme::motion::spring::slide();
        let edge = |at| SpringValue::at(spring, at).resting_within(STILL.0, STILL.1);
        Self { start: edge(start), end: edge(end) }
    }

    /// With rest thresholds for a range of 0 to 1.
    pub fn of_shares(start: f64, end: f64) -> Self {
        let spring = merlin_theme::motion::spring::slide();
        Self { start: SpringValue::at(spring, start), end: SpringValue::at(spring, end) }
    }

    /// Where its edges are.
    pub fn edges(&self) -> (f64, f64) {
        (self.start.value(), self.end.value())
    }

    /// Where its edges are going.
    pub fn target(&self) -> (f64, f64) {
        (self.start.target(), self.end.target())
    }

    pub fn moving(&self) -> bool {
        self.start.moving() || self.end.moving()
    }

    /// Sends it to lie between `start` and `end`, the edge in front first.
    /// An edge keeps the speed it has.
    pub fn aim(&mut self, start: f64, end: f64, gait: Gait) {
        let (from, to) = (self.target(), (start, end));
        if from == to {
            return;
        }
        let onward = to.0 + to.1 >= from.0 + from.1;
        let (first, last) = if onward { (gait.tail, gait.lead) } else { (gait.lead, gait.tail) };
        self.start.aim_on(first, start);
        self.end.aim_on(last, end);
    }

    /// The same, thrown at `speed` a second.
    pub fn throw(&mut self, start: f64, end: f64, speed: f64, gait: Gait) {
        self.aim(start, end, gait);
        let onward = speed >= 0.0;
        let front = if onward { &mut self.end } else { &mut self.start };
        front.push(speed - front.velocity());
    }

    /// Puts it there at once.
    pub fn jump(&mut self, start: f64, end: f64) {
        self.start.jump(start);
        self.end.jump(end);
    }

    /// Moves it along by `by` as it is, for a place that has itself moved.
    pub fn carry(&mut self, by: f64) {
        let moved = |edge: &SpringValue| {
            let mut next = edge.clone();
            next.carry(by);
            next
        };
        (self.start, self.end) = (moved(&self.start), moved(&self.end));
    }

    /// Advances to `now` and returns its edges, never crossed over.
    pub fn tick(&mut self, now: Instant) -> (f64, f64) {
        let (start, end) = (self.start.tick(now), self.end.tick(now));
        (start.min(end), end.max(start))
    }
}

/// How much thinner it is for being `length` long where it rests `own`
/// long: `most` once it is twice as long.
pub fn thinned(length: f32, own: f32, most: f32) -> f32 {
    1.0 - most * ((length - own) / own.max(1.0)).clamp(0.0, 1.0)
}

/// A [`Reach`] kept under `id` and sent to lie between `start` and `end`;
/// another frame follows while it moves. With `reduce` it jumps there.
pub fn use_reach(
    id: impl Into<ElementId>,
    (start, end): (f64, f64),
    gait: Gait,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> (f64, f64) {
    let state = window.use_keyed_state(id, cx, |_, _| Reach::at(start, end));
    let (edges, moving) = state.update(cx, |reach, _| {
        if reduce {
            reach.jump(start, end);
        } else {
            reach.aim(start, end, gait);
        }
        (reach.tick(Instant::now()), reach.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    edges
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use merlin_theme::motion::controls::{segments, switch};

    use super::*;

    /// Every pair of edges from now until it rests, a 60th of a second apart.
    fn run(reach: &mut Reach) -> Vec<(f64, f64)> {
        let start = Instant::now();
        let mut seen = Vec::new();
        for frame in 0..240 {
            if !reach.moving() {
                break;
            }
            seen.push(reach.tick(start + Duration::from_micros(16_667 * frame)));
        }
        seen
    }

    #[test]
    fn the_edge_in_front_goes_first_either_way_and_both_arrive() {
        for (from, to) in [((0.0, 50.0), (80.0, 140.0)), ((80.0, 140.0), (0.0, 50.0))] {
            let mut reach = Reach::at(from.0, from.1);
            reach.aim(to.0, to.1, segments::gait());
            let seen = run(&mut reach);
            let longest = seen.iter().map(|(a, b)| b - a).fold(0.0, f64::max);
            assert!(longest > 75.0, "it reaches over on the way: {longest}");
            assert!(seen.iter().all(|(a, b)| a <= b), "its edges never cross");
            assert_eq!(reach.edges(), to);
            assert!(!reach.moving());
        }
    }

    #[test]
    fn a_switchs_thumb_stretches_by_about_a_third_on_its_way_over() {
        // A 16-point thumb with 16 points to go. The press that sent it
        // reaches a little further still (`controls::switch_thumb`).
        let mut reach = Reach::at(0.0, 16.0);
        reach.aim(16.0, 32.0, switch::gait());
        let longest = run(&mut reach).iter().map(|(a, b)| b - a).fold(0.0, f64::max);
        assert!((20.5..23.0).contains(&longest), "{longest}");
    }

    #[test]
    fn it_turns_round_where_it_is_and_asking_again_changes_nothing() {
        let mut reach = Reach::at(0.0, 10.0);
        let start = Instant::now();
        reach.aim(100.0, 110.0, segments::gait());
        reach.tick(start);
        let (_, there) = reach.tick(start + Duration::from_millis(60));
        reach.aim(100.0, 110.0, segments::gait());
        assert_eq!(reach.edges().1, there);
        reach.aim(0.0, 10.0, segments::gait());
        assert_eq!(reach.edges().1, there, "no jump as it turns back");
        run(&mut reach);
        assert_eq!(reach.edges(), (0.0, 10.0));
    }

    #[test]
    fn it_thins_only_while_it_is_longer_than_at_rest() {
        assert_eq!(thinned(16.0, 16.0, 0.2), 1.0);
        assert_eq!(thinned(12.0, 16.0, 0.2), 1.0);
        assert!((thinned(24.0, 16.0, 0.2) - 0.9).abs() < 1e-6);
        assert!((thinned(90.0, 16.0, 0.2) - 0.8).abs() < 1e-6);
    }
}

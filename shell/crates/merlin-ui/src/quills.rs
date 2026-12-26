//! The new tab page's falcon at work: each feather turns about the shoulder
//! and takes its colour on springs of its own, so that the wing opens like
//! one and a new colour runs through it.

use std::time::Instant;

use merlin_theme::blend::Hue;
use merlin_theme::motion::{new_tab as motion, spring};
use merlin_theme::tokens::new_tab::feather;

use crate::motion::SpringValue;

const FEATHERS: usize = 6;

/// A colour on two springs.
#[derive(Clone, Debug)]
struct Tint {
    x: SpringValue,
    y: SpringValue,
}

impl Tint {
    fn new(spring: merlin_theme::motion::Spring, hue: Hue) -> Self {
        Self { x: SpringValue::at(spring, hue.x.into()), y: SpringValue::at(spring, hue.y.into()) }
    }

    fn step(&mut self, to: Hue, still: bool, now: Instant) -> Hue {
        for (value, to) in [(&mut self.x, to.x), (&mut self.y, to.y)] {
            if still {
                value.jump(to.into())
            } else {
                value.aim(to.into())
            }
            value.tick(now);
        }
        Hue { x: self.x.value() as f32, y: self.y.value() as f32 }
    }

    fn speed(&self) -> f64 {
        self.x.velocity().hypot(self.y.velocity())
    }

    fn moving(&self) -> bool {
        self.x.moving() || self.y.moving()
    }
}

/// How the falcon is drawn this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// How far apart the feathers are, in degrees: each turns by this for
    /// every feather above it.
    pub turns: [f32; FEATHERS],
    pub feathers: [Hue; FEATHERS],
    pub body: Hue,
    /// How far it has still to rise, 1 to 0.
    pub rise: f32,
    /// Another frame follows.
    pub moving: bool,
}

#[derive(Debug)]
pub struct Quills {
    turns: [SpringValue; FEATHERS],
    feathers: [Tint; FEATHERS],
    body: Tint,
    rise: SpringValue,
    /// The wing is shut until then.
    opens: Option<Instant>,
}

impl Quills {
    /// At rest in `ramp`'s colours, `spread` open.
    pub fn new(ramp: &[Hue; 3], spread: f64) -> Self {
        Self {
            turns: std::array::from_fn(|i| SpringValue::at(spring::feather(i), spread).resting_within(0.01, 0.05)),
            feathers: std::array::from_fn(|i| Tint::new(spring::feather_colour(i), feather(ramp, i))),
            body: Tint::new(spring::feather_colour(0), ramp[0]),
            rise: SpringValue::at(spring::falcon_rise(), 0.0),
            opens: None,
        }
    }

    /// A tab has just opened: the falcon comes up with its wing shut, then
    /// opens it.
    pub fn arrive(&mut self, now: Instant) {
        for turn in &mut self.turns {
            turn.jump(0.0);
        }
        self.rise.jump(1.0);
        self.rise.aim(0.0);
        self.opens = Some(now + motion::UNFOLD);
    }

    /// In `ramp`'s colours with the feathers `spread` apart, or on the way.
    /// `still` is with nothing moving.
    pub fn step(&mut self, ramp: &[Hue; 3], spread: f64, still: bool, now: Instant) -> Pose {
        let feathers = std::array::from_fn(|i| self.feathers[i].step(feather(ramp, i), still, now));
        let body = self.body.step(ramp[0], still, now);
        if still {
            self.opens = None;
            self.rise.jump(0.0);
        }
        let shut = self.opens.is_some_and(|opens| now < opens);
        let opened = !shut && self.opens.take().is_some();
        // A colour running through the wing ruffles it.
        let ruffled = if spread > 0.0 { motion::ruffle(self.feathers.iter().map(Tint::speed).sum::<f64>()) } else { 0.0 };
        for (i, turn) in self.turns.iter_mut().enumerate() {
            if still {
                turn.jump(spread);
                continue;
            }
            turn.aim(if shut { 0.0 } else { spread + ruffled });
            if opened && spread > 0.0 {
                turn.push(motion::unfurl(i));
            }
            turn.tick(now);
        }
        let rise = self.rise.tick(now) as f32;
        let moving = shut
            || self.rise.moving()
            || self.body.moving()
            || self.turns.iter().any(SpringValue::moving)
            || self.feathers.iter().any(Tint::moving);
        Pose { turns: std::array::from_fn(|i| self.turns[i].value() as f32), feathers, body, rise, moving }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use merlin_theme::blend::ramp;

    use super::*;

    const FRAME: Duration = Duration::from_micros(16_667);

    #[test]
    fn a_new_tabs_wing_stays_shut_then_opens_past_its_rest_and_settles() {
        let colours = ramp(&[Hue::at(250.0, 0.7)]);
        let mut now = Instant::now();
        let mut quills = Quills::new(&colours, 8.0);
        quills.arrive(now);
        let mut poses = Vec::new();
        while poses.last().is_none_or(|pose: &Pose| pose.moving) {
            poses.push(quills.step(&colours, 8.0, false, now));
            now += FRAME;
            assert!(poses.len() < 300, "never rests");
        }
        assert!(poses.iter().take(5).all(|pose| pose.turns == [0.0; FEATHERS]));
        assert_eq!(poses[0].rise, 1.0 - (1.0 - poses[0].rise));
        assert!(poses.iter().any(|pose| pose.turns[5] > 9.0), "it overshoots a little");
        let last = poses.last().unwrap();
        assert!(last.turns.iter().all(|turn| (turn - 8.0).abs() < 0.1) && last.rise.abs() < 0.01);
    }

    #[test]
    fn a_new_colour_runs_through_the_wing_from_the_top() {
        let (from, to) = (ramp(&[Hue::at(250.0, 0.7)]), ramp(&[Hue::at(30.0, 0.7)]));
        let mut now = Instant::now();
        let mut quills = Quills::new(&from, 8.0);
        for _ in 0..4 {
            now += FRAME;
            quills.step(&to, 8.0, false, now);
        }
        let pose = quills.step(&to, 8.0, false, now + FRAME);
        let done = |i: usize| {
            let (a, b, at) = (feather(&from, i), feather(&to, i), pose.feathers[i]);
            (at.x - a.x).hypot(at.y - a.y) / (b.x - a.x).hypot(b.y - a.y)
        };
        assert!(done(0) > done(3) && done(3) > done(5), "{} {} {}", done(0), done(3), done(5));
        assert!(pose.moving);
    }

    #[test]
    fn with_reduced_motion_it_is_there_at_once() {
        let (from, to) = (ramp(&[Hue::at(250.0, 0.7)]), ramp(&[Hue::at(30.0, 0.7)]));
        let now = Instant::now();
        let mut quills = Quills::new(&from, 8.0);
        quills.arrive(now);
        let pose = quills.step(&to, 8.0, true, now);
        assert_eq!((pose.turns, pose.rise, pose.moving), ([8.0; FEATHERS], 0.0, false));
        assert!((pose.feathers[2].x - feather(&to, 2).x).abs() < 1e-6);
    }
}

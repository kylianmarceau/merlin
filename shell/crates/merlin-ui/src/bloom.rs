//! The new tab page's tulip at work: each petal turns about its foot, comes
//! up from behind the field and takes its colour on springs of its own.

use std::time::Instant;

use merlin_theme::blend::Hue;
use merlin_theme::motion::{Spring, new_tab as motion, spring};
use merlin_theme::tokens::new_tab::tulip;

use crate::motion::SpringValue;

const PETALS: usize = 3;

/// A colour on two springs.
#[derive(Clone, Debug)]
struct Tint {
    x: SpringValue,
    y: SpringValue,
}

impl Tint {
    fn new(spring: Spring, hue: Hue) -> Self {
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

/// What the page asks of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wish {
    /// Someone is typing: it shuts, and goes down behind the field.
    pub shut: bool,
    /// Where the pointer is across it, -1 to 1, while it is over it.
    pub pointer: Option<f32>,
}

/// How the tulip is drawn this frame. Petals are in the order they lie over
/// one another: the middle one, the left and the right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// How far each petal is open: 0 is a bud and 1 the logo.
    pub open: [f32; PETALS],
    /// How far each is still behind the field, in the logo's units.
    pub below: [f32; PETALS],
    /// How far the flower leans, in degrees.
    pub lean: f32,
    /// How far it has gone down, 0 to 1.
    pub sunk: f32,
    /// How much of it has come on, from the foot up, 0 to 1.
    pub grown: f32,
    pub hues: [Hue; PETALS],
    /// Another frame follows.
    pub moving: bool,
}

impl Pose {
    /// How far open it is as one number, for the pages with a few pictures
    /// of it.
    pub fn openness(&self) -> f32 {
        self.open.iter().sum::<f32>() / PETALS as f32
    }
}

#[derive(Debug)]
pub struct Bloom {
    open: [SpringValue; PETALS],
    below: [SpringValue; PETALS],
    lean: SpringValue,
    sink: SpringValue,
    grown: SpringValue,
    hues: [Tint; PETALS],
    /// When a new tab's petals come up, and when they open.
    arrival: Option<Arrival>,
}

#[derive(Clone, Copy, Debug)]
struct Arrival {
    since: Instant,
    /// From behind the field, or in place.
    rises: bool,
}

impl Arrival {
    fn opens(self) -> Instant {
        self.since + if self.rises { motion::BLOOM } else { motion::BLOOM_IN_PLACE }
    }
}

impl Bloom {
    /// Open and at rest in `ramp`'s colours.
    pub fn new(ramp: &[Hue; 3]) -> Self {
        let hues = tulip::petals(ramp);
        Self {
            open: std::array::from_fn(|i| SpringValue::at(spring::petal(i), 1.0).resting_within(0.001, 0.01)),
            below: std::array::from_fn(|i| SpringValue::at(spring::petal_rise(i), 0.0).resting_within(0.5, 5.0)),
            lean: SpringValue::at(spring::tulip_lean(), 0.0).resting_within(0.02, 0.2),
            sink: SpringValue::at(spring::tulip_sink(), 0.0).resting_within(0.002, 0.02),
            grown: SpringValue::at(spring::tulip_grow(), 1.0).resting_within(0.004, 0.04),
            hues: std::array::from_fn(|i| Tint::new(spring::petal_colour(i), hues[i])),
            arrival: None,
        }
    }

    /// A tab has just opened: its petals come up shut, one after another
    /// from behind the field if it `rises`, and open.
    pub fn arrive(&mut self, rises: bool, now: Instant) {
        for (open, below) in self.open.iter_mut().zip(&mut self.below) {
            open.jump(0.0);
            below.jump(if rises { motion::HIDDEN } else { 0.0 });
        }
        self.lean.jump(0.0);
        self.sink.jump(0.0);
        self.grown.jump(0.0);
        self.arrival = Some(Arrival { since: now, rises });
    }

    /// In `ramp`'s colours and as `wish` has it, or on the way. `still` is
    /// with nothing moving.
    pub fn step(&mut self, ramp: &[Hue; 3], wish: Wish, still: bool, now: Instant) -> Pose {
        if still {
            self.arrival = None;
        }
        let to = tulip::petals(ramp);
        let hues = std::array::from_fn(|i| self.hues[i].step(to[i], still, now));
        let arrival = self.arrival;
        let shut = wish.shut || arrival.is_some_and(|arrival| now < arrival.opens());
        if !arrival.is_some_and(|arrival| now < arrival.opens()) {
            self.arrival = None;
        }
        // A colour running through the flower ruffles it.
        let ruffled = motion::ruffle(self.hues.iter().map(Tint::speed).sum());
        let open = if shut { 0.0 } else { 1.0 + ruffled + if wish.pointer.is_some() { motion::WELCOME } else { 0.0 } };
        let lean = wish.pointer.filter(|_| !shut).map_or(0.0, |at| f64::from(at.clamp(-1.0, 1.0)) * motion::LEAN);
        let up = |i: usize| arrival.is_none_or(|arrival| !arrival.rises || now >= arrival.since + motion::PETALS[i]);
        let send = |value: &mut SpringValue, to: f64| {
            if still {
                value.jump(to);
            } else {
                value.aim(to);
                value.tick(now);
            }
            value.moving()
        };
        let mut moving = self.arrival.is_some();
        for (i, (petal, below)) in self.open.iter_mut().zip(&mut self.below).enumerate() {
            moving |= send(petal, open);
            moving |= send(below, if up(i) { 0.0 } else { motion::HIDDEN });
        }
        moving |= send(&mut self.lean, lean);
        moving |= send(&mut self.sink, if wish.shut { 1.0 } else { 0.0 });
        moving |= send(&mut self.grown, if self.arrival.is_some() { 0.0 } else { 1.0 });
        moving |= self.hues.iter().any(Tint::moving);
        Pose {
            open: std::array::from_fn(|i| self.open[i].value() as f32),
            below: std::array::from_fn(|i| self.below[i].value() as f32),
            lean: self.lean.value() as f32,
            sunk: self.sink.value() as f32,
            grown: self.grown.value() as f32,
            hues,
            moving,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use merlin_theme::blend::ramp;

    use super::*;

    const FRAME: Duration = Duration::from_micros(16_667);

    fn run(bloom: &mut Bloom, ramp: &[Hue; 3], wish: Wish, now: &mut Instant) -> Vec<Pose> {
        let mut poses = Vec::new();
        while poses.last().is_none_or(|pose: &Pose| pose.moving) {
            poses.push(bloom.step(ramp, wish, false, *now));
            *now += FRAME;
            assert!(poses.len() < 300, "never rests");
        }
        poses
    }

    #[test]
    fn a_new_tabs_petals_come_up_one_after_another_then_open_and_settle() {
        let colours = ramp(&[Hue::at(250.0, 0.7)]);
        let mut now = Instant::now();
        let mut bloom = Bloom::new(&colours);
        bloom.arrive(true, now);
        let poses = run(&mut bloom, &colours, Wish::default(), &mut now);
        assert_eq!(poses[0].below, [motion::HIDDEN as f32; 3]);
        assert!(poses.iter().take(12).all(|pose| pose.open == [0.0; 3]), "shut until they are up");
        let up = |i: usize| poses.iter().position(|pose| pose.below[i] < 260.0).unwrap();
        assert!(up(2) < up(1) && up(1) < up(0), "right, left, middle");
        assert!(poses.iter().any(|pose| pose.open[2] > 1.05), "they open a little past the logo");
        let last = poses.last().unwrap();
        assert!(last.open.iter().all(|open| (open - 1.0).abs() < 0.01) && last.below.iter().all(|below| below.abs() < 1.0));
        assert!(poses.len() < 120, "at rest within two seconds: {}", poses.len());
    }

    #[test]
    fn typing_shuts_it_and_the_pointer_opens_it_wider() {
        let colours = ramp(&[Hue::at(30.0, 0.7)]);
        let mut now = Instant::now();
        let mut bloom = Bloom::new(&colours);
        let typed = *run(&mut bloom, &colours, Wish { shut: true, pointer: Some(1.0) }, &mut now).last().unwrap();
        assert!(typed.openness().abs() < 0.01 && (typed.sunk - 1.0).abs() < 0.01 && typed.lean.abs() < 0.1);
        let met = *run(&mut bloom, &colours, Wish { shut: false, pointer: Some(1.0) }, &mut now).last().unwrap();
        assert!(met.openness() > 1.3 && met.lean > 6.5 && met.sunk < 0.01);
    }

    #[test]
    fn a_new_colour_runs_through_it_from_the_left() {
        let (from, to) = (ramp(&[Hue::at(250.0, 0.7)]), ramp(&[Hue::at(30.0, 0.7)]));
        let mut now = Instant::now();
        let mut bloom = Bloom::new(&from);
        for _ in 0..5 {
            now += FRAME;
            bloom.step(&to, Wish::default(), false, now);
        }
        let pose = bloom.step(&to, Wish::default(), false, now + FRAME);
        let (a, b) = (tulip::petals(&from), tulip::petals(&to));
        let done = |i: usize| (pose.hues[i].x - a[i].x).hypot(pose.hues[i].y - a[i].y) / (b[i].x - a[i].x).hypot(b[i].y - a[i].y);
        assert!(done(1) > done(2) && done(2) > done(0), "{} {} {}", done(1), done(2), done(0));
        assert!(pose.moving);
    }

    #[test]
    fn with_reduced_motion_it_is_there_at_once() {
        let (from, to) = (ramp(&[Hue::at(250.0, 0.7)]), ramp(&[Hue::at(30.0, 0.7)]));
        let now = Instant::now();
        let mut bloom = Bloom::new(&from);
        bloom.arrive(true, now);
        let pose = bloom.step(&to, Wish::default(), true, now);
        assert_eq!((pose.open, pose.below, pose.grown, pose.moving), ([1.0; 3], [0.0; 3], 1.0, false));
        assert!((pose.hues[2].x - tulip::petals(&to)[2].x).abs() < 1e-6);
    }
}

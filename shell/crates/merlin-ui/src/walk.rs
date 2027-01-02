//! Walking into a folder of a list and back out. The folder's name flies
//! from its row to the end of the path above the list, or back into its
//! row, while the rows that were there leave to one side and the new ones
//! come from the other. The new list is there from the first frame.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{AnyElement, Bounds, Pixels, SharedString, canvas, prelude::*};
use merlin_theme::motion::lists::walk as motion;
use merlin_theme::motion::{Curve, curve};
use merlin_theme::tokens::lists as shape;

use crate::motion::SpringValue;
use crate::style::pt;

/// Where things were last drawn in the window, by name.
#[derive(Clone, Debug, Default)]
pub struct Places(Rc<RefCell<HashMap<String, Bounds<Pixels>>>>);

impl Places {
    /// Put in something, to note where it is. It is drawn `off` to the side
    /// of where it belongs for now, which isn't counted.
    pub fn mark(&self, name: impl Into<String>, off: f32) -> AnyElement {
        let (places, name) = (self.0.clone(), name.into());
        canvas(
            move |mut bounds: Bounds<Pixels>, _, _| {
                bounds.origin.x -= pt(off);
                places.borrow_mut().insert(name, bounds);
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }

    pub fn of(&self, name: &str) -> Option<Bounds<Pixels>> {
        self.0.borrow().get(name).copied()
    }

    pub fn forget(&self, name: &str) {
        self.0.borrow_mut().remove(name);
    }
}

/// How far something is to the side, and how strongly it shows.
pub type Slide = (f32, f32);

/// On the way from one folder to another.
#[derive(Clone, Debug)]
pub struct Walk {
    since: Instant,
    /// Into a folder, or back out of one.
    pub into: bool,
    /// The folder's name, and where it was when it was pressed.
    pub name: SharedString,
    pub from: Bounds<Pixels>,
    flight: SpringValue,
}

fn along(since: Duration, after: Duration, of: Duration) -> f64 {
    (since.saturating_sub(after).as_secs_f64() / of.as_secs_f64()).min(1.0)
}

/// Rows past this one set off together.
const LAST: u32 = 24;

impl Walk {
    pub fn new(into: bool, name: impl Into<SharedString>, from: Bounds<Pixels>, now: Instant) -> Self {
        let mut flight = SpringValue::at(motion::flies(), 0.0);
        flight.aim(1.0);
        Self { since: now, into, name: name.into(), from, flight }
    }

    fn since(&self, now: Instant) -> Duration {
        now.saturating_duration_since(self.since)
    }

    fn way(&self) -> f32 {
        if self.into { 1.0 } else { -1.0 }
    }

    /// The rows of the folder that was left, until they have gone.
    pub fn leaving(&self, now: Instant) -> Option<Slide> {
        let since = self.since(now);
        let gone = curve::EXIT.ease(along(since, Duration::ZERO, motion::LEAVES)) as f32;
        (since < motion::LEAVES).then(|| (-shape::WALK_LEAVES * self.way() * gone, 1.0 - gone))
    }

    /// Row `index` of those that show in the folder come to.
    pub fn coming(&self, index: usize, now: Instant) -> Slide {
        let after = motion::AFTER + motion::NEXT * u32::try_from(index).unwrap_or(LAST).min(LAST);
        let here = curve::SLIDE.ease(along(self.since(now), after, motion::COMES)) as f32;
        (shape::WALK_COMES * self.way() * (1.0 - here), here)
    }

    /// How strongly the mark before a name new in the path shows.
    pub fn mark(&self, now: Instant) -> f32 {
        curve::ENTER.ease(along(self.since(now), Duration::ZERO, motion::MARK)) as f32
    }

    /// How strongly the names that are no longer in the path still show.
    pub fn crumbs(&self, now: Instant) -> f32 {
        1.0 - curve::EXIT.ease(along(self.since(now), Duration::ZERO, motion::CRUMB)) as f32
    }

    /// How strongly the row that was come back to is lit.
    pub fn light(&self, now: Instant) -> f32 {
        let since = self.since(now);
        let goes = along(since, motion::LIGHTS + motion::LIT, motion::FADES);
        (curve::ENTER.ease(along(since, Duration::ZERO, motion::LIGHTS)) * (1.0 - Curve::SinInOut.ease(goes))) as f32
    }

    /// Takes the name along to `now`.
    pub fn fly(&mut self, now: Instant) {
        self.flight.tick(now);
    }

    /// Where the name is on its way to `to`: its left edge and its middle.
    pub fn name_at(&self, to: Bounds<Pixels>) -> (f32, f32) {
        let t = self.flight.value() as f32;
        let from = (f32::from(self.from.left()), f32::from(self.from.center().y));
        let to = (f32::from(to.left()), f32::from(to.center().y));
        (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
    }

    /// The name is where it belongs.
    pub fn landed(&self) -> bool {
        !self.flight.moving()
    }

    /// Nothing moves any more, with `rows` of them showing.
    pub fn over(&self, rows: usize, now: Instant) -> bool {
        let last = motion::AFTER + motion::NEXT * u32::try_from(rows).unwrap_or(LAST).min(LAST) + motion::COMES;
        let light = if self.into { Duration::ZERO } else { motion::LIGHTS + motion::LIT + motion::FADES };
        self.landed() && self.since(now) >= last.max(light)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};

    use super::*;

    fn bounds(x: f32, y: f32) -> Bounds<Pixels> {
        Bounds::new(point(pt(x), pt(y)), size(pt(80.0), pt(18.0)))
    }

    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn rows_leave_one_way_and_come_from_the_other() {
        let start = Instant::now();
        let walk = Walk::new(true, "Recipes", bounds(40.0, 200.0), start);
        assert_eq!(walk.leaving(start), Some((0.0, 1.0)));
        assert!(walk.leaving(at(start, 100)).unwrap().0 < 0.0);
        assert_eq!(walk.leaving(at(start, 130)), None);
        assert_eq!(walk.coming(0, at(start, 40)), (34.0, 0.0));
        assert!(walk.coming(0, at(start, 90)).1 > walk.coming(4, at(start, 90)).1);
        assert_eq!(walk.coming(3, at(start, 400)), (0.0, 1.0));
        let back = Walk::new(false, "Recipes", bounds(40.0, 200.0), start);
        assert!(back.leaving(at(start, 100)).unwrap().0 > 0.0 && back.coming(0, start).0 < 0.0);
    }

    #[test]
    fn the_name_lands_where_it_belongs() {
        let start = Instant::now();
        let mut walk = Walk::new(true, "Recipes", bounds(40.0, 200.0), start);
        let to = bounds(120.0, 20.0);
        assert_eq!(walk.name_at(to), (40.0, 209.0));
        for step in 1..=120 {
            walk.fly(at(start, step * 10));
        }
        assert!(walk.landed());
        assert_eq!(walk.name_at(to), (120.0, 29.0));
        assert!(walk.over(8, at(start, 1200)));
    }

    #[test]
    fn the_row_come_back_to_is_lit_for_a_moment() {
        let start = Instant::now();
        let back = Walk::new(false, "Recipes", bounds(0.0, 0.0), start);
        assert_eq!(back.light(start), 0.0);
        assert_eq!(back.light(at(start, 400)), 1.0);
        assert!(back.light(at(start, 740)) < 1.0 && back.light(at(start, 950)) == 0.0);
        assert_eq!((back.crumbs(start), back.crumbs(at(start, 120))), (1.0, 0.0));
    }

    #[test]
    fn a_place_is_where_it_will_be_not_where_it_slides() {
        let places = Places::default();
        assert!(places.of("row").is_none());
        places.0.borrow_mut().insert("row".into(), bounds(1.0, 2.0));
        assert_eq!(places.of("row"), Some(bounds(1.0, 2.0)));
        places.forget("row");
        assert!(places.of("row").is_none());
    }
}

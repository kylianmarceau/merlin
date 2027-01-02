//! Tabs opening and closing across the top. The strip's layout is worked
//! out whole; when a tab comes or goes the strip glides from where
//! everything was to there, so a new tab grows out of the gap it opens and
//! a closed one shrinks away as the others close up. Everything in the
//! strip takes its place from the same glide, so the selected tab, its
//! joined outline and what can be pressed never come apart.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::motion::Tween;
use merlin_protocol::Tab;
use merlin_state::strip_layout::{Slot, StripFrame, StripLayout};
use merlin_theme::motion::{Curve, duration};

/// Where things in the strip are: tabs by ID, group chips by theirs.
#[derive(Clone, Debug, Default, PartialEq)]
struct Places {
    tabs: HashMap<String, Slot>,
    chips: HashMap<String, Slot>,
    end: f32,
    pinned_end: f32,
    /// The New Tab button's.
    plus: f32,
}

impl Places {
    fn of(layout: &StripLayout, plus: f32) -> Self {
        Self {
            tabs: layout.slots.clone(),
            chips: layout.chips.iter().map(|c| (c.group.id.clone(), Slot { x: c.x, width: c.width })).collect(),
            end: layout.end,
            pinned_end: layout.pinned_end,
            plus,
        }
    }

    fn same_tabs(&self, layout: &StripLayout) -> bool {
        self.tabs.len() == layout.slots.len() && layout.slots.keys().all(|id| self.tabs.contains_key(id))
    }
}

/// A tab that has closed, on its way out.
#[derive(Clone, Debug)]
pub struct Closing {
    pub tab: Arc<Tab>,
    pub slot: Slot,
    /// As wide as it was, which its content keeps.
    pub width: f32,
}

/// The strip on its way from one set of tabs to another.
#[derive(Clone, Debug)]
pub struct Glide {
    /// The layout it is going to, with everything where it is now.
    pub layout: StripLayout,
    pub plus: f32,
    /// How far along it is, 0 to 1: how much the new tabs show.
    pub progress: f32,
    /// The tabs that weren't there before.
    pub opening: Vec<String>,
    pub closing: Vec<Closing>,
}

/// How long the strip takes to get there, and how.
pub type Pace = (Duration, Curve);

pub const USUAL: Pace = (duration::BASE, Curve::CubicOut);

#[derive(Debug)]
pub struct StripMotion {
    /// Whose tabs these are: another space's don't glide into them.
    space: Option<String>,
    /// The strip as last drawn; `None` before it has been.
    drawn: Option<Places>,
    from: Places,
    opening: Vec<String>,
    closing: Vec<(Arc<Tab>, Slot)>,
    run: Option<Tween>,
    /// How far the tabs are from where a scrolled lane has been put.
    shift: Option<(f32, Tween)>,
    pace: Pace,
}

impl Default for StripMotion {
    fn default() -> Self {
        Self {
            space: None,
            drawn: None,
            from: Places::default(),
            opening: Vec::new(),
            closing: Vec::new(),
            run: None,
            shift: None,
            pace: USUAL,
        }
    }
}

fn between(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

fn slot_between(from: Slot, to: Slot, t: f32) -> Slot {
    Slot { x: between(from.x, to.x, t), width: between(from.width, to.width, t) }
}

impl StripMotion {
    /// Takes in where the strip goes and says where it is at `now`; `None`
    /// when that is where it goes. Without a pace there is no glide: with
    /// Reduce Motion, and while a drag moves the tabs itself. `before` is the strip
    /// as last measured, for the tabs that have closed since.
    pub fn step(
        &mut self,
        space: Option<&str>,
        layout: &StripLayout,
        plus: f32,
        before: Option<&StripFrame>,
        pace: Option<Pace>,
        now: Instant,
    ) -> Option<Glide> {
        let still = pace.is_none();
        self.pace = pace.unwrap_or(USUAL);
        let changed = self.drawn.as_ref().is_some_and(|drawn| !drawn.same_tabs(layout));
        if still || self.space.as_deref() != space || self.drawn.is_none() {
            self.space = space.map(str::to_owned);
            self.run = None;
            self.shift = None;
        } else if changed && let Some(drawn) = &self.drawn {
            self.leave(drawn.clone(), layout, before);
        }
        let progress = match &mut self.run {
            Some(run) => run.tick(now) as f32,
            None => 1.0,
        };
        if self.run.as_ref().is_none_or(|run| !run.moving()) {
            self.run = None;
            self.closing.clear();
            let places = Places::of(layout, plus);
            if self.drawn.as_ref() != Some(&places) {
                self.drawn = Some(places);
            }
            return None;
        }
        let glide = self.at(layout, plus, progress);
        self.drawn = Some(Places::of(&glide.layout, glide.plus));
        Some(glide)
    }

    /// Sets off from the strip as `drawn` to `layout`.
    fn leave(&mut self, drawn: Places, layout: &StripLayout, before: Option<&StripFrame>) {
        let gone = |id: &String| !layout.slots.contains_key(id);
        let mut closing: Vec<(Arc<Tab>, Slot)> = drawn
            .tabs
            .iter()
            .filter(|(id, _)| gone(id))
            .filter_map(|(id, slot)| Some((before?.tabs.iter().find(|tab| tab.id == *id)?.clone(), *slot)))
            .collect();
        closing.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        // Each new tab starts with no width where the one before it ends.
        let mut cells: Vec<(bool, &String, Slot)> = layout
            .slots
            .iter()
            .map(|(id, slot)| (true, id, *slot))
            .chain(layout.chips.iter().map(|c| (false, &c.group.id, Slot { x: c.x, width: c.width })))
            .collect();
        cells.sort_by(|a, b| a.2.x.total_cmp(&b.2.x));
        let mut from = drawn.clone();
        self.opening.clear();
        let mut previous: Option<(Slot, Slot)> = None;
        for (tab, id, to) in cells {
            let places = if tab { &mut from.tabs } else { &mut from.chips };
            let start = *places.entry(id.clone()).or_insert_with(|| {
                if tab {
                    self.opening.push(id.clone());
                }
                let x = previous.map_or(to.x, |(was, is)| was.x + was.width + (to.x - is.x - is.width));
                Slot { x, width: 0.0 }
            });
            previous = Some((start, to));
        }
        self.from = from;
        self.closing = closing;
        let mut run = Tween::at(0.0);
        run.aim(1.0, self.pace.0, self.pace.1);
        self.run = Some(run);
    }

    fn at(&self, layout: &StripLayout, plus: f32, t: f32) -> Glide {
        let mut now = layout.clone();
        for (id, slot) in &mut now.slots {
            if let Some(from) = self.from.tabs.get(id) {
                *slot = slot_between(*from, *slot, t);
            }
        }
        for chip in &mut now.chips {
            let to = Slot { x: chip.x, width: chip.width };
            let from = self.from.chips.get(&chip.group.id).copied().unwrap_or(to);
            let slot = slot_between(from, to, t);
            // Its wash ends where the last of its tabs does.
            let last = layout.slots.iter().find(|(_, slot)| (slot.x + slot.width - chip.end).abs() < 0.5);
            chip.end = match last.and_then(|(id, _)| now.slots.get(id)) {
                Some(last) => last.x + last.width,
                None => chip.end + slot.x - to.x,
            };
            (chip.x, chip.width) = (slot.x, slot.width);
        }
        now.end = between(self.from.end, layout.end, t);
        now.pinned_end = between(self.from.pinned_end, layout.pinned_end, t);
        let closing = self
            .closing
            .iter()
            .map(|(tab, was)| {
                // It gives way to the tab that lands in its place.
                let next = self
                    .from
                    .tabs
                    .iter()
                    .filter(|(id, slot)| slot.x > was.x && layout.slots.contains_key(*id))
                    .min_by(|a, b| a.1.x.total_cmp(&b.1.x))
                    .and_then(|(id, _)| layout.slots.get(id));
                let to = Slot { x: next.map_or(layout.end, |next| next.x), width: 0.0 };
                Closing { tab: tab.clone(), slot: slot_between(*was, to, t), width: was.width }
            })
            .collect();
        Glide { layout: now, plus: between(self.from.plus, plus, t), progress: t, opening: self.opening.clone(), closing }
    }

    /// The lane has been scrolled from `was` to `is` as a tab opened or
    /// closed: the tabs glide there from where they were.
    pub fn scrolled(&mut self, was: f32, is: f32) {
        if (is - was).abs() < 0.5 {
            return;
        }
        let left = self.shift.as_ref().map_or(0.0, |(by, run)| by * (1.0 - run.value() as f32));
        let by = left + is - was;
        let mut run = Tween::at(0.0);
        run.aim(1.0, self.pace.0, self.pace.1);
        self.shift = Some((by, run));
    }

    /// How far right of their places the tabs are still drawn.
    pub fn shift(&mut self, now: Instant) -> f32 {
        let Some((by, run)) = &mut self.shift else { return 0.0 };
        let left = *by * (1.0 - run.tick(now) as f32);
        if !run.moving() {
            self.shift = None;
        }
        left
    }

    /// Another frame follows.
    pub fn moving(&self) -> bool {
        self.run.is_some() || self.shift.is_some()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const GAP: f32 = 4.0;

    /// Tabs of `width` in a row.
    fn row(ids: &[&str], width: f32) -> StripLayout {
        let slots =
            ids.iter().enumerate().map(|(i, id)| ((*id).to_owned(), Slot { x: i as f32 * (width + GAP), width })).collect();
        StripLayout { slots, end: ids.len() as f32 * (width + GAP) - GAP, ..Default::default() }
    }

    struct Strip(StripMotion, Instant);

    impl Strip {
        fn showing(layout: &StripLayout) -> Self {
            let mut strip = Self(StripMotion::default(), Instant::now());
            assert!(strip.frame(layout).is_none(), "the first tabs are simply there");
            strip
        }

        fn frame(&mut self, layout: &StripLayout) -> Option<Glide> {
            self.after(layout, 8)
        }

        fn after(&mut self, layout: &StripLayout, ms: u64) -> Option<Glide> {
            self.1 += Duration::from_millis(ms);
            self.0.step(Some("home"), layout, layout.end + GAP, None, Some(USUAL), self.1)
        }
    }

    fn slot(glide: &Glide, id: &str) -> Slot {
        glide.layout.slots[id]
    }

    /// No tab lies over the next, and the gaps never grow past their own.
    fn in_order(glide: &Glide) {
        let mut slots: Vec<Slot> = glide.layout.slots.values().copied().collect();
        slots.sort_by(|a, b| a.x.total_cmp(&b.x));
        for pair in slots.windows(2) {
            assert!(pair[1].x - pair[0].x - pair[0].width > -0.01, "{pair:?}");
        }
    }

    #[test]
    fn the_others_slide_over_when_a_tab_closes() {
        let (three, two) = (row(&["a", "b", "c"], 100.0), row(&["a", "c"], 100.0));
        let mut strip = Strip::showing(&three);
        let first = strip.frame(&two).unwrap();
        assert_eq!(slot(&first, "c").x, 208.0, "it starts where it was");
        let mut last = 208.0;
        for _ in 0..18 {
            let Some(glide) = strip.frame(&two) else { break };
            assert!(slot(&glide, "c").x < last);
            assert_eq!(slot(&glide, "a"), two.slots["a"]);
            in_order(&glide);
            last = slot(&glide, "c").x;
        }
        assert!(strip.after(&two, 200).is_none());
        assert!(!strip.0.moving());
    }

    #[test]
    fn a_new_tab_grows_out_of_the_gap_it_opens() {
        let (two, three) = (row(&["a", "c"], 150.0), row(&["a", "b", "c"], 100.0));
        let mut strip = Strip::showing(&two);
        let first = strip.frame(&three).unwrap();
        assert_eq!(first.opening, ["b"]);
        assert_eq!(slot(&first, "b"), Slot { x: 154.0, width: 0.0 });
        let half = strip.after(&three, 40).unwrap();
        assert!(half.progress > 0.0 && half.progress < 1.0);
        assert!(slot(&half, "b").width > 0.0 && slot(&half, "b").width < 100.0);
        assert!(slot(&half, "a").width > 100.0 && slot(&half, "a").width < 150.0);
        in_order(&half);
    }

    #[test]
    fn closing_again_on_the_way_goes_on_from_where_things_are() {
        let (three, two, one) = (row(&["a", "b", "c"], 100.0), row(&["b", "c"], 100.0), row(&["c"], 100.0));
        let mut strip = Strip::showing(&three);
        strip.frame(&two);
        let before = slot(&strip.after(&two, 60).unwrap(), "c").x;
        let after = slot(&strip.frame(&one).unwrap(), "c").x;
        assert_eq!(before, after);
    }

    #[test]
    fn a_resize_moves_the_tabs_with_the_window() {
        let mut strip = Strip::showing(&row(&["a", "b"], 100.0));
        assert!(strip.frame(&row(&["a", "b"], 90.0)).is_none());
    }

    #[test]
    fn another_space_and_reduce_motion_dont_glide() {
        let (here, there) = (row(&["a", "b"], 100.0), row(&["x"], 100.0));
        let mut strip = Strip::showing(&here);
        let now = strip.1;
        assert!(strip.0.step(Some("work"), &there, 0.0, None, Some(USUAL), now).is_none());
        assert!(strip.0.step(Some("work"), &here, 0.0, None, None, now).is_none());
        assert!(!strip.0.moving());
    }

    #[test]
    fn a_scrolled_lane_glides_to_the_tab_it_shows() {
        let mut motion = StripMotion::default();
        let start = Instant::now();
        motion.scrolled(0.0, 120.0);
        assert_eq!(motion.shift(start), 120.0);
        let half = motion.shift(start + Duration::from_millis(60));
        assert!(half > 0.0 && half < 120.0);
        // Scrolled again before it got there.
        motion.scrolled(120.0, 160.0);
        assert!((motion.shift(start + Duration::from_millis(61)) - half - 40.0).abs() < 0.01);
        assert_eq!(motion.shift(start + Duration::from_millis(400)), 0.0);
        assert!(!motion.moving());
    }
}

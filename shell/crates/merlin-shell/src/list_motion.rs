//! The sidebar's list in motion, as in Ardia: rows slide into place as a
//! tab opens or closes, a group's tabs fold up under its name, and the
//! selected tab's highlight glides to the tab picked. The layout is at rest
//! throughout, so what is pressed is always what is coming to rest there.
//! What moves, and from where, is `merlin_state::list_motion`'s to say.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use merlin_state::list_motion::{ListShape, Rest};
use merlin_theme::motion::{Curve, ROW_ARRIVAL, curve, duration};
use merlin_ui::motion::Tween;

/// How a row draws this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowMotion {
    /// How far it is from its place.
    pub shift: f32,
    /// How much of it shows, 0 to 1.
    pub shown: f32,
}

impl RowMotion {
    pub const REST: Self = Self { shift: 0.0, shown: 1.0 };
}

/// The list as it is now.
pub struct ListFacts<'a> {
    pub space: Option<&'a str>,
    pub active: Option<&'a str>,
    pub rows: &'a [Rest<'a>],
    pub height: f32,
    /// How far down it is scrolled.
    pub offset: f32,
    /// The most of it the sidebar can show.
    pub room: f32,
    /// The part of it that is drawn.
    pub band: (f32, f32),
    /// A drag is moving the rows itself.
    pub held: bool,
    /// The highlight glides, rather than jumping to the tab picked.
    pub glide: bool,
    /// How long rows take to slide into place, and how.
    pub pace: (Duration, Curve),
    pub reduce: bool,
}

pub const USUAL: (Duration, Curve) = (duration::BASE, curve::GLIDE);

/// What the list draws this frame, besides its rows at rest.
#[derive(Debug, Default)]
pub struct ListFrame {
    rows: HashMap<String, RowMotion>,
    folds: HashMap<String, f32>,
    /// How much taller (shorter) than its rows the list still looks.
    pub tail: f32,
    /// The highlight on its way: how far down, and how far in.
    pub highlight: Option<(f32, f32)>,
    pub moving: bool,
}

impl ListFrame {
    pub fn row(&self, id: &str) -> RowMotion {
        self.rows.get(id).copied().unwrap_or(RowMotion::REST)
    }

    /// How far open a group is on its way, 0 to 1; `None` at rest.
    pub fn fold(&self, group: &str) -> Option<f32> {
        self.folds.get(group).copied()
    }
}

/// The list's motion, kept by the window.
#[derive(Default)]
pub(crate) struct ListMotion {
    shape: Option<ListShape>,
    space: Option<String>,
    active: Option<String>,
    /// Drawn since the last time it was asked.
    drawn: bool,
    shifts: HashMap<String, Tween>,
    arriving: HashMap<String, Tween>,
    folds: HashMap<String, Tween>,
    tail: Option<Tween>,
    highlight: Option<(Tween, Tween)>,
    /// Scrolling back to the selected tab.
    reveal: Option<Tween>,
}

fn sliding(from: f64, to: f64, length: Duration) -> Tween {
    paced(from, to, (length, curve::GLIDE))
}

fn paced(from: f64, to: f64, (length, curve): (Duration, Curve)) -> Tween {
    let mut tween = Tween::at(from);
    tween.aim(to, length, curve);
    tween
}

impl ListMotion {
    /// Called as the window draws: a list that wasn't drawn last time (the
    /// tabs are hidden) starts afresh, and doesn't replay what it missed.
    pub fn begin(&mut self) {
        if !std::mem::take(&mut self.drawn) {
            *self = Self::default();
        }
    }

    fn shift(&self, id: &str) -> f32 {
        self.shifts.get(id).map_or(0.0, |shift| shift.value() as f32)
    }

    /// Scrolls the list from `offset` to `to`.
    pub fn reveal(&mut self, offset: f32, to: f32) {
        self.reveal = Some(sliding(f64::from(offset), f64::from(to), duration::REVEAL));
    }

    /// The list was scrolled by hand.
    pub fn stop_reveal(&mut self) {
        self.reveal = None;
    }

    /// Where a list on its way back to the selected tab is scrolled to now.
    pub fn revealed(&mut self, now: Instant, reduce: bool) -> Option<f32> {
        let reveal = self.reveal.as_mut()?;
        let at = if reduce { reveal.target() } else { reveal.tick(now) };
        if reduce || !reveal.moving() {
            self.reveal = None;
        }
        Some(at as f32)
    }

    /// Takes in the list as it is, and says how it draws at `now`.
    pub fn step(&mut self, facts: &ListFacts<'_>, now: Instant) -> ListFrame {
        self.drawn = true;
        let last = self.shape.take().filter(|_| !facts.reduce && self.space.as_deref() == facts.space);
        let same = last.as_ref().is_some_and(|last| last.holds(facts.rows));
        match last {
            Some(mut last) => {
                last.offset = facts.offset;
                self.follow(&last, same, facts);
                self.shape = Some(if same { last } else { ListShape::new(facts.rows, facts.height, facts.offset) });
            }
            None => {
                *self = Self { drawn: true, reveal: self.reveal.take(), ..Self::default() };
                self.space = facts.space.map(str::to_owned);
                self.shape = Some(ListShape::new(facts.rows, facts.height, facts.offset));
            }
        }
        if self.active.as_deref() != facts.active {
            self.active = facts.active.map(str::to_owned);
        }
        for header in facts.rows.iter().filter(|row| row.header) {
            let open = if header.open { 1.0 } else { 0.0 };
            match self.folds.get_mut(header.id) {
                Some(fold) => fold.aim(open, duration::BASE, curve::GLIDE),
                None => {
                    self.folds.insert(header.id.to_owned(), Tween::at(open));
                }
            }
        }
        self.draw(now)
    }

    /// Sends what differs from `last` on its way.
    fn follow(&mut self, last: &ListShape, same: bool, facts: &ListFacts<'_>) {
        // Where the highlight is drawn now, before anything moves.
        let gliding = self.highlight.as_ref().map(|(y, inset)| (y.value() as f32, inset.value() as f32));
        let lit = gliding.or_else(|| {
            let active = self.active.as_deref()?;
            last.place(active).map(|(y, inset)| (y + self.shift(active), inset))
        });
        let mut scrolled = 0.0;
        if !same && facts.held {
            // The rows are where the drag put them.
            self.shifts.clear();
            self.arriving.clear();
            self.tail = None;
        } else if !same {
            let moves = last.moves(facts.rows, facts.height, facts.room, facts.band, |id| self.shift(id));
            scrolled = moves.scrolled;
            let tall = |height: f32| height.min(facts.room);
            let tail = tall(last.height) + self.tail.as_ref().map_or(0.0, |tail| tail.value() as f32) - tall(facts.height);
            self.tail = (tail != 0.0).then(|| paced(f64::from(tail), 0.0, facts.pace));
            self.shifts = moves.shifts.into_iter().map(|(id, from)| (id, paced(f64::from(from), 0.0, facts.pace))).collect();
            self.arriving.retain(|id, _| facts.rows.iter().any(|row| row.id == id));
            for id in moves.arrived {
                self.shifts.insert(id.clone(), sliding(ROW_ARRIVAL, 0.0, duration::BASE));
                self.arriving.insert(id, sliding(0.0, 1.0, duration::BASE));
            }
            self.folds.retain(|id, _| facts.rows.iter().any(|row| row.header && row.id == id));
        }
        if self.active.as_deref() == facts.active && (gliding.is_none() || same) && !facts.held {
            return;
        }
        let to = facts.active.and_then(|id| facts.rows.iter().find(|row| !row.header && row.id == id));
        self.highlight = match (lit, to) {
            (Some((y, inset)), Some(to)) if facts.glide && !facts.held => Some((
                sliding(f64::from(y + scrolled), f64::from(to.y), duration::BASE),
                sliding(f64::from(inset), f64::from(to.inset), duration::BASE),
            )),
            _ => None,
        };
    }

    fn draw(&mut self, now: Instant) -> ListFrame {
        let mut frame = ListFrame::default();
        for (id, shift) in &mut self.shifts {
            frame.rows.insert(id.clone(), RowMotion { shift: shift.tick(now) as f32, ..RowMotion::REST });
        }
        for (id, shown) in &mut self.arriving {
            frame.rows.entry(id.clone()).or_insert(RowMotion::REST).shown = shown.tick(now) as f32;
        }
        self.shifts.retain(|_, shift| shift.moving());
        self.arriving.retain(|_, shown| shown.moving());
        for (id, fold) in &mut self.folds {
            if fold.moving() {
                let at = fold.tick(now);
                if fold.moving() {
                    frame.folds.insert(id.clone(), at as f32);
                }
            }
        }
        if let Some(tail) = &mut self.tail {
            frame.tail = tail.tick(now) as f32;
        }
        self.tail.take_if(|tail| !tail.moving());
        if let Some((y, inset)) = &mut self.highlight {
            let at = (y.tick(now) as f32, inset.tick(now) as f32);
            // The row it lands on may still be sliding under it.
            let landing = self.active.as_deref().is_some_and(|id| self.shifts.contains_key(id));
            if y.moving() || inset.moving() || landing {
                frame.highlight = Some(at);
            } else {
                self.highlight = None;
            }
        }
        frame.moving = !self.shifts.is_empty()
            || !self.arriving.is_empty()
            || !frame.folds.is_empty()
            || self.tail.is_some()
            || self.highlight.is_some()
            || self.reveal.is_some();
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 40.0;

    fn rows<'a>(ids: &[&'a str]) -> Vec<Rest<'a>> {
        ids.iter()
            .enumerate()
            .map(|(i, id)| Rest { id, y: i as f32 * STEP, inset: 0.0, group: None, header: false, open: false })
            .collect()
    }

    fn facts<'a>(rows: &'a [Rest<'a>], active: &'a str) -> ListFacts<'a> {
        ListFacts {
            space: None,
            active: Some(active),
            rows,
            height: rows.len() as f32 * STEP - 4.0,
            offset: 0.0,
            room: 400.0,
            band: (-400.0, 800.0),
            held: false,
            glide: true,
            pace: USUAL,
            reduce: false,
        }
    }

    #[test]
    fn the_rows_under_a_closed_tab_slide_up_in_150_ms_and_the_list_shrinks_with_them() {
        let (before, after) = (rows(&["a", "b", "c"]), rows(&["a", "c"]));
        let (mut list, t0) = (ListMotion::default(), Instant::now());
        assert!(!list.step(&facts(&before, "a"), t0).moving, "a list just shown is at rest");
        let frame = list.step(&facts(&after, "a"), t0);
        assert_eq!((frame.row("c").shift, frame.row("a"), frame.tail), (STEP, RowMotion::REST, STEP));
        let frame = list.step(&facts(&after, "a"), t0 + duration::BASE / 2);
        assert!(frame.moving && frame.row("c").shift > 0.0 && frame.row("c").shift < STEP);
        assert_eq!(frame.row("c").shift, frame.tail);
        let frame = list.step(&facts(&after, "a"), t0 + duration::BASE);
        assert!(!frame.moving);
        assert_eq!((frame.row("c").shift, frame.tail), (0.0, 0.0));
    }

    #[test]
    fn a_new_tab_fades_in_while_new_tab_makes_room() {
        let (before, after) = (rows(&["a"]), rows(&["a", "b"]));
        let (mut list, t0) = (ListMotion::default(), Instant::now());
        list.step(&facts(&before, "a"), t0);
        let frame = list.step(&facts(&after, "a"), t0);
        assert_eq!(frame.row("b"), RowMotion { shift: ROW_ARRIVAL as f32, shown: 0.0 });
        assert_eq!(frame.tail, -STEP);
        assert_eq!(list.step(&facts(&after, "a"), t0 + duration::BASE).row("b"), RowMotion::REST);
    }

    #[test]
    fn the_highlight_glides_from_the_old_tab_even_one_just_closed() {
        let (before, after) = (rows(&["a", "b", "c"]), rows(&["b", "c"]));
        let (mut list, t0) = (ListMotion::default(), Instant::now());
        list.step(&facts(&before, "a"), t0);
        assert_eq!(list.step(&facts(&before, "c"), t0).highlight, Some((0.0, 0.0)));
        // Picked again on its way: it turns round from where it is.
        let half = t0 + duration::BASE / 2;
        let at = list.step(&facts(&before, "c"), half).highlight.expect("still on its way").0;
        assert_eq!(list.step(&facts(&before, "a"), half).highlight, Some((at, 0.0)));
        assert_eq!(list.step(&facts(&before, "a"), half + duration::BASE).highlight, None);
        // The tab after a closed one takes its place: the highlight stays there.
        let frame = list.step(&facts(&after, "b"), half + duration::BASE);
        assert_eq!((frame.highlight, frame.row("b").shift), (Some((0.0, 0.0)), STEP));
        // Turned off, it jumps.
        let still = ListFacts { glide: false, ..facts(&after, "c") };
        assert_eq!(list.step(&still, half + duration::BASE).highlight, None);
    }

    #[test]
    fn a_drag_another_space_and_reduced_motion_move_nothing() {
        let (before, after) = (rows(&["a", "b"]), rows(&["b", "a"]));
        let t0 = Instant::now();
        for change in [
            |f: &mut ListFacts<'_>| f.held = true,
            |f: &mut ListFacts<'_>| f.space = Some("desk"),
            |f: &mut ListFacts<'_>| f.reduce = true,
        ] {
            let mut list = ListMotion::default();
            list.step(&facts(&before, "a"), t0);
            let mut now = facts(&after, "b");
            change(&mut now);
            let frame = list.step(&now, t0);
            assert!(!frame.moving);
            assert_eq!((frame.row("a"), frame.highlight), (RowMotion::REST, None));
        }
        // Hidden for a while, it doesn't replay what it missed.
        let mut list = ListMotion::default();
        list.step(&facts(&before, "a"), t0);
        list.begin();
        list.begin();
        assert!(!list.step(&facts(&after, "a"), t0).moving);
    }

    #[test]
    fn a_group_folds_from_where_it_is() {
        let header = |open| [Rest { id: "g", y: 0.0, inset: 0.0, group: None, header: true, open }];
        let (open, shut) = (header(true), header(false));
        let (mut list, t0) = (ListMotion::default(), Instant::now());
        assert_eq!(list.step(&facts(&open, "a"), t0).fold("g"), None);
        assert_eq!(list.step(&facts(&shut, "a"), t0).fold("g"), Some(1.0));
        let half = list.step(&facts(&shut, "a"), t0 + duration::BASE / 2).fold("g").expect("still folding");
        assert!(half > 0.0 && half < 1.0);
        assert_eq!(list.step(&facts(&open, "a"), t0 + duration::BASE / 2).fold("g"), Some(half));
        assert_eq!(list.step(&facts(&open, "a"), t0 + duration::BASE * 2).fold("g"), None);
    }
}

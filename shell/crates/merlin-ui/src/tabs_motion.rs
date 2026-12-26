//! The sidebar or the top tabs hiding, coming out of the window's edge and
//! being kept open. Two values run it: how far the tabs are docked in the
//! window, and how far they are out of its edge. Where that puts them is
//! `merlin_state::edge_tabs`'s to say.

use std::time::Instant;

use crate::motion::{SpringValue, Tween};
use merlin_theme::motion::{Curve, duration, spring};

/// What the window wants of its tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabsFacts {
    /// Along the top, rather than in the sidebar.
    pub top: bool,
    pub hidden: bool,
    /// The pointer brought them out of the edge.
    pub peeking: bool,
    pub reduce: bool,
}

/// How far the tabs have come this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TabsFrame {
    /// 0 hidden to 1 docked in the window.
    pub docked: f64,
    /// 0 in to 1 out of the edge.
    pub out: f64,
    /// They move with the edge they came out of. Otherwise they lie still
    /// and the page slides over them or off them.
    pub edge: bool,
    /// Another frame follows.
    pub moving: bool,
}

impl TabsFrame {
    /// Some of the tabs show.
    pub fn shown(&self) -> bool {
        self.docked > 0.0 || self.out > 0.0
    }

    /// The page is on its way between its two sizes.
    pub fn gliding(&self) -> bool {
        self.docked > 0.0 && self.docked < 1.0
    }
}

#[derive(Debug, Default)]
pub struct TabsMotion(Option<State>);

#[derive(Debug)]
struct State {
    top: bool,
    hidden: bool,
    docked: SpringValue,
    out: Tween,
    /// Hidden again while the page was still making room for tabs kept from
    /// the edge: they leave by the edge, and stay out of sight from there.
    fled: bool,
}

impl State {
    fn at_rest(facts: TabsFacts) -> Self {
        let docked = if facts.hidden { 0.0 } else { 1.0 };
        let out = if facts.hidden && facts.peeking { 1.0 } else { 0.0 };
        let spring = if facts.top { spring::dock_strip() } else { spring::dock_sidebar() };
        // The last fifth of a point isn't worth another half dozen frames.
        let docked = SpringValue::at(spring, docked).resting_within(0.001, 0.05);
        Self { top: facts.top, hidden: facts.hidden, docked, out: Tween::at(out), fled: false }
    }
}

impl TabsMotion {
    /// The window shows no tabs of its own for now (a page's full screen):
    /// they are back at rest when it does.
    pub fn forget(&mut self) {
        self.0 = None;
    }

    /// Takes in what the window wants, and says how far things are at `now`.
    pub fn step(&mut self, facts: TabsFacts, now: Instant) -> TabsFrame {
        if facts.reduce || self.0.as_ref().is_none_or(|state| state.top != facts.top) {
            self.0 = Some(State::at_rest(facts));
        }
        let State { hidden, docked, out, fled, .. } = self.0.get_or_insert_with(|| State::at_rest(facts));
        if *hidden != facts.hidden {
            *hidden = facts.hidden;
            *fled = facts.hidden && out.value() > 0.0;
        }
        docked.aim(if facts.hidden { 0.0 } else { 1.0 });
        let at = docked.tick(now).clamp(0.0, 1.0);
        let peek = if !facts.hidden {
            // Kept open from the edge, they stay out while the page makes room.
            out.value() > 0.0
        } else if out.value() > 0.0 {
            facts.peeking
        } else {
            // Still being covered by the page: they come out once they are.
            facts.peeking && !docked.moving()
        };
        out.aim(if peek { 1.0 } else { 0.0 }, duration::BASE, Curve::CubicOut);
        out.tick(now);
        if !facts.hidden && !docked.moving() {
            *out = Tween::at(0.0);
        }
        *fled &= docked.moving();
        TabsFrame { docked: at, out: out.value(), edge: out.value() > 0.0 || *fled, moving: docked.moving() || out.moving() }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const DOCKED: TabsFacts = TabsFacts { top: false, hidden: false, peeking: false, reduce: false };
    const HIDDEN: TabsFacts = TabsFacts { hidden: true, ..DOCKED };
    const PEEKING: TabsFacts = TabsFacts { peeking: true, ..HIDDEN };

    fn at_rest(docked: f64, out: f64) -> TabsFrame {
        TabsFrame { docked, out, edge: out > 0.0, moving: false }
    }

    struct Clock(TabsMotion, Instant);

    impl Clock {
        fn new() -> Self {
            Self(TabsMotion::default(), Instant::now())
        }

        fn frame(&mut self, facts: TabsFacts) -> TabsFrame {
            self.1 += Duration::from_micros(16_667);
            self.0.step(facts, self.1)
        }

        /// Every frame until it rests, the last one at rest.
        fn run(&mut self, facts: TabsFacts) -> Vec<TabsFrame> {
            let mut frames = Vec::new();
            for _ in 0..200 {
                frames.push(self.frame(facts));
                if !frames.last().unwrap().moving {
                    return frames;
                }
            }
            panic!("never rests");
        }
    }

    #[test]
    fn a_window_opens_at_rest_and_so_does_another_layout() {
        for (facts, docked, out) in [(DOCKED, 1.0, 0.0), (HIDDEN, 0.0, 0.0), (PEEKING, 0.0, 1.0)] {
            assert_eq!(Clock::new().frame(facts), at_rest(docked, out));
        }
        let mut clock = Clock::new();
        clock.frame(DOCKED);
        assert_eq!(clock.frame(TabsFacts { top: true, ..HIDDEN }), TabsFrame::default());
    }

    #[test]
    fn they_come_out_and_go_back_in_without_overshooting() {
        let mut clock = Clock::new();
        clock.frame(HIDDEN);
        let out = clock.run(PEEKING);
        assert!(out.windows(2).all(|pair| pair[0].out <= pair[1].out));
        assert_eq!(out.last(), Some(&at_rest(0.0, 1.0)));
        // 150 ms, and the frame that starts it.
        assert!((9..=11).contains(&out.len()), "{} frames", out.len());
        let back = clock.run(HIDDEN);
        assert!(back.windows(2).all(|pair| pair[0].out >= pair[1].out));
        assert_eq!(back.last(), Some(&TabsFrame::default()));
    }

    #[test]
    fn kept_open_they_stay_out_until_the_page_has_made_room() {
        let mut clock = Clock::new();
        clock.frame(HIDDEN);
        clock.run(PEEKING);
        let kept = clock.run(DOCKED);
        let (last, moving) = kept.split_last().unwrap();
        assert!(moving.iter().all(|frame| frame.out == 1.0));
        assert!(kept.windows(2).all(|pair| pair[0].docked <= pair[1].docked));
        assert_eq!(*last, at_rest(1.0, 0.0));
    }

    #[test]
    fn shown_again_before_they_are_hidden_they_turn_back_from_there() {
        let mut clock = Clock::new();
        clock.frame(DOCKED);
        let mut at = 1.0;
        while at > 0.4 {
            at = clock.frame(HIDDEN).docked;
        }
        let back = clock.run(DOCKED);
        // It keeps its speed for a moment, then comes back; nothing jumps.
        assert!((back[0].docked - at).abs() < 0.25);
        assert_eq!(back.last().unwrap().docked, 1.0);
        assert!(back.iter().all(|frame| frame.out == 0.0));
    }

    #[test]
    fn the_edge_waits_for_the_page_to_cover_them() {
        let mut clock = Clock::new();
        clock.frame(DOCKED);
        clock.frame(HIDDEN);
        for frame in clock.run(PEEKING) {
            assert!(frame.docked == 0.0 || frame.out == 0.0, "{frame:?}");
        }
        assert_eq!(clock.frame(PEEKING).out, 1.0);
    }

    #[test]
    fn with_reduced_motion_everything_lands_at_once() {
        let still = |facts| TabsFacts { reduce: true, ..facts };
        let mut clock = Clock::new();
        clock.frame(still(DOCKED));
        assert_eq!(clock.frame(still(HIDDEN)), at_rest(0.0, 0.0));
        assert_eq!(clock.frame(still(PEEKING)), at_rest(0.0, 1.0));
        assert_eq!(clock.frame(still(DOCKED)), at_rest(1.0, 0.0));
    }

    #[test]
    fn hidden_before_they_were_kept_they_leave_by_the_edge_and_stay_away() {
        let mut clock = Clock::new();
        clock.frame(HIDDEN);
        clock.run(PEEKING);
        while clock.frame(DOCKED).docked < 0.9 {}
        let away = clock.run(HIDDEN);
        assert!(away.windows(2).all(|pair| pair[0].out >= pair[1].out));
        // Out of sight before the page is back: still the edge's, not in place under it.
        assert!(away.iter().any(|frame| frame.out == 0.0 && frame.docked > 0.0));
        assert!(away.iter().all(|frame| frame.edge || frame.docked == 0.0));
        assert_eq!(away.last(), Some(&at_rest(0.0, 0.0)));
    }
}

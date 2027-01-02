//! What a small pill of buttons says beside them for a moment: the pill
//! widens to the left to fit the words, and folds back to its buttons. What
//! it says next takes the place of what it said.

use std::time::{Duration, Instant};

use gpui::{AnyElement, App, ElementId, Window, div, prelude::*};
use merlin_theme::motion::telling::aside;
use merlin_theme::motion::{Spring, curve};

use crate::glide::natural_width;
use crate::leaving::Ghost;
use crate::motion::SpringValue;
use crate::style::pt;

fn share(since: Duration, of: Duration) -> f64 {
    (since.as_secs_f64() / of.as_secs_f64()).clamp(0.0, 1.0)
}

/// How one set of words gives way to the next, and how the place they are in
/// fits itself to them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Manner {
    /// How long words take to go when others come, and when none do.
    pub leaves: Duration,
    pub fades: Duration,
    /// The new ones start after a while, from so far to the side.
    pub after: Duration,
    pub arrives: Duration,
    pub from: f64,
    pub widens: fn() -> Spring,
    pub folds: fn() -> Spring,
}

const ASIDE: Manner = Manner {
    leaves: aside::LEAVES,
    fades: aside::FADES,
    after: aside::AFTER,
    arrives: aside::ARRIVES,
    from: aside::FROM,
    widens: aside::widens,
    folds: aside::folds,
};

/// Words on their way out: how strong they were, since when, and how long
/// it takes them.
#[derive(Clone, Debug)]
struct Going<T> {
    key: u64,
    says: T,
    strength: f64,
    since: Instant,
    over: Duration,
}

#[derive(Debug)]
pub(crate) struct Saying<T> {
    manner: Manner,
    now: Option<(u64, T)>,
    since: Instant,
    going: Vec<Going<T>>,
    width: SpringValue,
}

/// One set of words as it stands in a frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Face<T> {
    pub key: u64,
    pub says: T,
    pub strength: f32,
    pub shift: f32,
    pub going: bool,
}

impl<T: Clone + PartialEq> Saying<T> {
    pub fn new(manner: Manner, now: Instant) -> Self {
        let width = SpringValue::at((manner.widens)(), 0.0).resting_within(0.1, 1.0);
        Self { manner, now: None, since: now, going: Vec::new(), width }
    }

    /// Says `says` as if it had for long, `wide` points wide.
    pub fn open(&mut self, says: (u64, T), wide: f32, now: Instant) {
        self.now = Some(says);
        self.going.clear();
        self.since = now.checked_sub(self.manner.after + self.manner.arrives).unwrap_or(now);
        self.width.jump(f64::from(wide));
    }

    fn arrived(&self, reduce: bool, now: Instant) -> f64 {
        let since = now.saturating_duration_since(self.since);
        let after = if reduce { Duration::ZERO } else { self.manner.after };
        curve::SLIDE.ease(share(since.saturating_sub(after), self.manner.arrives))
    }

    /// Takes in what it says now.
    pub fn say(&mut self, says: Option<(u64, T)>, reduce: bool, now: Instant) {
        let same = self.now.as_ref().map(|(key, _)| *key) == says.as_ref().map(|(key, _)| *key);
        if !same {
            let strength = self.arrived(reduce, now);
            if let Some((key, was)) = self.now.take() {
                let over = if says.is_some() { self.manner.leaves } else { self.manner.fades };
                self.going.push(Going { key, says: was, strength, since: now, over });
            }
            self.since = now;
        }
        self.now = says;
    }

    /// Everything said in this frame, the oldest first.
    pub fn faces(&mut self, reduce: bool, now: Instant) -> Vec<Face<T>> {
        self.going.retain(|going| now.saturating_duration_since(going.since) < going.over);
        let mut faces: Vec<Face<T>> = self
            .going
            .iter()
            .map(|going| {
                let left = 1.0 - curve::EXIT.ease(share(now.saturating_duration_since(going.since), going.over));
                Face {
                    key: going.key,
                    says: going.says.clone(),
                    strength: (going.strength * left) as f32,
                    shift: 0.0,
                    going: true,
                }
            })
            .collect();
        if let Some((key, says)) = self.now.clone() {
            let here = self.arrived(reduce, now);
            let shift = if reduce { 0.0 } else { self.manner.from * (1.0 - here) };
            faces.push(Face { key, says, strength: here as f32, shift: shift as f32, going: false });
        }
        faces
    }

    /// The width it has in this frame when what it says takes `wanted`.
    pub fn widen(&mut self, wanted: f32, reduce: bool, now: Instant) -> f32 {
        let how = if self.now.is_some() { (self.manner.widens)() } else { (self.manner.folds)() };
        if reduce {
            self.width.jump(f64::from(wanted));
        } else {
            self.width.aim_on(how, f64::from(wanted));
        }
        (self.width.tick(now) as f32).max(0.0)
    }

    pub fn moving(&self, reduce: bool, now: Instant) -> bool {
        !self.going.is_empty() || self.width.moving() || (self.now.is_some() && self.arrived(reduce, now) < 1.0)
    }
}

/// What a pill says in this frame.
pub struct Aside {
    /// How wide the words are, which its row makes room for.
    pub width: f32,
    /// Goes before the pill's buttons, as tall as they are.
    pub words: Option<AnyElement>,
}

impl std::fmt::Debug for Aside {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Aside").field("width", &self.width).finish_non_exhaustive()
    }
}

/// What the pill under `id` says, `says`, with a number that tells one
/// telling from the next. `draw` draws it, `tall` high; its words may change
/// while it is told.
pub fn use_aside<T: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    says: Option<(u64, T)>,
    tall: f32,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
    draw: impl Fn(&T, u64, &mut Window, &mut App) -> AnyElement,
) -> Aside {
    let now = Instant::now();
    let state = window.use_keyed_state(id, cx, |_, _| Saying::new(ASIDE, now));
    let faces = state.update(cx, |saying, _| {
        saying.say(says, reduce, now);
        saying.faces(reduce, now)
    });
    let face = |says: &T, key: u64, window: &mut Window, cx: &mut App| {
        div().h(pt(tall)).flex().flex_row().items_center().flex_none().child(draw(says, key, window, cx))
    };
    let wanted = match faces.last() {
        Some(last) if !last.going => window.with_element_namespace("aside-measure", |window| {
            let words = face(&last.says, last.key, window, cx);
            natural_width(div().flex().child(words), window, cx)
        }),
        _ => 0.0,
    };
    let (width, moving) = state.update(cx, |saying, _| (saying.widen(wanted, reduce, now), saying.moving(reduce, now)));
    if moving {
        window.request_animation_frame();
    }
    if faces.is_empty() && width <= 0.0 {
        return Aside { width: 0.0, words: None };
    }
    let words = div().relative().flex_none().w(pt(width)).h(pt(tall)).overflow_hidden().children(
        faces
            .into_iter()
            .map(|seen| {
                let words = face(&seen.says, seen.key, window, cx);
                let place = div().absolute().top_0().right(pt(-seen.shift)).opacity(seen.strength).child(words);
                Ghost::new(seen.going, place).into_any_element()
            })
            .collect::<Vec<_>>(),
    );
    Aside { width, words: Some(words.into_any_element()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_micros(16_667);

    /// Widths it has on the way to `wanted`, and how long it took.
    fn run(saying: &mut Saying<&'static str>, wanted: f32, from: Instant) -> (Vec<f32>, Instant) {
        let (mut widths, mut now) = (Vec::new(), from);
        for _ in 0..200 {
            now += FRAME;
            saying.faces(false, now);
            widths.push(saying.widen(wanted, false, now));
            if !saying.moving(false, now) {
                break;
            }
        }
        (widths, now)
    }

    #[test]
    fn it_widens_past_its_words_and_folds_without_going_under() {
        let start = Instant::now();
        let mut saying = Saying::new(ASIDE, start);
        saying.say(Some((1, "map.pdf")), false, start);
        let (widths, now) = run(&mut saying, 180.0, start);
        assert!(widths.iter().any(|width| *width > 180.5), "it goes a little past them");
        assert!((widths.last().unwrap() - 180.0).abs() < 0.2);
        saying.say(None, false, now);
        let (widths, now) = run(&mut saying, 0.0, now);
        assert!(widths.iter().all(|width| *width >= 0.0));
        assert!(saying.faces(false, now).is_empty() && *widths.last().unwrap() < 0.2);
    }

    #[test]
    fn what_it_says_next_follows_what_it_said() {
        let start = Instant::now();
        let mut saying = Saying::new(ASIDE, start);
        saying.say(Some((1, "24%")), false, start);
        let later = start + Duration::from_millis(900);
        saying.say(Some((1, "38%")), false, later);
        assert_eq!(saying.faces(false, later).len(), 1, "the same telling with other words");
        saying.say(Some((2, "Open")), false, later);
        let faces = saying.faces(false, later + Duration::from_millis(40));
        assert_eq!((faces.len(), faces[0].says, faces[0].going), (2, "38%", true));
        assert!(faces[0].strength > 0.5 && faces[1].strength == 0.0 && faces[1].shift > 9.0);
        let faces = saying.faces(false, later + Duration::from_millis(300));
        assert_eq!(faces, vec![Face { key: 2, says: "Open", strength: 1.0, shift: 0.0, going: false }]);
    }

    #[test]
    fn with_reduced_motion_it_only_fades() {
        let start = Instant::now();
        let mut saying = Saying::new(ASIDE, start);
        saying.say(Some((1, "map.pdf")), true, start);
        assert_eq!(saying.widen(180.0, true, start), 180.0);
        let faces = saying.faces(true, start + Duration::from_millis(50));
        assert!(faces[0].shift == 0.0 && faces[0].strength > 0.0);
    }
}

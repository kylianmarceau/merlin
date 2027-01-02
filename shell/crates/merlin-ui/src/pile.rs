//! Things that pile up in one place, the newest in front. Those behind stand
//! a little higher and smaller, and only their edges show; opened, they fan
//! out upwards and each can be read.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::time::Instant;

use gpui::{App, ElementId, IntoElement, PathBuilder, Window, canvas, point, prelude::*};
use merlin_theme::motion::telling::notes as motion;
use merlin_theme::tokens::{geometry, telling as shape};
use merlin_theme::{Role, Theme};

use crate::feedback::arc;
use crate::motion::SpringValue;
use crate::style::{color, pt};

/// How one of them lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lay {
    /// How far above the place of the one in front; below it while it comes.
    pub up: f32,
    pub scale: f32,
    pub shown: f32,
    /// How strongly what it says shows: only the front one's can be read
    /// until they are fanned out.
    pub words: f32,
    /// It has been let go, and is on its way out.
    pub leaving: bool,
}

#[derive(Debug)]
struct Piece<T> {
    key: u64,
    thing: T,
    up: SpringValue,
    scale: SpringValue,
    shown: SpringValue,
    words: SpringValue,
    left: Option<Instant>,
}

/// The pile between frames, the newest first.
#[derive(Debug)]
pub struct Pile<T> {
    pieces: Vec<Piece<T>>,
}

impl<T> Default for Pile<T> {
    fn default() -> Self {
        Self { pieces: Vec::new() }
    }
}

impl<T: Clone> Pile<T> {
    /// Brings the pile to `things`, the newest first; `undone` names one that
    /// was taken back rather than let go. Returns whether anything moves.
    fn show(&mut self, things: &[(u64, T)], undone: Option<u64>, open: bool, reduce: bool, now: Instant) -> bool {
        for piece in self.pieces.iter_mut().filter(|piece| piece.left.is_none()) {
            if things.iter().all(|(key, _)| *key != piece.key) {
                let back = undone == Some(piece.key);
                let falls = if back { 0.0 } else { motion::FALLS };
                piece.left = Some(now);
                piece.up.aim_on(motion::falls(), piece.up.value() - falls);
                piece.scale.aim_on(motion::shrinks(), if back { motion::UNDONE } else { motion::GONE });
                piece.shown.aim_on(merlin_theme::motion::spring::leave(), 0.0);
            }
        }
        for (index, (key, thing)) in things.iter().enumerate() {
            match self.pieces.iter_mut().find(|piece| piece.key == *key && piece.left.is_none()) {
                Some(piece) => piece.thing = thing.clone(),
                None => {
                    // In front of whatever is older than it.
                    let older = things[index + 1..].iter().map(|(key, _)| *key);
                    let at = older.filter_map(|key| self.pieces.iter().position(|piece| piece.key == key)).min();
                    let piece = Piece {
                        key: *key,
                        thing: thing.clone(),
                        up: SpringValue::at(motion::place(), -motion::RISES),
                        scale: SpringValue::at(motion::size(), motion::FROM),
                        shown: SpringValue::at(motion::fade(), 0.0),
                        words: SpringValue::at(motion::fade(), 1.0),
                        left: None,
                    };
                    let front = self.pieces.iter().position(|piece| piece.left.is_none()).unwrap_or(self.pieces.len());
                    self.pieces.insert(at.unwrap_or(if index == 0 { front } else { self.pieces.len() }), piece);
                }
            }
        }
        let seen = if open { shape::NOTES_FANNED } else { shape::NOTES_SEEN };
        let step = f64::from(if open { geometry::NOTE + shape::NOTE_GAP } else { shape::NOTE_BEHIND });
        for (index, piece) in self.pieces.iter_mut().filter(|piece| piece.left.is_none()).enumerate() {
            let back = index as f64;
            piece.up.aim(back * step);
            piece.scale.aim(if open { 1.0 } else { 1.0 - back * motion::SMALLER });
            piece.shown.aim(if index < seen { 1.0 } else { 0.0 });
            piece.words.aim(if open || index == 0 { 1.0 } else { 0.0 });
        }
        self.pieces.retain(|piece| piece.left.is_none_or(|left| !reduce && now.duration_since(left) < motion::LEAVES));
        let mut moving = false;
        for piece in &mut self.pieces {
            for value in [&mut piece.up, &mut piece.scale, &mut piece.shown, &mut piece.words] {
                if reduce {
                    value.jump(value.target());
                }
                value.tick(now);
                moving |= value.moving();
            }
            moving |= piece.left.is_some();
        }
        moving
    }

    /// How each lies, the front one last, as they are drawn.
    fn lies(&self) -> Vec<(u64, T, Lay)> {
        let lie = |piece: &Piece<T>| Lay {
            up: piece.up.value() as f32,
            scale: piece.scale.value() as f32,
            shown: piece.shown.value().clamp(0.0, 1.0) as f32,
            words: piece.words.value().clamp(0.0, 1.0) as f32,
            leaving: piece.left.is_some(),
        };
        self.pieces.iter().rev().map(|piece| (piece.key, piece.thing.clone(), lie(piece))).collect()
    }
}

/// The pile of `things`, the newest first, as it is to be drawn: from the back
/// to the front, with those that are on their way out.
#[allow(clippy::too_many_arguments, reason = "the pile, and how it stands")]
pub fn use_pile<T: Clone + 'static>(
    id: impl Into<ElementId>,
    things: &[(u64, T)],
    undone: Option<u64>,
    open: bool,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> Vec<(u64, T, Lay)> {
    let pile = window.use_keyed_state(id, cx, |_, _| Pile::<T>::default());
    let (moving, lies) = pile.update(cx, |pile, _| {
        let moving = pile.show(things, undone, open, reduce, Instant::now());
        (moving, pile.lies())
    });
    if moving {
        window.request_animation_frame();
    }
    lies
}

/// A cross in a ring that runs out: `left` of it is still to go, 1 to 0.
pub fn countdown(left: f64, tone: Role, theme: &Theme) -> impl IntoElement + use<> {
    let ink = color(theme.colors.get(tone));
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let middle = bounds.center();
            let radius = shape::COUNTDOWN_RING / 2.0;
            let mut ring = |sweep: f32, ink: gpui::Hsla| {
                let mut path = PathBuilder::stroke(pt(shape::COUNTDOWN_LINE));
                path.add_polygon(&arc(middle, radius, -FRAC_PI_2, sweep), sweep >= TAU);
                if let Ok(path) = path.build() {
                    window.paint_path(path, ink);
                }
            };
            ring(TAU, ink.opacity(shape::COUNTDOWN_TRACK));
            let left = left.clamp(0.0, 1.0) as f32;
            if left > 0.0 {
                ring(TAU * left, ink);
            }
            let reach = shape::COUNTDOWN_CROSS / 2.0;
            for lean in [1.0, -1.0] {
                let mut line = PathBuilder::stroke(pt(shape::COUNTDOWN_CROSS_LINE));
                line.move_to(middle + point(pt(-reach), pt(-reach * lean)));
                line.line_to(middle + point(pt(reach), pt(reach * lean)));
                if let Ok(line) = line.build() {
                    window.paint_path(line, ink);
                }
            }
        },
    )
    .size(pt(shape::COUNTDOWN))
    .flex_none()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const FRAME: Duration = Duration::from_millis(16);

    fn run(pile: &mut Pile<&'static str>, things: &[(u64, &'static str)], undone: Option<u64>, open: bool, at: &mut Instant) {
        while pile.show(things, undone, open, false, *at) {
            *at += FRAME;
        }
    }

    fn places(pile: &Pile<&'static str>) -> Vec<(&'static str, f32, f32)> {
        pile.lies().into_iter().map(|(_, thing, lay)| (thing, lay.up.round(), (lay.shown * lay.words).round())).collect()
    }

    #[test]
    fn the_newest_is_in_front_and_the_others_show_their_edges() {
        let (mut pile, mut now) = (Pile::default(), Instant::now());
        pile.show(&[(1, "one")], None, false, false, now);
        assert!(pile.lies()[0].2.up < -40.0, "it comes from below");
        run(&mut pile, &[(1, "one")], None, false, &mut now);
        run(&mut pile, &[(4, "four"), (3, "three"), (2, "two"), (1, "one")], None, false, &mut now);
        assert_eq!(places(&pile), [("one", 24.0, 0.0), ("two", 16.0, 0.0), ("three", 8.0, 0.0), ("four", 0.0, 1.0)]);
        assert_eq!(pile.lies()[0].2.shown, 0.0, "the fourth is out of sight");
        assert!((pile.lies()[1].2.scale - 0.88).abs() < 0.001);
    }

    #[test]
    fn opened_they_fan_out_and_can_all_be_read() {
        let (mut pile, mut now) = (Pile::default(), Instant::now());
        let things = [(3, "three"), (2, "two"), (1, "one")];
        run(&mut pile, &things, None, true, &mut now);
        assert_eq!(places(&pile), [("one", 94.0, 1.0), ("two", 47.0, 1.0), ("three", 0.0, 1.0)]);
    }

    #[test]
    fn one_that_goes_falls_away_and_the_others_close_up() {
        let (mut pile, mut now) = (Pile::default(), Instant::now());
        run(&mut pile, &[(2, "two"), (1, "one")], None, false, &mut now);
        pile.show(&[(1, "one")], None, false, false, now);
        assert!(pile.lies().iter().any(|(key, _, lay)| *key == 2 && lay.leaving));
        let front = |pile: &Pile<_>| pile.pieces.iter().find(|piece| piece.key == 2).map(|piece| piece.up.target());
        assert_eq!(front(&pile), Some(-16.0));
        run(&mut pile, &[(1, "one")], None, false, &mut now);
        assert_eq!(places(&pile), [("one", 0.0, 1.0)]);
        // Undone, it only shrinks where it is.
        pile.show(&[], Some(1), false, false, now);
        assert_eq!(pile.pieces[0].up.target(), 0.0);
        assert_eq!(pile.pieces[0].scale.target(), motion::UNDONE);
    }

    #[test]
    fn with_reduced_motion_they_are_simply_there_and_gone() {
        let (mut pile, now) = (Pile::default(), Instant::now());
        assert!(!pile.show(&[(1, "one")], None, false, true, now));
        assert_eq!(places(&pile), [("one", 0.0, 1.0)]);
        assert!(!pile.show(&[], None, false, true, now));
        assert!(pile.lies().is_empty());
    }
}

//! One highlight for a whole list: it glides to the row, card or category
//! chosen instead of going out in one place and lighting up in another.
//!
//! The chosen row says where it is ([`Highlight::mark`]) as it is laid out;
//! the highlight itself ([`Highlight::wash`]) is drawn once, under the list.
//! It is kept where the list scrolls to, so scrolling carries it with its row.
//!
//! Control-Tab's keeps up with the keys instead ([`Highlight::keeping_up`]):
//! a glide that is still under way at the next press only looks late. In a
//! list of results it is simply there ([`Highlight::at_once`]): the rows
//! glide, and what is lit is a place among them.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, ContentMask, ElementId, Pixels, ScrollHandle, Window, canvas, fill, point, prelude::*, px, size,
};
use merlin_theme::motion::{duration, spring};
use merlin_theme::{Role, Theme};

use crate::motion::SpringValue;
use crate::style::{Radius, color, pt, theme};

/// Left, top, width and height, from the list's own corner.
type Place = [f64; 4];

/// How the highlight gets to the next choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Pace {
    #[default]
    Glide,
    /// It is there in the frame of the press. Only an unhurried press to a
    /// neighbour glides, and that is over before a hand can press again.
    KeepUp,
    AtOnce,
}

/// Whether `to` is the place next to `from` in its row or column.
fn beside(from: Place, to: Place) -> bool {
    let away = |axis: usize| (to[axis] - from[axis]).abs();
    let near = |axis: usize| away(axis) < 2.0 * to[axis + 2] && away(1 - axis) == 0.0;
    from[2..] == to[2..] && (near(0) || near(1))
}

#[derive(Debug, Default)]
struct Gliding {
    /// Where the chosen row was laid out this frame, in the window.
    marked: Option<Bounds<Pixels>>,
    at: Option<[SpringValue; 4]>,
    /// When the choice last changed.
    chosen: Option<Instant>,
}

impl Gliding {
    /// Where to draw it now that the chosen row is `to`, and whether it is
    /// still on its way. One with nothing to come from is simply there.
    fn step(&mut self, to: Option<Place>, pace: Pace, reduce: bool, now: Instant) -> Option<(Place, bool)> {
        let Some(to) = to else {
            *self = Self::default();
            return None;
        };
        let was = self.at.as_ref().map(|at| at.each_ref().map(SpringValue::target));
        let changed = was != Some(to);
        let hurried = self.chosen.is_some_and(|last| now.duration_since(last) < duration::HURRIED);
        let (spring, glides) = match pace {
            Pace::Glide => (spring::SNAPPY, true),
            Pace::AtOnce => (spring::SNAPPY, !changed),
            Pace::KeepUp => (spring::keep_up(), !changed || !hurried && was.is_some_and(|was| beside(was, to))),
        };
        if changed {
            self.chosen = Some(now);
        }
        let jumps = was.is_none() || reduce || !glides;
        let at = self.at.get_or_insert_with(|| to.map(|value| SpringValue::at(spring, value)));
        let mut place = to;
        for (value, to) in place.iter_mut().zip(at.iter_mut()) {
            if jumps {
                to.jump(*value);
            } else {
                to.aim(*value);
            }
            *value = to.tick(now);
        }
        Some((place, at.iter().any(SpringValue::moving)))
    }
}

/// The highlight a list's rows share.
#[derive(Clone, Default)]
pub struct Highlight {
    gliding: Rc<RefCell<Gliding>>,
    scroll: Option<ScrollHandle>,
    pace: Pace,
    reduce: bool,
}

impl std::fmt::Debug for Highlight {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Highlight").field("gliding", &self.gliding).finish_non_exhaustive()
    }
}

/// The highlight of the list `id`, which `scroll` scrolls. Asked once a
/// frame, before the list's rows are drawn.
pub fn use_highlight(id: impl Into<ElementId>, scroll: Option<&ScrollHandle>, window: &mut Window, cx: &mut App) -> Highlight {
    let gliding = window.use_keyed_state(id, cx, |_, _| Rc::<RefCell<Gliding>>::default()).read(cx).clone();
    gliding.borrow_mut().marked = None;
    Highlight { gliding, scroll: scroll.cloned(), pace: Pace::default(), reduce: theme(cx).reduce_motion }
}

impl Highlight {
    /// The same highlight, once what scrolls its list is known.
    pub fn scrolled_by(mut self, scroll: &ScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
        self
    }

    /// The same highlight, never behind the keys that move it.
    pub fn keeping_up(mut self) -> Self {
        self.pace = Pace::KeepUp;
        self
    }

    /// The same highlight, in its new place from the frame of the change.
    pub fn at_once(mut self) -> Self {
        self.pace = Pace::AtOnce;
        self
    }

    /// Says the row it is put in is the chosen one: the row fills it, so
    /// the row has to be `relative`.
    pub fn mark(&self) -> AnyElement {
        let gliding = self.gliding.clone();
        canvas(move |bounds, _, _| gliding.borrow_mut().marked = Some(bounds), |_, (), _, _| ())
            .absolute()
            .inset_0()
            .into_any_element()
    }

    /// The highlight, in a `relative` box around the list and as large.
    pub fn wash(&self, role: Role, radius: Radius, theme: &Theme) -> AnyElement {
        let (gliding, scroll, pace, reduce) = (self.gliding.clone(), self.scroll.clone(), self.pace, self.reduce);
        let ink = color(theme.colors.get(role));
        canvas(
            |_, _, _| (),
            move |list, (), window, _| {
                let from = list.origin + scroll.map(|scroll| scroll.offset()).unwrap_or_default();
                let step = {
                    let mut gliding = gliding.borrow_mut();
                    let to = gliding.marked.map(|row| {
                        [row.left() - from.x, row.top() - from.y, row.size.width, row.size.height]
                            .map(|value| f64::from(f32::from(value)))
                    });
                    gliding.step(to, pace, reduce, Instant::now())
                };
                let Some((place, moving)) = step else { return };
                if moving {
                    window.request_animation_frame();
                }
                let [left, top, width, height] = place.map(|value| px(value as f32));
                let row = Bounds::new(from + point(left, top), size(width.max(px(0.0)), height.max(px(0.0))));
                window.with_content_mask(Some(ContentMask { bounds: list }), |window| {
                    window.paint_quad(fill(row, ink).corner_radii(pt(radius.value())));
                });
            },
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_highlight_is_there_at_once_then_glides_from_row_to_row() {
        let (mut gliding, start) = (Gliding::default(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        let (first, second) = ([6.0, 0.0, 200.0, 32.0], [6.0, 64.0, 200.0, 40.0]);
        let mut step = |to, reduce, now| gliding.step(to, Pace::Glide, reduce, now);
        assert_eq!(step(Some(first), false, at(0)), Some((first, false)), "nowhere to come from");
        assert!(step(Some(second), false, at(16)).unwrap().1);
        let (place, _) = step(Some(second), false, at(60)).unwrap();
        assert!(place[1] > 0.0 && place[1] < 64.0 && place[0] == 6.0, "{place:?}");
        for ms in (76..1500).step_by(16) {
            step(Some(second), false, at(ms));
        }
        assert_eq!(step(Some(second), false, at(1600)), Some((second, false)));
        assert_eq!(step(Some(first), true, at(1700)), Some((first, false)), "at once with Reduce Motion");
        // A list with nothing chosen lets it go; the next one is simply there.
        assert_eq!(step(None, false, at(1800)), None);
        assert_eq!(step(Some(second), false, at(1900)), Some((second, false)));
    }

    #[test]
    fn one_that_keeps_up_is_never_behind_the_keys() {
        let (mut gliding, start) = (Gliding::default(), Instant::now());
        // Cards 100 wide and 80 tall, 4 apart, three to a row.
        let card = |index: usize| [(index % 3) as f64 * 104.0, (index / 3) as f64 * 84.0, 100.0, 80.0];
        let mut step = |index, ms| gliding.step(Some(card(index)), Pace::KeepUp, false, start + Duration::from_millis(ms));
        assert_eq!(step(1, 0), Some((card(1), false)));
        // Pressed again and again: each is there in the frame of its press.
        for press in 2..9 {
            assert_eq!(step(press, press as u64 * 85), Some((card(press), false)), "press {press}");
        }
        // After a pause it glides to the card beside, and is there within 100 ms.
        assert!(step(7, 2000).unwrap().1);
        let (place, _) = step(7, 2020).unwrap();
        assert!(place[0] > card(7)[0] && place[0] < card(8)[0], "{place:?}");
        let (place, _) = step(7, 2100).unwrap();
        assert!((place[0] - card(7)[0]).abs() < 1.0, "{place:?}");
        // The next press doesn't wait for it, and a new row is never crossed to.
        assert_eq!(step(6, 2110), Some((card(6), false)));
        assert_eq!(step(5, 4000), Some((card(5), false)));
    }
}

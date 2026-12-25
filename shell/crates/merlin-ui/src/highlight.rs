//! One highlight for a whole list: it glides to the row, card or category
//! chosen instead of going out in one place and lighting up in another.
//!
//! The chosen row says where it is ([`Highlight::mark`]) as it is laid out;
//! the highlight itself ([`Highlight::wash`]) is drawn once, under the list
//! (or over it, for a ring). It is kept where the list scrolls to, so
//! scrolling carries it with its row.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, ContentMask, ElementId, Pixels, ScrollHandle, Window, canvas, fill, point, prelude::*, px, size,
};
use merlin_theme::motion::spring;
use merlin_theme::{Role, Theme};

use crate::motion::SpringValue;
use crate::style::{Radius, color, pt, theme};

/// Left, top, width and height, from the list's own corner.
type Place = [f64; 4];

#[derive(Debug, Default)]
struct Gliding {
    /// Where the chosen row was laid out this frame, in the window.
    marked: Option<Bounds<Pixels>>,
    at: Option<[SpringValue; 4]>,
}

impl Gliding {
    /// Where to draw it now that the chosen row is `to`, and whether it is
    /// still on its way. One with nothing to come from is simply there.
    fn step(&mut self, to: Option<Place>, reduce: bool, now: Instant) -> Option<(Place, bool)> {
        let Some(to) = to else {
            self.at = None;
            return None;
        };
        let fresh = self.at.is_none() || reduce;
        let at = self.at.get_or_insert_with(|| to.map(|value| SpringValue::at(spring::SNAPPY, value)));
        let mut place = to;
        for (value, to) in place.iter_mut().zip(at.iter_mut()) {
            if fresh {
                to.jump(*value);
            } else {
                to.aim(*value);
            }
            *value = to.tick(now);
        }
        Some((place, at.iter().any(SpringValue::moving)))
    }
}

/// How the highlight looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wash {
    Fill,
    /// A line this many points thick, inside the row's edge.
    Ring(u8),
}

/// The highlight a list's rows share.
#[derive(Clone, Default)]
pub struct Highlight {
    gliding: Rc<RefCell<Gliding>>,
    scroll: Option<ScrollHandle>,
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
    Highlight { gliding, scroll: scroll.cloned(), reduce: theme(cx).reduce_motion }
}

impl Highlight {
    /// The same highlight, once what scrolls its list is known.
    pub fn scrolled_by(mut self, scroll: &ScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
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
    pub fn wash(&self, look: Wash, role: Role, radius: Radius, theme: &Theme) -> AnyElement {
        let (gliding, scroll, reduce) = (self.gliding.clone(), self.scroll.clone(), self.reduce);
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
                    gliding.step(to, reduce, Instant::now())
                };
                let Some((place, moving)) = step else { return };
                if moving {
                    window.request_animation_frame();
                }
                let [left, top, width, height] = place.map(|value| px(value as f32));
                let row = Bounds::new(from + point(left, top), size(width.max(px(0.0)), height.max(px(0.0))));
                window.with_content_mask(Some(ContentMask { bounds: list }), |window| {
                    let quad = match look {
                        Wash::Fill => fill(row, ink),
                        Wash::Ring(line) => fill(row, ink.opacity(0.0)).border_widths(pt(f32::from(line))).border_color(ink),
                    };
                    window.paint_quad(quad.corner_radii(pt(radius.value())));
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
        assert_eq!(gliding.step(Some(first), false, at(0)), Some((first, false)), "nowhere to come from");
        assert!(gliding.step(Some(second), false, at(16)).unwrap().1);
        let (place, _) = gliding.step(Some(second), false, at(60)).unwrap();
        assert!(place[1] > 0.0 && place[1] < 64.0 && place[0] == 6.0, "{place:?}");
        for ms in (76..1500).step_by(16) {
            gliding.step(Some(second), false, at(ms));
        }
        assert_eq!(gliding.step(Some(second), false, at(1600)), Some((second, false)));
        assert_eq!(gliding.step(Some(first), true, at(1700)), Some((first, false)), "at once with Reduce Motion");
        // A list with nothing chosen lets it go; the next one is simply there.
        assert_eq!(gliding.step(None, false, at(1800)), None);
        assert_eq!(gliding.step(Some(second), false, at(1900)), Some((second, false)));
    }
}

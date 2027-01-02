//! One pop-up that several owners share, such as the tip under a row of
//! buttons. Going from one to the next it slides over, and what it says
//! changes on the way, instead of it going and another one coming.

use std::time::{Duration, Instant};

use gpui::{App, AvailableSpace, Div, ElementId, Window, prelude::*, size};
use merlin_theme::motion::curve;
use merlin_theme::motion::passing::Passage;

use crate::motion::SpringValue;
use crate::popover::Frame;
use crate::style::pt;

/// How words stand as they come or go: how strongly they show, and how far
/// they are from their place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Words {
    pub strength: f32,
    pub shift: (f32, f32),
}

impl Words {
    pub const STILL: Self = Self { strength: 1.0, shift: (0.0, 0.0) };

    /// Puts `words`, which are `at` from the pop-up's corner, where they are.
    pub fn place(self, words: Div, at: (f32, f32)) -> Div {
        words.absolute().left(pt(at.0 + self.shift.0)).top(pt(at.1 + self.shift.1)).opacity(self.strength)
    }
}

/// What is seen of the pop-up in one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen<T> {
    pub frame: Frame,
    /// What it said before, on its way out.
    pub was: Option<(T, Words)>,
    pub words: Words,
    pub moving: bool,
}

/// A shared pop-up between frames.
#[derive(Debug)]
pub struct Glider<T> {
    /// Its left edge, top edge, width and height.
    place: [SpringValue; 4],
    says: T,
    was: Option<(T, f64)>,
    since: Option<Instant>,
    heading: (f32, f32),
}

fn share(since: Duration, of: Duration) -> f64 {
    (since.as_secs_f64() / of.as_secs_f64()).clamp(0.0, 1.0)
}

fn sides(frame: Frame) -> [f64; 4] {
    [frame.x, frame.y, frame.width, frame.height].map(f64::from)
}

impl<T: Clone + PartialEq> Glider<T> {
    /// There at once, saying `says`.
    pub fn at(says: T, frame: Frame, how: &Passage) -> Self {
        let place = sides(frame).map(|side| SpringValue::at(how.slide, side).resting_within(0.02, 0.5));
        Self { place, says, was: None, since: None, heading: (0.0, 0.0) }
    }

    fn coming(&self, how: &Passage, now: Instant) -> f64 {
        let Some(since) = self.since else { return 1.0 };
        curve::SLIDE.ease(share(now.saturating_duration_since(since).saturating_sub(how.after), how.arrive))
    }

    /// It is at `frame` now and says `says`. It `slides` there if it was
    /// showing somewhere else.
    pub fn show(&mut self, says: &T, frame: Frame, how: &Passage, slides: bool, now: Instant) -> Seen<T> {
        let to = sides(frame);
        if self.says != *says {
            let (across, down) = (to[0] - self.place[0].target(), to[1] - self.place[1].target());
            let strength = self.coming(how, now);
            let was = std::mem::replace(&mut self.says, says.clone());
            self.was = slides.then_some((was, strength));
            self.since = slides.then_some(now);
            let way = |far: f64| if far.abs() < 0.5 { 0.0 } else { far.signum() as f32 };
            self.heading = if across.abs() >= down.abs() { (way(across), 0.0) } else { (0.0, way(down)) };
        }
        for (index, (value, to)) in self.place.iter_mut().zip(to).enumerate() {
            if slides {
                value.aim_on(if index == 3 { how.grow } else { how.slide }, to);
            } else {
                value.jump(to);
            }
            value.tick(now);
        }
        let since = self.since.map(|since| now.saturating_duration_since(since));
        let gone = since.map_or(1.0, |since| share(since, how.leave));
        if gone >= 1.0 {
            self.was = None;
        }
        let here = self.coming(how, now);
        if here >= 1.0 {
            self.since = None;
        }
        let shifted = |by: f64| {
            let by = by as f32 * how.shift;
            (self.heading.0 * by, self.heading.1 * by)
        };
        let out = curve::EXIT.ease(gone);
        let [x, y, width, height] = [0, 1, 2, 3].map(|side| self.place[side].value() as f32);
        Seen {
            frame: Frame::new(x, y, width.max(0.0), height.max(0.0)),
            was: self
                .was
                .as_ref()
                .map(|(was, strength)| (was.clone(), Words { strength: (strength * (1.0 - out)) as f32, shift: shifted(-out) })),
            words: Words { strength: here as f32, shift: shifted(1.0 - here) },
            moving: self.since.is_some() || self.was.is_some() || self.place.iter().any(SpringValue::moving),
        }
    }
}

/// A [`Glider`] kept under `id` for as long as it is drawn every frame; the
/// first time it is simply there.
#[allow(clippy::too_many_arguments, reason = "what it says, where, and how it goes there")]
pub fn use_glide<T: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    says: &T,
    frame: Frame,
    how: &Passage,
    slides: bool,
    window: &mut Window,
    cx: &mut App,
) -> Seen<T> {
    let state = window.use_keyed_state(id, cx, |_, _| Glider::at(says.clone(), frame, how));
    let seen = state.update(cx, |glider, _| glider.show(says, frame, how, slides, Instant::now()));
    if seen.moving {
        window.request_animation_frame();
    }
    seen
}

/// How tall `element` is when it is `width` wide. It is laid out and thrown
/// away, so build it for this.
pub fn natural_height(element: impl IntoElement, width: f32, window: &mut Window, cx: &mut App) -> f32 {
    let room = size(AvailableSpace::Definite(pt(width)), AvailableSpace::MinContent);
    element.into_any_element().layout_as_root(room, window, cx).height.into()
}

/// How wide `element` would be with all the room it wants.
pub fn natural_width(element: impl IntoElement, window: &mut Window, cx: &mut App) -> f32 {
    let room = size(AvailableSpace::MaxContent, AvailableSpace::MinContent);
    element.into_any_element().layout_as_root(room, window, cx).width.into()
}

#[cfg(test)]
mod tests {
    use merlin_theme::motion::passing::{card, tip};

    use super::*;

    fn run<T: Clone + PartialEq>(glider: &mut Glider<T>, says: &T, frame: Frame, how: &Passage, from: Instant) -> Vec<Seen<T>> {
        let mut seen = Vec::new();
        for step in 0..120 {
            seen.push(glider.show(says, frame, how, true, from + Duration::from_micros(16_667 * step)));
            if !seen.last().unwrap().moving {
                break;
            }
        }
        seen
    }

    #[test]
    fn it_slides_to_the_next_one_and_the_words_follow_the_way_it_goes() {
        let how = tip::passage();
        let (first, second) = (Frame::new(10.0, 40.0, 50.0, 26.0), Frame::new(120.0, 40.0, 90.0, 26.0));
        let now = Instant::now();
        let mut glider = Glider::at("Back", first, &how);
        assert_eq!(
            glider.show(&"Back", first, &how, true, now),
            Seen { frame: first, was: None, words: Words::STILL, moving: false }
        );
        let seen = run(&mut glider, &"Reload", second, &how, now);
        let (was, leaving) = seen[2].was.expect("the old words are still going");
        assert_eq!(was, "Back");
        assert!(leaving.shift.0 < 0.0 && leaving.strength < 1.0, "they leave the other way");
        let coming = &seen[5].words;
        assert!(coming.shift.0 > 0.0 && coming.shift.1 == 0.0 && coming.strength > 0.0);
        let last = seen.last().unwrap();
        assert_eq!((last.frame, last.words, last.was), (second, Words::STILL, None));
    }

    #[test]
    fn down_a_list_the_words_go_up_and_down_and_the_height_never_passes_its_end() {
        let how = card::passage();
        let (first, second) = (Frame::new(240.0, 80.0, 260.0, 70.0), Frame::new(240.0, 140.0, 260.0, 104.0));
        let mut glider = Glider::at("One", first, &how);
        let seen = run(&mut glider, &"Two", second, &how, Instant::now());
        assert!(seen[6].words.shift.1 > 0.0 && seen[6].words.shift.0 == 0.0);
        assert!(seen.iter().all(|seen| seen.frame.height <= 104.01));
    }

    #[test]
    fn one_that_wasnt_showing_or_may_not_move_is_simply_there() {
        let how = tip::passage();
        let (first, second) = (Frame::new(0.0, 0.0, 40.0, 26.0), Frame::new(300.0, 0.0, 80.0, 26.0));
        let mut glider = Glider::at("One", first, &how);
        let seen = glider.show(&"Two", second, &how, false, Instant::now());
        assert_eq!(seen, Seen { frame: second, was: None, words: Words::STILL, moving: false });
    }

    #[test]
    fn new_words_in_the_same_place_change_over_without_moving() {
        let how = tip::passage();
        let frame = Frame::new(0.0, 0.0, 40.0, 26.0);
        let mut glider = Glider::at("Mute", frame, &how);
        let seen = run(&mut glider, &"Unmute", frame, &how, Instant::now());
        assert!(seen.iter().all(|seen| seen.words.shift == (0.0, 0.0)));
    }
}

//! Looking for words in a page: a ring goes from the match it was sent to
//! last to the next one, so the eye can follow. The page says where a match
//! will be once it has stopped gliding, which is where the ring lands.

use std::time::Instant;

use gpui::{AnyElement, App, SharedString, Window, div, prelude::*};
use merlin_theme::motion::passing::hop as motion;
use merlin_theme::tokens::telling as shape;
use merlin_theme::{Rgba, Role};

use crate::motion::{SpringValue, use_wake};
use crate::popover::Frame;
use crate::reach::Reach;
use crate::style::{color, pt, theme};
use crate::surface::shadow_of;

/// The match a page was last sent to.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    /// How often the page was sent to one.
    pub hops: u64,
    /// The words looked for.
    pub words: SharedString,
    /// Where it will be in the page's view, or nothing while that isn't
    /// known, or once it has been scrolled away.
    pub place: Option<Frame>,
}

/// How the ring is drawn for a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    place: Frame,
    seen: f32,
    size: f32,
}

/// The ring round the match, and where it was before.
#[derive(Debug)]
pub struct Hop {
    across: Reach,
    down: Reach,
    seen: SpringValue,
    size: SpringValue,
    last: Option<Match>,
    set_off: Option<Instant>,
    /// It has yet to land.
    flies: bool,
}

impl Default for Hop {
    fn default() -> Self {
        Self {
            across: Reach::at(0.0, 0.0),
            down: Reach::at(0.0, 0.0),
            seen: SpringValue::at(motion::comes(), 0.0),
            size: SpringValue::at(motion::bounce(), 1.0),
            last: None,
            set_off: None,
            flies: false,
        }
    }
}

impl Hop {
    /// Sends the ring to `to`, and says how it is drawn at `now`. The same
    /// words again set it off from where it is; other words simply put it
    /// round their first match.
    fn follow(&mut self, to: Option<Match>, reduce: bool, now: Instant) -> Option<Look> {
        let was = self.last.as_ref();
        if let Some((found, place)) = to.as_ref().and_then(|to| Some((to, to.place?))) {
            let (out_x, out_y) = shape::HOP_OUT;
            let across = (f64::from(place.x - out_x), f64::from(place.x + place.width + out_x));
            let down = (f64::from(place.y - out_y), f64::from(place.y + place.height + out_y));
            if was.is_none_or(|was| was.hops != found.hops) && !reduce {
                let before = was.and_then(|was| Some((was.place?, was.words == found.words)));
                let typed_on = before.is_some_and(|(at, _)| (at.x, at.y) == (place.x, place.y));
                let again = before.is_some_and(|(_, same)| same);
                if again || typed_on {
                    self.across.aim(across.0, across.1, motion::gait());
                    self.down.aim(down.0, down.1, motion::gait());
                } else {
                    self.across.jump(across.0, across.1);
                    self.down.jump(down.0, down.1);
                    self.size.jump(motion::FROM);
                    self.size.aim(1.0);
                }
                self.flies = again;
                self.seen.aim_on(motion::comes(), 1.0);
                self.set_off = Some(now);
            } else if (self.across.target(), self.down.target()) != (across, down) {
                // The page was laid out again.
                self.across.jump(across.0, across.1);
                self.down.jump(down.0, down.1);
            }
        } else if self.seen.target() > 0.0 {
            self.seen.aim_on(motion::comes(), 0.0);
        }
        self.last = to;
        let since = self.set_off.map(|at| now.saturating_duration_since(at));
        if self.flies && since.is_some_and(|since| since >= motion::LANDS) {
            self.flies = false;
            self.size.push(motion::KNOCK);
        }
        if self.seen.target() > 0.0 && since.is_some_and(|since| since >= motion::STAYS) {
            self.seen.aim_on(motion::goes(), 0.0);
        }
        let ((left, right), (top, foot)) = (self.across.tick(now), self.down.tick(now));
        let (seen, size) = (self.seen.tick(now) as f32, self.size.tick(now) as f32);
        if seen <= 0.0 && !self.seen.moving() {
            return None;
        }
        let place = Frame { x: left as f32, y: top as f32, width: (right - left) as f32, height: (foot - top) as f32 };
        Some(Look { place, seen: seen.clamp(0.0, 1.0), size })
    }

    fn moving(&self) -> bool {
        self.across.moving() || self.down.moving() || self.seen.moving() || self.size.moving()
    }

    /// When something happens next while it stands still.
    fn due(&self) -> Option<Instant> {
        let at = self.set_off?;
        (self.seen.target() > 0.0).then(|| at + if self.flies { motion::LANDS } else { motion::STAYS })
    }

    /// The ring round `to`, over a page this fills. With Reduce Motion there
    /// is none.
    pub fn draw(&mut self, to: Option<Match>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let theme = theme(cx);
        let look = self.follow(to, theme.reduce_motion, Instant::now());
        use_wake("hop-due", look.and_then(|_| self.due()), window, cx);
        if self.moving() {
            window.request_animation_frame();
        }
        let Look { place, seen, size } = look?;
        let (edge, light) = (shape::HOP_EDGE, Rgba::WHITE.with_alpha(shape::HOP_EDGE_INK));
        let shadow = shadow_of(shape::HOP_SHADOW, theme.colors.get(Role::ShadowColor), false);
        let ring = div()
            .absolute()
            .left(pt(place.x))
            .top(pt(place.y))
            .w(pt(place.width))
            .h(pt(place.height))
            .rounded(pt(shape::HOP_ROUND))
            .border(pt(shape::HOP_LINE))
            .border_color(color(theme.colors.get(Role::Accent)))
            .shadow(shadow)
            .shadow_outside_only()
            .opacity(seen)
            .scale(size)
            .child(
                div()
                    .absolute()
                    .inset(pt(-(shape::HOP_LINE + edge)))
                    .rounded(pt(shape::HOP_ROUND + edge))
                    .border(pt(edge))
                    .border_color(color(light)),
            );
        Some(div().absolute().inset_0().overflow_hidden().child(ring).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const FRAME: Duration = Duration::from_micros(16_667);

    fn at(hops: u64, words: &'static str, x: f32, y: f32) -> Option<Match> {
        Some(Match { hops, words: words.into(), place: Some(Frame { x, y, width: 40.0, height: 18.0 }) })
    }

    /// The looks of so many frames from `from` on.
    fn run(hop: &mut Hop, to: &Option<Match>, from: Instant, frames: u32) -> Vec<Option<Look>> {
        (0..frames).map(|frame| hop.follow(to.clone(), false, from + FRAME * frame)).collect()
    }

    fn round(x: f32, y: f32) -> Frame {
        let (out_x, out_y) = shape::HOP_OUT;
        Frame { x: x - out_x, y: y - out_y, width: 40.0 + out_x * 2.0, height: 18.0 + out_y * 2.0 }
    }

    #[test]
    fn it_closes_round_the_first_match_and_reaches_over_to_the_next() {
        let (mut hop, start) = (Hop::default(), Instant::now());
        let first = run(&mut hop, &at(1, "tide", 20.0, 30.0), start, 40);
        assert!(first[1].unwrap().size > 1.2, "it comes in large");
        assert_eq!(first[39].unwrap().place, round(20.0, 30.0));
        assert!((first[39].unwrap().size - 1.0).abs() < 0.02);
        let next = run(&mut hop, &at(2, "tide", 220.0, 30.0), start + FRAME * 40, 60);
        let widest = next.iter().flatten().map(|look| look.place.width).fold(0.0, f32::max);
        assert!(widest > 90.0, "it stretches on the way: {widest}");
        assert_eq!(next[59].unwrap().place, round(220.0, 30.0));
        assert!(next[12..].iter().flatten().any(|look| look.size > 1.02), "it bounces as it lands");
    }

    #[test]
    fn it_goes_after_a_while_and_sets_off_from_there_again() {
        let (mut hop, start) = (Hop::default(), Instant::now());
        let one = at(1, "tide", 20.0, 30.0);
        let stays = run(&mut hop, &one, start, 200);
        assert!(stays[60].unwrap().seen > 0.95, "a second later it is still there");
        assert!(stays[199].is_none(), "and then it goes");
        let set_off = start + FRAME * 200;
        let next = run(&mut hop, &at(2, "tide", 20.0, 330.0), set_off, 6);
        assert!(next[1].unwrap().place.y < 120.0, "it starts out from the last match");
    }

    #[test]
    fn other_words_move_it_at_once_and_more_of_the_same_word_widens_it() {
        let (mut hop, start) = (Hop::default(), Instant::now());
        run(&mut hop, &at(1, "ti", 20.0, 30.0), start, 10);
        let typed = Some(Match {
            place: Some(Frame { x: 20.0, y: 30.0, width: 60.0, height: 18.0 }),
            ..at(2, "tide", 0.0, 0.0).unwrap()
        });
        let wider = run(&mut hop, &typed, start + FRAME * 10, 3);
        assert!((48.0..67.0).contains(&wider[2].unwrap().place.width), "{:?}", wider[2]);
        let other = run(&mut hop, &at(3, "moon", 300.0, 200.0), start + FRAME * 13, 1);
        assert_eq!(other[0].unwrap().place, round(300.0, 200.0));
    }

    #[test]
    fn a_match_that_was_scrolled_away_takes_it_along_and_it_starts_anew() {
        let (mut hop, start) = (Hop::default(), Instant::now());
        run(&mut hop, &at(1, "tide", 20.0, 30.0), start, 20);
        let gone = Some(Match { place: None, ..at(1, "tide", 0.0, 0.0).unwrap() });
        assert!(run(&mut hop, &gone, start + FRAME * 20, 40)[39].is_none());
        let next = run(&mut hop, &at(2, "tide", 220.0, 330.0), start + FRAME * 60, 2);
        assert_eq!(next[1].unwrap().place, round(220.0, 330.0), "not from a place that has moved");
    }

    #[test]
    fn with_reduce_motion_there_is_none() {
        let (mut hop, start) = (Hop::default(), Instant::now());
        for frame in 0..5 {
            assert_eq!(hop.follow(at(frame, "tide", 20.0, 30.0), true, start + FRAME * frame as u32), None);
        }
    }
}

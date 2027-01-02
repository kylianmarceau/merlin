//! The compact window's field becoming its window: one pane that grows from
//! the one to the other. What was typed makes way for the window's bar, and
//! is there again when the pane folds back.

use std::time::Instant;

use merlin_theme::motion::curve;
use merlin_theme::motion::telling::enlarge as motion;
use merlin_theme::tokens::compact_field as token;

use crate::motion::{SpringValue, Tween};
use crate::popover::Frame;

/// The pane this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    /// How far its width and its height have come, 0 to 1 and a little past.
    pub wide: f32,
    pub tall: f32,
    /// How much shows of what was typed, and of the window's bar.
    pub words: f32,
    pub bar: f32,
    /// What was typed shows and will stay. Folded back early, it first
    /// finishes going, and for a moment there is no field at all.
    pub typed: bool,
    /// It lies over all of the window's place.
    pub covers: bool,
    pub moving: bool,
}

/// Where a pane is, and how round its corners are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub frame: Frame,
    pub round: f32,
}

impl Pane {
    /// The pane on its way from `field` to `page`.
    pub fn room(&self, field: Room, page: Room) -> Room {
        let mix = |from: f32, to: f32, t: f32| from + (to - from) * t;
        let (from, to) = (field.frame, page.frame);
        let (width, height) = (mix(from.width, to.width, self.wide), mix(from.height, to.height, self.tall));
        // It stays about the middle of the two.
        let middle = mix(from.x + from.width / 2.0, to.x + to.width / 2.0, self.wide);
        let down = self.tall.clamp(0.0, 1.0);
        // The little it goes past its height is above it as well as below.
        let over = height - mix(from.height, to.height, down);
        Room {
            frame: Frame::new(middle - width / 2.0, mix(from.y, to.y, down) - over / 2.0, width, height),
            round: mix(field.round, page.round, (down * 1.5).min(1.0)),
        }
    }
}

/// The field and the window it becomes, in the one window both are drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// That window on its screen.
    pub window: Frame,
    /// Within it: where the field begins, and all of the page's window.
    pub field: (f32, f32),
    pub page: Frame,
}

/// Places them on a screen of this size, `free` of which the menu bar and the
/// Dock leave; the field and its rows are at most `tallest`.
pub fn place(screen: (f32, f32), free: Frame, tallest: f32) -> Place {
    let fits = |wanted: f32, room: f32| wanted.min(room - 2.0 * token::CLEAR);
    let (width, height) = (fits(token::PAGE.0, free.width), fits(token::PAGE.1, free.height));
    let field = screen.1 * token::DOWN;
    // It opens downwards from the field, or as low as it can.
    let page = field.min(free.y + free.height - token::CLEAR - height).max(free.y + token::CLEAR);
    let top = field.min(page);
    let bottom = (field + tallest).max(page + height);
    let wide = width.max(token::WIDTH) + 2.0 * token::ROUND;
    let inside = |y: f32| y - top + token::ROUND;
    Place {
        window: Frame::new((screen.0 - wide) / 2.0, top - token::ROUND, wide, bottom - top + 2.0 * token::ROUND),
        field: ((wide - token::WIDTH) / 2.0, inside(field)),
        page: Frame::new((wide - width) / 2.0, inside(page), width, height),
    }
}

/// The pane's motion, kept by whoever draws it.
#[derive(Debug)]
pub struct Enlarge {
    wide: SpringValue,
    tall: SpringValue,
    words: Tween,
    bar: Tween,
    out: bool,
    turned: Option<Instant>,
}

impl Default for Enlarge {
    fn default() -> Self {
        Self {
            wide: SpringValue::at(motion::wide(), 0.0),
            tall: SpringValue::at(motion::tall(), 0.0),
            words: Tween::at(1.0),
            bar: Tween::at(0.0),
            out: false,
            turned: None,
        }
    }
}

impl Enlarge {
    /// It opens out into the window.
    pub fn open(&mut self, now: Instant) {
        (self.out, self.turned) = (true, Some(now));
        self.wide.aim_on(motion::wide(), 1.0);
        self.tall.aim_on(motion::tall(), 1.0);
        self.words.aim(0.0, motion::WORDS_GO, curve::EXIT);
    }

    /// It folds back into the field.
    pub fn fold(&mut self, now: Instant) {
        (self.out, self.turned) = (false, Some(now));
        self.wide.aim_on(motion::folds(), 0.0);
        self.tall.aim_on(motion::folds(), 0.0);
        self.bar.aim(0.0, motion::BAR_GOES, curve::EXIT);
    }

    /// It is the window, or on its way there.
    pub fn is_out(&self) -> bool {
        self.out
    }

    pub fn at(&mut self, now: Instant) -> Pane {
        let since = self.turned.map(|turned| now.saturating_duration_since(turned));
        let mut waits = false;
        if let Some(since) = since {
            let after = if self.out { motion::WORDS_GO } else { motion::WORDS_AFTER };
            waits = since < after;
            if !waits && self.out {
                self.bar.aim(1.0, motion::BAR, curve::SLIDE);
            } else if !waits {
                self.words.aim(1.0, motion::WORDS, curve::SLIDE);
            }
        }
        let (wide, tall) = (self.wide.tick(now), self.tall.tick(now));
        let (words, bar) = (self.words.tick(now), self.bar.tick(now));
        let near = |at: f64| (1.0 - at).abs() < motion::COVERS;
        Pane {
            wide: wide as f32,
            tall: tall as f32,
            words: words as f32,
            bar: bar as f32,
            typed: !self.out && !waits && words > 0.0,
            covers: self.out && near(wide) && near(tall) && self.wide.velocity().abs() < 0.1 && self.tall.velocity().abs() < 0.1,
            moving: waits || self.wide.moving() || self.tall.moving() || self.words.moving() || self.bar.moving(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const FIELD: Room = Room { frame: Frame::new(70.0, 60.0, 560.0, 57.0), round: 28.0 };
    const PAGE: Room = Room { frame: Frame::new(0.0, 20.0, 700.0, 620.0), round: 14.0 };

    /// The pane each frame for `length` from `at`.
    fn run(pane: &mut Enlarge, at: Instant, length: u64) -> (Vec<Pane>, Instant) {
        let frames = (0..=length / 8).map(|frame| pane.at(at + Duration::from_millis(frame * 8))).collect();
        (frames, at + Duration::from_millis(length))
    }

    #[test]
    fn the_window_opens_where_the_field_is_or_as_low_as_the_screen_lets_it() {
        // A large screen: the page's window begins where the field does.
        let free = Frame::new(0.0, 30.0, 1728.0, 1000.0);
        let large = place((1728.0, 1117.0), free, 400.0);
        assert_eq!((large.page.width, large.page.height), token::PAGE);
        assert_eq!(large.page.y, large.field.1);
        assert_eq!(large.window.x + large.window.width / 2.0, 864.0);
        assert!((large.window.y + large.field.1 - 1117.0 * token::DOWN).abs() < 0.01);
        // A small one: higher than the field, and smaller when it has to be.
        let free = Frame::new(0.0, 25.0, 1024.0, 700.0);
        let small = place((1024.0, 768.0), free, 400.0);
        let bottom = small.window.y + small.page.y + small.page.height;
        assert!(small.page.y < small.field.1 && (bottom - (725.0 - token::CLEAR)).abs() < 0.01);
        let tiny = place((640.0, 480.0), Frame::new(0.0, 25.0, 640.0, 400.0), 400.0);
        assert_eq!((tiny.page.width, tiny.page.height), (608.0, 368.0));
        assert!(tiny.window.y + tiny.page.y >= 25.0 + token::CLEAR - 0.01);
    }

    #[test]
    fn it_opens_out_from_the_field_to_the_window_and_covers_it() {
        let (mut pane, now) = (Enlarge::default(), Instant::now());
        assert_eq!(pane.at(now).room(FIELD, PAGE), FIELD);
        assert!(!pane.at(now).moving);
        pane.open(now);
        let (frames, _) = run(&mut pane, now, 900);
        let last = frames.last().expect("frames");
        assert!(last.covers && last.room(FIELD, PAGE).frame.width.round() == 700.0);
        let covered = frames.iter().position(|pane| pane.covers).expect("it covers it") * 8;
        assert!((300..700).contains(&covered), "after {covered} ms");
        // The one grows about the other's middle and never far past it.
        for pane in &frames {
            let Frame { x, width, height, .. } = pane.room(FIELD, PAGE).frame;
            assert!((x + width / 2.0 - 350.0).abs() < 0.01 && width < 704.0 && height < 626.0);
        }
    }

    #[test]
    fn what_was_typed_stays_once_it_is_said_to() {
        // Folded back at once, a little later, and when it was the window.
        for after in [0, 16, 48, 80, 160, 900] {
            let (mut pane, now) = (Enlarge::default(), Instant::now());
            assert!(pane.at(now).typed);
            pane.open(now);
            let (opening, now) = run(&mut pane, now, after);
            assert!(opening.iter().all(|pane| !pane.typed));
            pane.fold(now);
            let (folding, _) = run(&mut pane, now, 900);
            let back = folding.iter().position(|pane| pane.typed).expect("it is typed in again");
            assert!(folding[back..].iter().all(|pane| pane.typed && pane.words > 0.0), "folded after {after} ms");
        }
    }

    #[test]
    fn the_words_go_before_the_bar_comes() {
        let (mut pane, now) = (Enlarge::default(), Instant::now());
        pane.open(now);
        let (frames, _) = run(&mut pane, now, 320);
        assert!(frames.iter().all(|pane| pane.words < 0.1 || pane.bar == 0.0));
        let last = frames.last().expect("frames");
        assert_eq!((last.words, last.bar), (0.0, 1.0));
    }

    #[test]
    fn it_folds_back_with_the_words_still_there() {
        let (mut pane, now) = (Enlarge::default(), Instant::now());
        pane.open(now);
        let (_, now) = run(&mut pane, now, 240);
        pane.fold(now);
        let (frames, _) = run(&mut pane, now, 800);
        assert!(frames.iter().all(|pane| !pane.covers));
        let last = frames.last().expect("frames");
        assert!((last.words, last.bar) == (1.0, 0.0) && !last.moving);
        assert_eq!(last.room(FIELD, PAGE), FIELD);
        let small = frames.iter().position(|pane| pane.tall < 0.02).expect("it is the field again") * 8;
        assert!(small < 340, "after {small} ms");
    }
}

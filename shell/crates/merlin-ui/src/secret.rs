//! A word typed in secret: a dot for each character, which pops in as it is
//! typed, and the letters themselves while the person asks to see them. They
//! take the dots' places one after another from the first, each place
//! widening to its letter, and give them back from the last.

use std::time::Instant;

use gpui::{
    AnyElement, App, ElementId, Hsla, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Point, SharedString, StrokeOptions,
    TextRun, Window, canvas, div, point, prelude::*,
};
use merlin_theme::motion::asking::secret as motion;
use merlin_theme::tokens::asking as shape;
use merlin_theme::{Role, Theme};
use unicode_segmentation::UnicodeSegmentation;

use crate::motion::{SpringValue, use_spring};
use crate::style::{color, pt};

/// A character of the word.
#[derive(Debug)]
struct Place {
    letter: SharedString,
    /// How large its dot is.
    dot: SpringValue,
    /// 0 as a dot, 1 as its letter.
    turn: SpringValue,
    /// When it turns to what was last asked for.
    turns: Option<Instant>,
    /// How wide its letter is, once measured.
    wide: f32,
}

impl Place {
    fn new(letter: &str, open: bool, there: bool) -> Self {
        let mut dot = SpringValue::at(motion::pops(), f64::from(u8::from(there)));
        dot.aim(1.0);
        Self {
            letter: SharedString::from(letter.to_owned()),
            dot,
            turn: SpringValue::at(motion::turns(), f64::from(u8::from(open))),
            turns: None,
            wide: shape::PLACE,
        }
    }

    fn width(&self) -> f32 {
        shape::PLACE + (self.wide - shape::PLACE) * self.turn.value() as f32
    }
}

/// What a place looks like in one frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mark {
    pub x: f32,
    pub width: f32,
    /// How large its dot is, 1 in full.
    pub dot: f32,
    /// How far its letter has come.
    pub letter: f32,
    pub text: SharedString,
}

/// The word, between frames.
#[derive(Debug, Default)]
pub(crate) struct Secret {
    places: Vec<Place>,
    /// Taken out of it and still shrinking, where each of them was.
    gone: Vec<(f32, Place)>,
    open: bool,
}

impl Secret {
    /// The letters show.
    pub fn open(&self) -> bool {
        self.open
    }

    /// The word is `text` now. A letter that is new in it pops in, unless the
    /// whole of it was `put` there at once.
    pub fn follow(&mut self, text: &str, put: bool) {
        let letters: Vec<&str> = text.graphemes(true).collect();
        if put {
            self.gone.clear();
            self.places = letters.into_iter().map(|letter| Place::new(letter, self.open, true)).collect();
            return;
        }
        let same = |(place, letter): &(&Place, &&str)| place.letter.as_ref() == **letter;
        let start = self.places.iter().zip(&letters).take_while(same).count();
        let rest = (self.places.len() - start).min(letters.len() - start);
        let end = self.places.iter().rev().zip(letters.iter().rev()).take(rest).take_while(same).count();
        let (mut x, mut left) = (self.at(start), Vec::new());
        let new = letters[start..letters.len() - end].iter().map(|letter| Place::new(letter, self.open, false));
        for mut place in self.places.splice(start..self.places.len() - end, new.collect::<Vec<_>>()) {
            let width = place.width();
            place.dot.aim_on(motion::goes(), 0.0);
            left.push((x, place));
            x += width;
        }
        self.gone.extend(left);
    }

    /// Shows the letters, or hides them again.
    pub fn show(&mut self, open: bool, now: Instant) {
        if std::mem::replace(&mut self.open, open) == open {
            return;
        }
        let count = self.places.len();
        let apart = motion::APART.min(motion::WITHIN / count.max(1) as u32);
        for (index, place) in self.places.iter_mut().enumerate() {
            let turn = if open { index } else { count - 1 - index };
            place.turns = Some(now + apart * turn as u32);
        }
    }

    /// Goes on to `now`. Says whether anything still moves.
    pub fn tick(&mut self, reduce: bool, now: Instant) -> bool {
        if reduce {
            self.gone.clear();
        }
        let whole = f64::from(u8::from(self.open));
        let mut moving = false;
        for place in &mut self.places {
            if reduce {
                place.turns = None;
                place.dot.jump(1.0);
                place.turn.jump(whole);
                continue;
            }
            if place.turns.is_some_and(|at| now >= at) {
                place.turns = None;
                place.turn.aim(whole);
            }
            place.dot.tick(now);
            place.turn.tick(now);
            moving |= place.turns.is_some() || place.dot.moving() || place.turn.moving();
        }
        self.gone.retain_mut(|(_, place)| {
            place.dot.tick(now);
            place.dot.moving()
        });
        moving || !self.gone.is_empty()
    }

    /// Measures its letters in the run they are drawn in.
    pub fn measure(&mut self, size: Pixels, run: &TextRun, window: &Window) {
        let hidden = !self.open && self.places.iter().all(|place| place.turn.value() == 0.0);
        if hidden {
            return;
        }
        for place in &mut self.places {
            place.wide = f32::from(shaped(&place.letter, size, run, window).width);
        }
    }

    /// Where the letter with this number begins; past the last, its end.
    pub fn at(&self, index: usize) -> f32 {
        self.places.iter().take(index).map(Place::width).sum()
    }

    pub fn width(&self) -> f32 {
        self.at(self.places.len())
    }

    /// Between which letters `x` is, counted from the start.
    pub fn closest(&self, x: f32) -> usize {
        let mut left = 0.0;
        for (index, place) in self.places.iter().enumerate() {
            let width = place.width();
            if x < left + width / 2.0 {
                return index;
            }
            left += width;
        }
        self.places.len()
    }

    /// What to draw between `from` and `to`, across.
    pub fn marks(&self, from: f32, to: f32) -> Vec<Mark> {
        let mark = |x: f32, place: &Place| {
            let letter = place.turn.value().clamp(0.0, 1.0);
            let dot = (place.dot.value().max(0.0) * (1.0 - letter)) as f32;
            Mark { x, width: place.width(), dot, letter: letter as f32, text: place.letter.clone() }
        };
        let mut x = 0.0;
        let there = self.places.iter().map(|place| {
            let at = x;
            x += place.width();
            mark(at, place)
        });
        // A letter that was in sight goes as a dot does: at once, but small.
        let gone = self.gone.iter().map(|(x, place)| mark(*x, place)).map(|mark| Mark { letter: 0.0, ..mark });
        let mut marks: Vec<Mark> = there.chain(gone).collect();
        marks.retain(|mark| mark.x + mark.width > from && mark.x < to);
        marks
    }
}

fn shaped(letter: &SharedString, size: Pixels, run: &TextRun, window: &Window) -> gpui::ShapedLine {
    window.text_system().shape_line(letter.clone(), size, &[TextRun { len: letter.len(), ..run.clone() }], None)
}

/// Draws the word's `marks` on a line that begins at `origin`.
pub(crate) fn paint(
    marks: &[Mark],
    origin: Point<Pixels>,
    height: Pixels,
    size: Pixels,
    run: &TextRun,
    window: &mut Window,
    cx: &mut App,
) {
    for mark in marks {
        let centre = origin + point(pt(mark.x + mark.width / 2.0), height / 2.0);
        if mark.dot > 0.0
            && let Some(dot) = dot(centre, mark.dot)
        {
            window.paint_path(dot, run.color);
        }
        if mark.letter > 0.0 {
            let ink: Hsla = run.color.opacity(mark.letter);
            let letter = shaped(&mark.text, size, &TextRun { color: ink, ..run.clone() }, window);
            let left = point(centre.x - letter.width / 2.0, origin.y);
            let grown = motion::LETTER_FROM + (1.0 - motion::LETTER_FROM) * f64::from(mark.letter);
            window.with_scale(centre, grown as f32, |window| {
                let _ = letter.paint(left, height, gpui::TextAlign::Left, None, window, cx);
            });
        }
    }
}

fn dot(centre: Point<Pixels>, size: f32) -> Option<gpui::Path> {
    let half = shape::DOT * size / 2.0;
    let (left, right) = (centre - point(pt(half), pt(0.0)), centre + point(pt(half), pt(0.0)));
    let mut path = PathBuilder::fill();
    path.move_to(left);
    for to in [right, left] {
        path.arc_to(point(pt(half), pt(half)), pt(0.0), false, true, to);
    }
    path.close();
    path.build().ok()
}

/// An eye: a shut lid that opens while `open`.
pub fn eye(
    id: impl Into<ElementId>,
    open: bool,
    points: f32,
    tone: Role,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let lid = use_spring(id, motion::lid(), f64::from(u8::from(open)), theme.reduce_motion, window, cx) as f32;
    let ink = color(theme.colors.get(tone));
    let drawing = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let unit = bounds.size.width / shape::EYE;
            let at = |x: f32, y: f32| bounds.origin + point(unit * x, unit * y);
            let (left, right) = shape::EYE_CORNERS;
            let middle = shape::EYE / 2.0;
            let mut line = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
                line_width: f32::from(unit) * shape::EYE_LINE,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..StrokeOptions::default()
            }));
            for bent in [shape::EYE_OPEN.0, shape::EYE_OPEN.1] {
                line.move_to(at(left, middle));
                line.curve_to(at(right, middle), at(middle, shape::EYE_SHUT + (bent - shape::EYE_SHUT) * lid));
            }
            if let Ok(line) = line.build() {
                window.paint_path(line, ink);
            }
            // The pupil comes last, and is the first to go.
            let (shown, size) = ((lid * 2.0 - 0.8).clamp(0.0, 1.0), lid.clamp(0.0, 1.3));
            if shown > 0.0
                && let Some(pupil) = dot(at(middle, middle), size * 2.0 * shape::PUPIL * f32::from(unit) / shape::DOT)
            {
                window.paint_path(pupil, ink.opacity(shown));
            }
        },
    );
    div().flex_none().size(pt(points)).child(drawing.size_full()).into_any_element()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    fn word(text: &str) -> Secret {
        let mut secret = Secret::default();
        secret.follow(text, true);
        for place in &mut secret.places {
            place.wide = 7.0;
        }
        secret
    }

    fn letters(secret: &Secret) -> String {
        secret.places.iter().map(|place| place.letter.as_ref()).collect()
    }

    /// Runs it for `over` from `start`, a frame at a time.
    fn run(secret: &mut Secret, start: Instant, over: u64) -> Instant {
        for at in (0..=over).step_by(8) {
            secret.tick(false, start + MS(at));
        }
        start + MS(over)
    }

    #[test]
    fn only_what_is_new_pops_in_and_only_what_was_taken_out_shrinks() {
        let mut secret = word("tulip");
        secret.follow("tulips", false);
        let sizes: Vec<f64> = secret.places.iter().map(|place| place.dot.value()).collect();
        assert_eq!(sizes, [1.0, 1.0, 1.0, 1.0, 1.0, 0.0]);
        // In the middle: both ends stay.
        let now = run(&mut secret, Instant::now(), 900);
        secret.follow("tu-lips", false);
        assert_eq!(letters(&secret), "tu-lips");
        assert_eq!(secret.places.iter().filter(|place| place.dot.moving()).count(), 1);
        assert!(secret.gone.is_empty());
        secret.follow("tps", false);
        assert_eq!(letters(&secret), "tps");
        let gone: Vec<(f32, &str)> = secret.gone.iter().map(|(x, place)| (*x, place.letter.as_ref())).collect();
        assert_eq!(gone, [(10.0, "u"), (20.0, "-"), (30.0, "l"), (40.0, "i")]);
        assert!(secret.tick(false, now));
        run(&mut secret, now, 400);
        assert!(secret.gone.is_empty());
    }

    #[test]
    fn a_dot_comes_a_little_too_large_and_settles() {
        let mut secret = word("");
        secret.follow("a", false);
        let (start, mut most) = (Instant::now(), 0.0_f64);
        for at in (0..900).step_by(8) {
            secret.tick(false, start + MS(at));
            most = most.max(secret.places[0].dot.value());
        }
        assert!(most > 1.1 && most < 1.4, "{most}");
        assert!(!secret.tick(false, start + MS(1000)) || secret.places[0].dot.value() > 0.99);
    }

    #[test]
    fn letters_come_from_the_first_and_go_from_the_last() {
        let mut secret = word("two-tulips");
        let start = Instant::now();
        secret.show(true, start);
        run(&mut secret, start, 104);
        let turned: Vec<f64> = secret.places.iter().map(|place| place.turn.value()).collect();
        assert!(turned.is_sorted_by(|a, b| a >= b), "{turned:?}");
        assert!(turned[0] > 0.5 && turned[9] == 0.0, "{turned:?}");
        let shown = run(&mut secret, start, 1400);
        assert!((secret.width() - 70.0).abs() < 0.1, "each place is as wide as its letter: {}", secret.width());
        assert!(!secret.tick(false, shown + MS(16)));
        secret.show(false, shown);
        run(&mut secret, shown, 104);
        let turned: Vec<f64> = secret.places.iter().map(|place| place.turn.value()).collect();
        assert!(turned.is_sorted_by(|a, b| a >= b) && turned[9] < 0.5 && turned[0] == 1.0, "{turned:?}");
        run(&mut secret, shown, 1400);
        assert!((secret.width() - 100.0).abs() < 0.1);
    }

    #[test]
    fn a_long_word_shows_within_the_same_time() {
        let mut secret = word(&"a".repeat(200));
        let start = Instant::now();
        secret.show(true, start);
        let last = secret.places[199].turns.unwrap();
        assert!(last - start <= motion::WITHIN, "{:?}", last - start);
    }

    #[test]
    fn what_is_typed_while_it_shows_comes_as_its_letter() {
        let mut secret = word("a");
        secret.show(true, Instant::now());
        secret.tick(true, Instant::now());
        secret.follow("ab", false);
        let marks = secret.marks(0.0, 100.0);
        assert_eq!((marks[1].dot, marks[1].letter), (0.0, 1.0));
    }

    #[test]
    fn a_press_finds_the_nearest_gap_and_what_is_out_of_sight_is_left_out() {
        let secret = word("abcdefgh");
        assert_eq!([secret.closest(-3.0), secret.closest(4.0), secret.closest(6.0), secret.closest(500.0)], [0, 0, 1, 8]);
        assert_eq!(secret.at(3), 30.0);
        let seen: String = secret.marks(25.0, 45.0).iter().map(|mark| mark.text.to_string()).collect();
        assert_eq!(seen, "cde");
    }

    #[test]
    fn reduce_motion_shows_and_hides_at_once() {
        let mut secret = word("tulip");
        secret.show(true, Instant::now());
        assert!(!secret.tick(true, Instant::now()));
        assert!(secret.places.iter().all(|place| place.turn.value() == 1.0));
        secret.follow("tuli", false);
        assert!(!secret.tick(true, Instant::now()) && secret.gone.is_empty());
    }

    #[test]
    fn letters_made_of_several_characters_keep_one_place() {
        let secret = word("e\u{301}a\u{1F469}\u{200D}\u{1F33E}");
        assert_eq!(secret.places.len(), 3);
    }
}

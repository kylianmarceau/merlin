//! A number that rolls to its next value: the digits that change slide past
//! each other, up for more and down for less, and the rest stay still.

use std::time::{Duration, Instant};

use gpui::{AnyElement, App, Div, ElementId, SharedString, Window, div, prelude::*};
use merlin_theme::motion::spring;
use merlin_theme::{Role, Theme};

use crate::motion::SpringValue;
use crate::style::{TextVariant, Tokens, Weight, pt, text, text_size_width};

/// How far a digit travels, as a share of its line.
const REACH: f64 = 0.9;

/// How the words are set.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub variant: TextVariant,
    pub tone: Role,
    pub weight: Weight,
    /// A type size and line of its own, for a badge.
    pub size: Option<(f32, f32)>,
}

impl Face {
    fn size(self) -> (f32, f32) {
        let style = self.variant.style();
        self.size.unwrap_or((style.size, style.line))
    }

    fn draw(self, words: impl Into<SharedString>, theme: &Theme) -> Div {
        let (size, line) = self.size();
        text(words, self.variant, Some(self.tone), theme)
            .weight(self.weight)
            .text_size(pt(size))
            .line_height(pt(line))
            .whitespace_nowrap()
    }

    fn width(self, words: &str, window: &Window) -> f32 {
        text_size_width(&SharedString::from(words.to_owned()), self.variant, self.weight, self.size().0, window)
    }
}

/// A stretch of the words: the same as before, or giving way.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Still(String),
    Turns { from: String, to: String },
}

/// `words` as runs of digits and of everything else.
fn runs(words: &str) -> Vec<&str> {
    let mut runs = Vec::new();
    let mut start = 0;
    let mut last = None;
    for (at, char) in words.char_indices() {
        let digit = char.is_ascii_digit();
        if last.is_some_and(|last| last != digit) {
            runs.push(&words[start..at]);
            start = at;
        }
        last = Some(digit);
    }
    if start < words.len() {
        runs.push(&words[start..]);
    }
    runs
}

fn is_number(run: &str) -> bool {
    run.starts_with(|c: char| c.is_ascii_digit())
}

/// What changes between two texts, and whether the first number to change
/// grew. Words that say something else altogether turn whole.
fn parts(from: &str, to: &str) -> (Vec<Part>, bool) {
    let (old, new) = (runs(from), runs(to));
    let alike = old.len() == new.len() && old.iter().zip(&new).all(|(a, b)| a == b || (is_number(a) && is_number(b)));
    if !alike {
        return (vec![Part::Turns { from: from.to_owned(), to: to.to_owned() }], true);
    }
    let mut grew = None;
    let mut parts = Vec::new();
    let mut still = String::new();
    for (a, b) in old.into_iter().zip(new) {
        if a == b {
            still.push_str(b);
            continue;
        }
        grew.get_or_insert((b.len(), b) > (a.len(), a));
        let ends = a.bytes().rev().zip(b.bytes().rev()).take_while(|(a, b)| a == b).count();
        let starts = if a.len() == b.len() { a.bytes().zip(b.bytes()).take_while(|(a, b)| a == b).count() } else { 0 };
        still.push_str(&b[..starts]);
        if !still.is_empty() {
            parts.push(Part::Still(std::mem::take(&mut still)));
        }
        parts.push(Part::Turns { from: a[starts..a.len() - ends].to_owned(), to: b[starts..b.len() - ends].to_owned() });
        still.push_str(&b[b.len() - ends..]);
    }
    if !still.is_empty() {
        parts.push(Part::Still(still));
    }
    (parts, grew.unwrap_or(true))
}

struct Roll {
    words: SharedString,
    parts: Vec<Part>,
    grew: bool,
    run: SpringValue,
}

/// `words`, rolling there from what they last were under `id`.
pub fn rolling(
    id: impl Into<ElementId>,
    words: impl Into<SharedString>,
    face: Face,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let words = words.into();
    let state = window.use_keyed_state(id, cx, |_, _| Roll {
        words: words.clone(),
        parts: Vec::new(),
        grew: true,
        run: SpringValue::at(spring::SNAPPY, 1.0),
    });
    let running = state.update(cx, |roll, _| {
        if roll.words != words {
            let (parts, grew) = parts(&roll.words, &words);
            (roll.parts, roll.grew, roll.words) = (parts, grew, words.clone());
            roll.run.jump(if theme.reduce_motion { 1.0 } else { 0.0 });
            roll.run.aim(1.0);
        }
        let t = roll.run.tick(std::time::Instant::now());
        roll.run.moving().then(|| (roll.parts.clone(), roll.grew, t))
    });
    let Some((parts, grew, t)) = running else { return face.draw(words, theme).into_any_element() };
    window.request_animation_frame();
    let line = face.size().1;
    let way = if grew { 1.0 } else { -1.0 };
    let at = |shift: f64| pt((shift * way * REACH) as f32 * line);
    let seen = t.clamp(0.0, 1.0) as f32;
    let drawn = parts.into_iter().map(|part| match part {
        Part::Still(words) => face.draw(words, theme).into_any_element(),
        Part::Turns { from, to } => {
            let (old, new) = (face.width(&from, window), face.width(&to, window));
            div()
                .relative()
                .flex_none()
                .overflow_y_hidden()
                .w(gpui::px(old + (new - old) * seen))
                .h(pt(line))
                .child(face.draw(from, theme).absolute().right_0().top(at(-t)).opacity(1.0 - seen))
                .child(face.draw(to, theme).absolute().right_0().top(at(1.0 - t)).opacity(seen))
                .into_any_element()
        }
    });
    let drawn = drawn.collect::<Vec<_>>();
    div().flex().flex_row().flex_none().children(drawn).into_any_element()
}

/// What a line shows, what it showed before, and how far it has turned.
struct Turn<T> {
    now: T,
    was: Option<T>,
    since: Instant,
    run: SpringValue,
}

/// A line that turns over when `shown` changes: the old one leaves upwards
/// as the new one comes up into its place. `draw` draws one, given how long
/// it has been there. It is as wide as the new one from the start.
pub fn turning<T: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    shown: T,
    line: f32,
    window: &mut Window,
    cx: &mut App,
    draw: impl Fn(&T, Duration, &mut Window, &mut App) -> AnyElement,
) -> AnyElement {
    let reduce = crate::style::theme(cx).reduce_motion;
    let first = shown.clone();
    let state = window.use_keyed_state(id, cx, |_, _| Turn {
        now: first,
        was: None,
        since: Instant::now(),
        run: SpringValue::at(merlin_theme::motion::waiting::words::roll(), 1.0),
    });
    let (was, since, t, moving) = state.update(cx, |turn, _| {
        if turn.now != shown {
            turn.was = Some(std::mem::replace(&mut turn.now, shown.clone()));
            turn.since = Instant::now();
            turn.run.jump(if reduce { 1.0 } else { 0.0 });
            turn.run.aim(1.0);
        }
        let t = turn.run.tick(Instant::now());
        if !turn.run.moving() {
            turn.was = None;
        }
        (turn.was.clone(), turn.since.elapsed(), t, turn.run.moving())
    });
    let new = draw(&shown, since, window, cx);
    let Some(was) = was.filter(|_| moving) else { return new };
    window.request_animation_frame();
    let old = draw(&was, since, window, cx);
    let seen = t.clamp(0.0, 1.0) as f32;
    let at = |shift: f64| pt((shift * REACH) as f32 * line);
    div()
        .relative()
        .min_h(pt(line))
        .child(div().absolute().left_0().max_w_full().top(at(-t)).opacity((1.0 - seen * 2.0).max(0.0)).child(old))
        .child(div().relative().top(at(1.0 - t)).opacity(seen).child(new))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn still(words: &str) -> Part {
        Part::Still(words.to_owned())
    }

    fn turns(from: &str, to: &str) -> Part {
        Part::Turns { from: from.to_owned(), to: to.to_owned() }
    }

    #[test]
    fn only_the_digits_that_change_turn() {
        assert_eq!(parts("3 of 12", "4 of 12"), (vec![turns("3", "4"), still(" of 12")], true));
        assert_eq!(parts("110%", "125%"), (vec![still("1"), turns("10", "25"), still("%")], true));
        assert_eq!(parts("100%", "90%"), (vec![turns("10", "9"), still("0%")], false));
        assert_eq!(parts("9", "10"), (vec![turns("9", "10")], true));
        assert_eq!(parts("2 of 12", "1 of 3"), (vec![turns("2", "1"), still(" of "), turns("12", "3")], false));
    }

    #[test]
    fn other_words_turn_whole() {
        assert_eq!(parts("3 of 12", "No matches"), (vec![turns("3 of 12", "No matches")], true));
        assert_eq!(parts("99", "99+").0, vec![turns("99", "99+")]);
    }
}

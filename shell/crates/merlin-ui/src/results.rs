//! Results that keep their place while the answer changes with every letter.
//! A row is known by what it leads to, not by its number: one that is still
//! there glides to its new place, one that isn't fades where it was, and a
//! new one comes in after it. What is lit is a place in the list and never
//! travels with a row ([`crate::highlight::Highlight::at_once`]).

use std::time::Instant;

use gpui::{AnyElement, App, DispatchPhase, ElementId, MouseMoveEvent, Pixels, Point, Window, canvas, div, prelude::*};
use merlin_theme::motion::{curve, lists::results as motion};
use merlin_theme::tokens::lists::RESULT_RISES;

use crate::leaving::Ghost;
use crate::motion::SpringValue;
use crate::style::{pt, theme};

/// How a row stands to its place in the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// Points below it.
    pub shift: f32,
    pub opacity: f32,
    /// How much of its words are on the place that is lit.
    pub lit: f32,
    /// The rows have moved since the pointer has: what lies under it now
    /// isn't what it was brought to.
    pub calm: bool,
}

impl Stand {
    /// In its place, which is the one that is lit, or isn't.
    pub fn still(lit: bool) -> Self {
        Self { shift: 0.0, opacity: 1.0, lit: if lit { 1.0 } else { 0.0 }, calm: false }
    }
}

/// How much of a row's height its words take.
const WORDS: f64 = 0.43;

/// How much of the words of a row `away` from the place that is lit are on
/// it, for rows `step` points high.
fn on_the_light(away: f64, step: f64) -> f64 {
    if step <= 0.0 { 0.0 } else { ((0.5 + WORDS / 2.0 - away.abs() / step) / WORDS).clamp(0.0, 1.0) }
}

#[derive(Debug)]
struct Row<K, T> {
    /// What it leads to, and how many before it lead there too.
    key: (K, usize),
    item: T,
    top: SpringValue,
    came: Option<Instant>,
}

impl<K, T> Row<K, T> {
    /// How much of it is there, 0 to 1, and whether that is settled.
    fn there(&self, now: Instant) -> (f64, bool) {
        let Some(came) = self.came else { return (1.0, true) };
        let since = now.duration_since(came).saturating_sub(motion::AFTER);
        let share = (since.as_secs_f64() / motion::COMES.as_secs_f64()).min(1.0);
        (curve::SLIDE.ease(share), share >= 1.0)
    }
}

#[derive(Debug)]
struct Gone<T> {
    item: T,
    top: f64,
    opacity: f64,
    since: Instant,
}

/// The rows of one list, from one answer to the next.
#[derive(Debug)]
struct Shuffle<K, T> {
    rows: Vec<Row<K, T>>,
    gone: Vec<Gone<T>>,
    /// Where the pointer lay as they last changed, until it moves.
    pointer: Option<Point<Pixels>>,
}

impl<K, T> Default for Shuffle<K, T> {
    fn default() -> Self {
        Self { rows: Vec::new(), gone: Vec::new(), pointer: None }
    }
}

impl<K: PartialEq, T: Clone + PartialEq> Shuffle<K, T> {
    /// Takes in an answer, its rows `step` points apart. The first is simply
    /// there, and so is every one with Reduce Motion.
    fn take(&mut self, answer: &[T], key: impl Fn(&T) -> K, step: f64, reduce: bool, pointer: Point<Pixels>, now: Instant) {
        if self.rows.len() == answer.len() && self.rows.iter().map(|row| &row.item).eq(answer) {
            return;
        }
        if reduce || answer.is_empty() {
            *self = Self::default();
        }
        let mut before = std::mem::take(&mut self.rows);
        let (first, was) = (before.is_empty(), before.len());
        let mut moved = was != answer.len();
        for (index, item) in answer.iter().enumerate() {
            let (key, place) = (key(item), index as f64 * step);
            let alike = self.rows.iter().filter(|row| row.key.0 == key).count();
            let key = (key, alike);
            let row = match before.iter().position(|row| row.key == key) {
                Some(at) => {
                    let mut row = before.remove(at);
                    moved |= row.top.target() != place;
                    row.top.aim(place);
                    Row { item: item.clone(), ..row }
                }
                None => {
                    moved = true;
                    let top = SpringValue::at(motion::glides(), place);
                    Row { key, item: item.clone(), top, came: (!first).then_some(now) }
                }
            };
            self.rows.push(row);
        }
        self.gone.extend(before.into_iter().map(|row| {
            let opacity = row.there(now).0;
            Gone { top: row.top.value(), opacity, since: now, item: row.item }
        }));
        if moved && !first {
            self.pointer = Some(pointer);
        }
    }

    /// How its rows stand now that the place `lit` is, and whether any is
    /// still on its way.
    fn stand(&mut self, step: f64, lit: Option<usize>, pointer: Point<Pixels>, now: Instant) -> (Results<T>, bool) {
        let light = |top: f64| lit.map_or(0.0, |lit| on_the_light(top - lit as f64 * step, step)) as f32;
        self.pointer = self.pointer.filter(|at| *at == pointer);
        let calm = self.pointer.is_some();
        self.gone.retain(|row| now.duration_since(row.since) < motion::GOES);
        let mut moving = !self.gone.is_empty();
        let stands = self.rows.iter_mut().enumerate().map(|(index, row)| {
            let top = row.top.tick(now);
            let (there, settled) = row.there(now);
            moving |= !settled || row.top.moving();
            let top = top + f64::from(RESULT_RISES) * (1.0 - there);
            Stand { shift: (top - index as f64 * step) as f32, opacity: there as f32, lit: light(top), calm }
        });
        let stands = stands.collect();
        let gone = self.gone.iter().map(|row| {
            let share = now.duration_since(row.since).as_secs_f64() / motion::GOES.as_secs_f64();
            let opacity = row.opacity * (1.0 - curve::EXIT.ease(share.min(1.0)));
            (row.item.clone(), Stand { shift: row.top as f32, opacity: opacity as f32, lit: light(row.top), calm: true })
        });
        (Results { stands, gone: gone.collect(), last: Vec::new(), pointer: self.pointer }, moving)
    }
}

/// How a list's rows stand this frame, with those on their way out.
#[derive(Clone, Debug)]
pub struct Results<T> {
    stands: Vec<Stand>,
    gone: Vec<(T, Stand)>,
    last: Vec<T>,
    pointer: Option<Point<Pixels>>,
}

impl<T> Results<T> {
    /// The last answer's rows, while there is no newer one.
    pub fn last(&self) -> &[T] {
        &self.last
    }

    pub fn stand(&self, index: usize) -> Stand {
        self.stands.get(index).copied().unwrap_or(Stand::still(false))
    }

    /// The rows that are no longer in the answer. They stand from the list's
    /// own top.
    pub fn gone(&self) -> &[(T, Stand)] {
        &self.gone
    }

    /// The list's `rows`, with those that are `gone` behind them. These hang
    /// on the first, so whatever scrolls and measures the list sees only the
    /// rows there are.
    pub fn list(&self, rows: Vec<AnyElement>, gone: Vec<AnyElement>) -> Vec<AnyElement> {
        let mut rows = rows.into_iter();
        let Some(first) = rows.next() else { return Vec::new() };
        if gone.is_empty() && self.pointer.is_none() {
            return std::iter::once(first).chain(rows).collect();
        }
        let gone = gone.into_iter().map(|row| div().absolute().top_0().left_0().w_full().child(Ghost::new(true, row)));
        let first = div().relative().flex_none().children(gone).children(self.pointer.map(until_it_moves)).child(first);
        std::iter::once(first.into_any_element()).chain(rows).collect()
    }
}

/// Draws the list again once the pointer has left `at`.
fn until_it_moves(at: Point<Pixels>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            let view = window.current_view();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && event.position != at {
                    cx.notify(view);
                }
            });
        },
    )
    .absolute()
}

/// How the rows of `answer` stand, each `step` points high and known by its
/// `key`, with the place `lit`. Without an answer they are the last one's: it
/// is out of date, or the list is on its way out.
pub fn use_results<K: PartialEq + 'static, T: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    answer: Option<&[T]>,
    key: impl Fn(&T) -> K,
    step: f32,
    lit: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) -> Results<T> {
    let (reduce, step) = (theme(cx).reduce_motion, f64::from(f32::from(pt(step))));
    let (pointer, now) = (window.mouse_position(), Instant::now());
    let shuffle = window.use_keyed_state(id, cx, |_, _| Shuffle::<K, T>::default());
    let (results, moving) = shuffle.update(cx, |shuffle, _| {
        let Some(answer) = answer else {
            let (mut results, moving) = shuffle.stand(step, lit, pointer, now);
            results.last.extend(shuffle.rows.iter().map(|row| row.item.clone()));
            return (results, moving);
        };
        shuffle.take(answer, key, step, reduce, pointer, now);
        shuffle.stand(step, lit, pointer, now)
    });
    if moving {
        window.request_animation_frame();
    }
    results
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{point, px};

    use super::*;

    const STEP: f64 = 40.0;

    fn take(list: &mut Shuffle<&'static str, &'static str>, answer: &[&'static str], now: Instant) {
        list.take(answer, |row| *row, STEP, false, point(px(5.0), px(5.0)), now);
    }

    fn stand(list: &mut Shuffle<&'static str, &'static str>, now: Instant) -> Results<&'static str> {
        list.stand(STEP, Some(0), point(px(5.0), px(5.0)), now).0
    }

    #[test]
    fn the_rows_that_stay_glide_and_can_turn_round_half_way() {
        let (mut list, start) = (Shuffle::default(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        take(&mut list, &["a", "b", "c"], at(0));
        assert!(!list.stand(STEP, None, Point::default(), at(0)).1, "the first answer is simply there");
        take(&mut list, &["c", "a"], at(10));
        let first = stand(&mut list, at(10));
        // "c" comes up two places, "a" goes down one, and "b" is on its way out.
        assert!(first.stand(0).shift > 60.0 && first.stand(1).shift < -30.0);
        assert_eq!(first.gone().iter().map(|(row, stand)| (*row, stand.shift)).collect::<Vec<_>>(), [("b", 40.0)]);
        let mut ms = 10;
        let mut last = first.stand(0).shift;
        while ms < 100 {
            ms += 8;
            let now = stand(&mut list, at(ms)).stand(0).shift;
            assert!(now <= last && now >= 0.0, "it never goes past its place");
            last = now;
        }
        assert!(stand(&mut list, at(ms)).gone().is_empty(), "gone after 80 ms");
        // Turned round, it sets off from where it is.
        take(&mut list, &["a", "b", "c"], at(ms));
        let back = stand(&mut list, at(ms)).stand(2).shift;
        assert!((f64::from(back) - (f64::from(last) - 2.0 * STEP)).abs() < 6.0, "{back} after {last}");
        for _ in 0..200 {
            ms += 8;
            stand(&mut list, at(ms));
        }
        let (rest, moving) = list.stand(STEP, None, Point::default(), at(ms));
        assert!(!moving);
        assert!((0..3).all(|row| rest.stand(row).shift.abs() < 0.1 && rest.stand(row).opacity == 1.0));
    }

    #[test]
    fn a_new_row_waits_for_the_old_one_then_rises() {
        let (mut list, start) = (Shuffle::default(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        take(&mut list, &["a", "b"], at(0));
        take(&mut list, &["a", "c"], at(100));
        let early = stand(&mut list, at(140));
        assert_eq!((early.stand(1).opacity, early.stand(1).shift), (0.0, RESULT_RISES));
        assert!(early.gone()[0].1.opacity < 1.0);
        let later = stand(&mut list, at(200)).stand(1);
        assert!(later.opacity > 0.4 && later.shift < RESULT_RISES && later.shift > 0.0);
        assert_eq!(stand(&mut list, at(320)).stand(1), Stand { calm: true, ..Stand::still(false) });
    }

    #[test]
    fn words_take_the_ink_of_the_place_they_pass() {
        let (mut list, now) = (Shuffle::default(), Instant::now());
        take(&mut list, &["a", "b", "c", "d"], now);
        assert_eq!((0..4).map(|row| stand(&mut list, now).stand(row).lit).collect::<Vec<_>>(), [1.0, 0.0, 0.0, 0.0]);
        // "d" is to be first, and isn't there yet; "a" goes from where it was.
        take(&mut list, &["d", "b"], now);
        let first = stand(&mut list, now);
        assert_eq!((first.stand(0).lit, first.gone()[0].1.lit), (0.0, 1.0));
        assert_eq!((on_the_light(0.0, STEP), on_the_light(STEP, STEP)), (1.0, 0.0));
        assert!((on_the_light(STEP / 2.0, STEP) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn two_rows_that_lead_to_the_same_are_two_rows() {
        let (mut list, now) = (Shuffle::default(), Instant::now());
        take(&mut list, &["a", "a", "b"], now);
        take(&mut list, &["b", "a", "a"], now);
        assert!(stand(&mut list, now).gone().is_empty());
        assert_eq!(list.rows.iter().map(|row| row.key).collect::<Vec<_>>(), [("b", 0), ("a", 0), ("a", 1)]);
    }

    #[test]
    fn a_pointer_that_lies_still_picks_nothing_until_it_moves() {
        let (mut list, now) = (Shuffle::default(), Instant::now());
        let (here, there) = (point(px(5.0), px(5.0)), point(px(6.0), px(5.0)));
        take(&mut list, &["a", "b"], now);
        assert!(!stand(&mut list, now).stand(0).calm, "nothing has moved yet");
        take(&mut list, &["b", "a"], now);
        assert!(list.stand(STEP, None, here, now).0.stand(0).calm);
        assert!(!list.stand(STEP, None, there, now).0.stand(0).calm);
        assert!(!list.stand(STEP, None, here, now).0.stand(0).calm, "it has been moved, wherever it is now");
    }

    #[test]
    fn nothing_moves_with_reduce_motion_or_from_an_empty_list() {
        let (mut list, now) = (Shuffle::default(), Instant::now());
        let calm = |list: &mut Shuffle<_, _>, answer: &[&'static str], reduce| {
            list.take(answer, |row| *row, STEP, reduce, Point::default(), now);
            let (results, moving) = list.stand(STEP, None, Point::default(), now);
            !moving && results.gone().is_empty() && (0..answer.len()).all(|row| results.stand(row).shift == 0.0)
        };
        assert!(calm(&mut list, &["a", "b"], true));
        assert!(calm(&mut list, &["b", "c"], true));
        assert!(calm(&mut list, &[], false));
        assert!(calm(&mut list, &["c", "a"], false));
    }
}

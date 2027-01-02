//! A shortcut being chosen, shown as the keys it is made of. Five keycaps
//! unfold under its setting and go down with the real ones; the last key
//! drops into the empty cap. If it can't be used, the caps that are missing
//! hop, or those another app has shake their heads. If it can, its signs fly
//! together into the setting's button and the caps fold away.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{AnyElement, App, AvailableSpace, Div, ElementId, SharedString, Window, canvas, div, point, prelude::*, size};
use merlin_state::hot_key::Held;
use merlin_theme::chrome::menu_ink;
use merlin_theme::motion::controls::keys as motion;
use merlin_theme::motion::{curve, spring};
use merlin_theme::tokens::{controls as shape, geometry};
use merlin_theme::{Rgba, Role, Theme};

use crate::button::{ButtonSize, frame_probe};
use crate::leaving::Ghost;
use crate::motion::{SpringValue, use_since, use_spring};
use crate::popover::Frame;
use crate::style::{TextVariant, Tokens, Weight, color, pt, text, text_size_width};

/// Control, Option, Shift and Command, and the last key.
const CAPS: usize = 5;
const LAST: usize = CAPS - 1;

/// What became of the last key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// With these held it is the shortcut now.
    Chosen,
    /// More has to be held with it.
    TooFew,
    /// Another app has it.
    Taken,
}

/// A shortcut being typed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Typing {
    /// What is held down.
    pub held: Held,
    /// What is on the last key, and what became of it.
    pub last: Option<(SharedString, Answer)>,
    /// Counts the keys typed, so the same one again is another.
    pub count: u64,
}

/// A cap between frames.
#[derive(Debug)]
struct Cap {
    rises: SpringValue,
    sinks: SpringValue,
    lights: SpringValue,
}

/// The last key that was typed.
#[derive(Clone, Debug)]
struct Typed {
    name: SharedString,
    answer: Answer,
    held: Held,
    at: Instant,
}

/// Where the signs are: on the caps, on the caps as they left, and in the
/// button.
#[derive(Debug, Default)]
struct Places {
    caps: [Frame; CAPS],
    left: Vec<Frame>,
    button: Vec<Option<Frame>>,
}

/// The caps between frames.
#[derive(Debug)]
struct Board {
    room: SpringValue,
    caps: [Cap; CAPS],
    pops: SpringValue,
    open: bool,
    opened: Option<Instant>,
    count: u64,
    typed: Option<Typed>,
    signs: Vec<SpringValue>,
    places: Rc<RefCell<Places>>,
}

/// Whether each cap belongs to what is held, and to the last key.
fn parts(held: Held, last: bool) -> [bool; CAPS] {
    let each = held.each().map(|(on, ..)| on);
    std::array::from_fn(|cap| if cap == LAST { last } else { each[cap] })
}

/// How far over its time `cap` is, which is the `turn`th to move.
fn part(since: Duration, turn: u32, length: Duration) -> Option<f64> {
    let since = since.checked_sub(motion::ANSWERS + motion::APART * turn)?;
    let part = since.as_secs_f64() / length.as_secs_f64();
    (part < 1.0).then_some(part)
}

/// How far to the side and up each cap is while it says no.
fn no(typed: &Typed, since: Duration) -> [(f32, f32); CAPS] {
    let on = parts(typed.held, true);
    let mut turn = 0;
    std::array::from_fn(|cap| {
        let moves = match typed.answer {
            Answer::Chosen => false,
            Answer::TooFew => !on[cap],
            Answer::Taken => on[cap],
        };
        if !moves {
            return (0.0, 0.0);
        }
        let own = turn;
        turn += 1;
        if typed.answer == Answer::Taken {
            let Some(t) = part(since, own, motion::SWAYS) else { return (0.0, 0.0) };
            let swing = (t * std::f64::consts::TAU * motion::SWAY_TURNS).sin();
            return ((swing * motion::SWAY * (1.0 - t)) as f32, 0.0);
        }
        let Some(t) = part(since, own, motion::HOPS) else { return (0.0, 0.0) };
        let hop = (t * std::f64::consts::TAU).sin().abs();
        (0.0, (hop * motion::HOP * (1.0 - t)) as f32)
    })
}

impl Board {
    fn new(count: u64) -> Self {
        let cap = || Cap {
            rises: SpringValue::at(motion::rises(), 0.0),
            sinks: SpringValue::at(spring::release(), 0.0),
            lights: SpringValue::at(motion::lights(), 0.0),
        };
        Self {
            room: SpringValue::at(motion::room(), 0.0),
            caps: std::array::from_fn(|_| cap()),
            pops: SpringValue::at(spring::pop(), 1.0),
            open: false,
            opened: None,
            count,
            typed: None,
            signs: Vec::new(),
            places: Rc::default(),
        }
    }

    fn step(&mut self, open: bool, typing: &Typing, reduce: bool, now: Instant) -> (Keycaps, bool) {
        if open && !std::mem::replace(&mut self.open, open) {
            // Another shortcut is begun on empty caps.
            self.typed = None;
            self.signs.clear();
        }
        self.open = open;
        if typing.count != self.count {
            self.count = typing.count;
            self.signs.clear();
            self.typed = typing.last.clone().map(|(name, answer)| Typed { name, answer, held: typing.held, at: now });
            self.pops.jump(motion::POPS_FROM);
            self.pops.aim(1.0);
        }
        let since = self.typed.as_ref().map(|typed| now.duration_since(typed.at));
        let chosen = self.typed.as_ref().is_some_and(|typed| typed.answer == Answer::Chosen);
        // A shortcut that is taken stays on its caps a moment, then leaves.
        let stays = chosen && !reduce && since.is_some_and(|since| since < motion::LEAVES);
        if chosen && !stays && self.signs.is_empty() && !reduce {
            let on = parts(self.typed.as_ref().map(|typed| typed.held).unwrap_or_default(), true);
            let mut places = self.places.borrow_mut();
            places.left = (0..CAPS).filter(|cap| on[*cap]).map(|cap| places.caps[cap]).collect();
            self.signs = places.left.iter().map(|_| SpringValue::at(motion::flies(), 0.0)).collect();
        }
        if !chosen && since.is_some_and(|since| since >= motion::FORGETS) {
            self.typed = None;
        }

        let shown = open || stays;
        self.opened = shown.then(|| self.opened.unwrap_or(now));
        let up = self.opened.map(|opened| now.duration_since(opened));
        let typed = self.typed.as_ref().filter(|_| shown);
        // While it waits to leave, the caps stay as they were.
        let held = if stays { typed.map(|typed| typed.held) } else { open.then_some(typing.held) };
        let on = parts(held.unwrap_or_default(), typed.is_some());
        let mut moving = stays || (open && self.typed.is_some());
        self.room.aim(if shown { 1.0 } else { 0.0 });
        for (index, cap) in self.caps.iter_mut().enumerate() {
            let sets_off = motion::FIRST + motion::NEXT * index as u32;
            let rises = up.is_some_and(|up| reduce || up >= sets_off);
            moving |= shown && !rises;
            cap.rises.aim(if rises { 1.0 } else { 0.0 });
            cap.lights.aim(if on[index] { 1.0 } else { 0.0 });
            let spring = if on[index] { motion::sinks() } else { spring::release() };
            cap.sinks.aim_on(spring, if on[index] { 1.0 } else { 0.0 });
        }
        let flown = since.map(|since| since.saturating_sub(motion::LEAVES)).unwrap_or_default();
        // The one nearest to the button goes first, so none has to pass another.
        for (turn, sign) in self.signs.iter_mut().rev().enumerate() {
            if flown >= motion::SIGN_NEXT * turn as u32 {
                sign.aim(1.0);
            } else {
                moving = true;
            }
        }
        let caps = self.caps.iter_mut().flat_map(|cap| [&mut cap.rises, &mut cap.sinks, &mut cap.lights]);
        for value in caps.chain([&mut self.room, &mut self.pops]).chain(&mut self.signs) {
            if reduce {
                value.jump(value.target());
            }
            value.tick(now);
            moving |= value.moving();
        }
        // The signs that are in the air are on no cap.
        let gone = !self.signs.is_empty();
        let flies: Vec<f64> = self.signs.iter().map(SpringValue::value).collect();
        let landed = self.signs.iter().all(|sign| sign.value() == 1.0 && !sign.moving());
        if gone && landed && self.room.value() == 0.0 {
            self.signs.clear();
            self.typed = None;
        }
        let says = self.typed.as_ref().zip(since).filter(|_| !reduce);
        let says = says.map_or([(0.0, 0.0); CAPS], |(typed, since)| no(typed, since));
        let last = self.typed.as_ref().filter(|_| !gone).map(|typed| typed.name.clone());
        let caps = std::array::from_fn(|index| Drawn {
            rises: self.caps[index].rises.value() as f32,
            sinks: self.caps[index].sinks.value().clamp(-0.3, 1.1) as f32,
            lights: self.caps[index].lights.value().clamp(0.0, 1.0) as f32,
            aside: says[index].0,
            hops: says[index].1,
            sign: !gone,
        });
        let keycaps = Keycaps {
            room: self.room.value().clamp(0.0, 1.0) as f32,
            caps,
            last,
            pops: self.pops.value().max(0.0) as f32,
            stays,
            flies: if landed { Vec::new() } else { flies },
            places: self.places.clone(),
        };
        (keycaps, moving && !reduce)
    }
}

/// A cap this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Drawn {
    rises: f32,
    sinks: f32,
    lights: f32,
    aside: f32,
    hops: f32,
    /// Its sign is on it.
    sign: bool,
}

/// The caps this frame.
#[derive(Clone, Debug)]
pub struct Keycaps {
    room: f32,
    caps: [Drawn; CAPS],
    last: Option<SharedString>,
    pops: f32,
    stays: bool,
    flies: Vec<f64>,
    places: Rc<RefCell<Places>>,
}

/// The caps for what is being typed, while it is `open` and until they have
/// folded away.
pub fn use_keycaps(
    id: impl Into<ElementId>,
    open: bool,
    typing: &Typing,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> Keycaps {
    let count = typing.count;
    let board = window.use_keyed_state(id, cx, |_, _| Board::new(count));
    let (keycaps, moving) = board.update(cx, |board, _| board.step(open, typing, reduce, Instant::now()));
    if moving {
        window.request_animation_frame();
    }
    keycaps
}

/// How strongly `words` show, which come in when they change.
fn arriving(id: impl Into<ElementId>, words: &SharedString, reduce: bool, window: &mut Window, cx: &mut App) -> f32 {
    let since = use_since(id, words.clone(), true, window, cx).filter(|_| !reduce);
    let shown = since.map_or(1.0, |since| curve::SLIDE.ease((since.as_secs_f64() / motion::WORDS.as_secs_f64()).min(1.0)));
    if shown < 1.0 {
        window.request_animation_frame();
    }
    shown as f32
}

/// The line under the setting's name: what to do, or why that can't be it.
/// It keeps the room of `usual`, so the row stays as tall as it was.
pub fn sentence(
    id: impl Into<ElementId>,
    words: impl Into<SharedString>,
    usual: impl Into<SharedString>,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (id, words, usual) = (id.into(), words.into(), usual.into());
    let shown = arriving((id.clone(), "words"), &words, theme.reduce_motion, window, cx);
    let line = |words: SharedString| text(words, TextVariant::Label, Some(Role::TextSecondary), theme).weight(Weight::Regular);
    if words == usual {
        return line(words).opacity(shown).into_any_element();
    }
    let room = div().id((id, "room")).aria_hidden(true).invisible().child(line(usual));
    let said = div().absolute().top_0().left_0().right_0().opacity(shown).child(line(words));
    div().relative().child(room).child(said).into_any_element()
}

impl Keycaps {
    /// A shortcut was taken and is still on its caps, so its button waits.
    pub fn stays(&self) -> bool {
        self.stays
    }

    /// Nothing is on its way to the button.
    pub fn landed(&self) -> bool {
        !self.stays && self.flies.is_empty()
    }

    /// The row of caps, as far as it is unfolded. It only shows what is
    /// pressed, so VoiceOver leaves it out.
    pub fn row(&self, theme: &Theme) -> Option<AnyElement> {
        if self.room == 0.0 {
            return None;
        }
        let legends = Held::default().each();
        let caps = (0..CAPS).map(|index| {
            let (sign, name) = match legends.get(index) {
                Some((_, name, sign)) => (Some(SharedString::from(*sign)), *name),
                None => (self.last.clone(), "key"),
            };
            self.cap(index, sign, name, theme)
        });
        let line = div().absolute().top_0().left_0().right_0().h(pt(geometry::HAIRLINE / 2.0)).fill(Role::BorderSubtle, theme);
        let caps = div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(pt(shape::KEYS))
            .pt(pt(shape::KEYS_TOP))
            .flex()
            .flex_row()
            .items_start()
            .justify_center()
            .gap(pt(shape::KEY_GAP))
            .children(caps);
        let row = div().relative().flex_none().w_full().h(pt(shape::KEYS * self.room)).overflow_hidden();
        Some(row.id("keycaps").aria_hidden(true).child(line).child(caps).into_any_element())
    }

    fn cap(&self, index: usize, sign: Option<SharedString>, name: &'static str, theme: &Theme) -> Div {
        let drawn = self.caps[index];
        let wide = if index == LAST { shape::KEY_LAST } else { shape::KEY.0 };
        let (size, line) = shape::SIGN;
        let colors = &theme.colors;
        // The last one is an empty place until a key drops into it.
        let solid = if index == LAST { drawn.lights } else { 1.0 };
        let face = colors.get(Role::FillControl).towards(colors.get(Role::Accent), drawn.lights);
        let ink = colors.get(Role::TextPrimary).towards(menu_ink(theme), drawn.lights);
        let side = colors.get(Role::SurfaceCard).towards(colors.get(Role::TextPrimary), shape::KEY_SIDE_SHADE);
        let plate = || div().absolute().left_0().right_0().h(pt(shape::KEY.1)).rounded(pt(shape::KEY_ROUND));
        let small = if index == LAST && sign.is_none() { Role::TextTertiary } else { Role::TextPrimary };
        let small = colors.get(small).towards(menu_ink(theme), drawn.lights);
        let places = self.places.clone();
        let place = frame_probe(Rc::new(move |at: Frame, _: &mut Window, _: &mut App| places.borrow_mut().caps[index] = at));
        let sign = sign.filter(|_| drawn.sign).map(|sign| {
            text(sign, TextVariant::Body, None, theme)
                .text_size(pt(size))
                .line_height(pt(line))
                .weight(Weight::Medium)
                .text_color(color(ink))
                .whitespace_nowrap()
                .when(index == 0, |sign| sign.top(pt(shape::SIGN_LOWER)).relative())
                .when(index == LAST && self.pops != 1.0, |sign| sign.scale(self.pops))
        });
        div()
            .relative()
            .flex_none()
            .w(pt(wide))
            .h(pt(shape::KEY.1))
            .left(pt(drawn.aside))
            .top(pt(shape::KEY_SINKS * drawn.sinks + shape::KEY_RISES * (1.0 - drawn.rises) - drawn.hops))
            .opacity(drawn.rises.clamp(0.0, 1.0))
            .child(
                plate().top(pt(shape::KEY_SIDE * (1.0 - drawn.sinks.max(0.0)))).opacity(solid).bg(color(Rgba { a: 1.0, ..side })),
            )
            .child(plate().top_0().bg(color(colors.get(Role::SurfaceCard))).opacity(solid))
            .child(
                plate()
                    .top_0()
                    .bg(color(face.with_alpha(face.a * solid)))
                    .border(pt(geometry::HAIRLINE / if solid > 0.5 { 2.0 } else { 1.0 }))
                    .border_color(color(colors.get(Role::BorderDefault)))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(pt(geometry::HAIRLINE))
                    .child(div().relative().h(pt(line)).flex().items_center().justify_center().children(sign).child(place))
                    .child(text(name, TextVariant::Micro, None, theme).text_color(color(small))),
            )
    }

    /// What the button shows, and how wide that is now: `words`, or the
    /// shortcut sign by sign, each there once it has landed.
    #[allow(clippy::too_many_arguments, reason = "what it says and where")]
    pub fn face(
        &self,
        id: impl Into<ElementId>,
        words: &SharedString,
        signs: &[String],
        size: ButtonSize,
        theme: &Theme,
        window: &mut Window,
        cx: &mut App,
    ) -> (AnyElement, f32) {
        let id = id.into();
        let (_, _, variant) = size.shape();
        let wide = |content: &SharedString, window: &Window| {
            text_size_width(content, variant, Weight::Medium, variant.style().size, window)
        };
        let word = |content: SharedString| text(content, variant, None, theme).weight(Weight::Medium).whitespace_nowrap();
        let reduce = theme.reduce_motion;
        let own = if signs.is_empty() {
            wide(words, window)
        } else {
            let each = signs.iter().map(|sign| wide(&sign.clone().into(), window).max(shape::SIGN_ROOM));
            each.sum::<f32>() + shape::SIGN_GAP * (signs.len() - 1) as f32
        };
        let width = use_spring((id.clone(), "width"), motion::button(), f64::from(own.ceil()), reduce, window, cx) as f32;
        let shown = arriving((id, "words"), words, reduce, window, cx);
        let face = if signs.is_empty() {
            word(words.clone()).opacity(shown).into_any_element()
        } else {
            let each = signs.iter().enumerate().map(|(index, sign)| {
                let places = self.places.clone();
                let place = frame_probe(Rc::new(move |at: Frame, _: &mut Window, _: &mut App| {
                    let button = &mut places.borrow_mut().button;
                    if button.len() <= index {
                        button.resize(index + 1, None);
                    }
                    button[index] = Some(at);
                }));
                let here = self.flies.get(index).is_none_or(|way| *way == 1.0);
                div()
                    .relative()
                    .min_w(pt(shape::SIGN_ROOM))
                    .flex()
                    .justify_center()
                    .opacity(if here { 1.0 } else { 0.0 })
                    .child(word(sign.clone().into()))
                    .child(place)
            });
            let signs = div().flex().flex_row().gap(pt(shape::SIGN_GAP)).children(each);
            // Without a flight, as at any other time, they come in like words.
            signs.opacity(if self.flies.is_empty() { shown } else { 1.0 }).into_any_element()
        };
        (face, width)
    }

    /// The signs between the caps and the button, over both. They are as
    /// large as they were on the caps and end as large as in the button.
    pub fn flight(&self, signs: &[String], button: ButtonSize, theme: &Theme) -> Option<AnyElement> {
        if self.flies.is_empty() {
            return None;
        }
        let (_, _, variant) = button.shape();
        let (places, flies) = (self.places.clone(), self.flies.clone());
        let words: Vec<Div> = signs
            .iter()
            .zip(&flies)
            .map(|(sign, way)| {
                let ink = menu_ink(theme).towards(theme.colors.get(Role::TextPrimary), (way * 3.0).clamp(0.0, 1.0) as f32);
                text(SharedString::from(sign.clone()), variant, None, theme)
                    .weight(Weight::Medium)
                    .whitespace_nowrap()
                    .text_color(color(ink))
            })
            .collect();
        let larger = shape::SIGN.0 / variant.style().size;
        let flight = canvas(
            move |_, window, cx| {
                let places = places.borrow();
                let ends = places.left.iter().zip(places.button.iter().flatten());
                let mut drawn = Vec::new();
                for ((word, way), (from, to)) in words.into_iter().zip(flies).zip(ends) {
                    if way == 1.0 {
                        continue;
                    }
                    let mix = |a: f32, b: f32| a + (b - a) * way as f32;
                    let middle = |at: &Frame| (at.x + at.width / 2.0, at.y + at.height / 2.0);
                    let (a, b) = (middle(from), middle(to));
                    let (wide, tall) = (to.width.max(shape::SIGN_ROOM) * 2.0, to.height);
                    let at = point(pt(mix(a.0, b.0) - wide / 2.0), pt(mix(a.1, b.1) - tall / 2.0));
                    let word = div().size_full().flex().items_center().justify_center().scale(mix(larger, 1.0)).child(word);
                    let mut word = Ghost::new(true, word).into_any_element();
                    word.prepaint_as_root(at, size(pt(wide), pt(tall)).map(AvailableSpace::Definite), window, cx);
                    drawn.push(word);
                }
                drawn
            },
            |_, drawn, window, cx| {
                for mut word in drawn {
                    word.paint(window, cx);
                }
            },
        );
        Some(flight.absolute().into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: Held = Held { control: true, option: true, shift: false, command: false };

    fn run(board: &mut Board, open: bool, typing: &Typing, from: Instant, ms: std::ops::RangeInclusive<u64>) -> Vec<Keycaps> {
        ms.step_by(8).map(|ms| board.step(open, typing, false, from + Duration::from_millis(ms)).0).collect()
    }

    fn typed(held: Held, answer: Answer, count: u64) -> Typing {
        Typing { held, last: Some(("M".into(), answer)), count }
    }

    #[test]
    fn the_caps_rise_one_after_another_and_go_down_with_their_keys() {
        let (mut board, now) = (Board::new(0), Instant::now());
        let early = run(&mut board, true, &Typing::default(), now, 0..=104).pop().unwrap();
        assert!(early.room > 0.1 && early.caps[0].rises > early.caps[1].rises && early.caps[4].rises == 0.0);
        let all = run(&mut board, true, &Typing::default(), now, 112..=1000).pop().unwrap();
        assert!(all.room == 1.0 && all.caps.iter().all(|cap| cap.rises > 0.99 && cap.sinks == 0.0));
        let down = run(&mut board, true, &Typing { held: TWO, ..Typing::default() }, now, 1008..=1200).pop().unwrap();
        assert!(down.caps[0].sinks > 0.95 && down.caps[1].lights > 0.95 && down.caps[2].sinks == 0.0 && down.last.is_none());
    }

    #[test]
    fn the_ones_that_are_missing_hop_and_the_key_is_forgotten() {
        let (mut board, now) = (Board::new(3), Instant::now());
        run(&mut board, true, &Typing { count: 3, ..Typing::default() }, now, 0..=1000);
        let one = Held { option: true, ..Held::default() };
        let seen = run(&mut board, true, &typed(one, Answer::TooFew, 4), now, 1008..=1760);
        assert_eq!(seen[0].last.as_deref(), Some("M"));
        let highest = |cap: usize| seen.iter().map(|caps| caps.caps[cap].hops).fold(0.0, f32::max);
        assert!(highest(0) > 4.0 && highest(2) > 4.0 && highest(3) > 4.0);
        assert!(highest(1) == 0.0 && highest(4) == 0.0, "what is held stays down");
        assert!(seen.iter().all(|caps| caps.caps.iter().all(|cap| cap.aside == 0.0)));
        let after = run(&mut board, true, &typed(one, Answer::TooFew, 4), now, 1768..=1900).pop().unwrap();
        assert!(after.last.is_none() && after.room == 1.0);
    }

    #[test]
    fn what_another_app_has_shakes_its_head() {
        let (mut board, now) = (Board::new(0), Instant::now());
        let seen = run(&mut board, true, &typed(TWO, Answer::Taken, 1), now, 0..=700);
        let widest = |cap: usize| seen.iter().map(|caps| caps.caps[cap].aside.abs()).fold(0.0, f32::max);
        assert!(widest(0) > 2.0 && widest(1) > 2.0 && widest(4) > 2.0 && widest(2) == 0.0 && widest(3) == 0.0);
    }

    #[test]
    fn a_shortcut_that_is_taken_leaves_its_caps_for_the_button() {
        let (mut board, now) = (Board::new(0), Instant::now());
        run(&mut board, true, &Typing { held: TWO, ..Typing::default() }, now, 0..=1000);
        // Choosing it ends the typing at once, and the keys come up.
        let chosen = typed(TWO, Answer::Chosen, 1);
        let seen = run(&mut board, false, &chosen, now, 1008..=1296);
        assert!(seen.iter().all(|caps| caps.stays() && caps.room == 1.0 && caps.caps[0].sign));
        assert!(seen.last().unwrap().caps[1].sinks > 0.95, "they stay down until it leaves");
        let gone = run(&mut board, false, &chosen, now, 1312..=1400).pop().unwrap();
        assert!(!gone.stays() && gone.flies.len() == 3 && gone.flies[2] > gone.flies[0] && !gone.caps[0].sign);
        assert!(gone.room < 1.0 && !gone.landed());
        let end = run(&mut board, false, &chosen, now, 1408..=3000).pop().unwrap();
        assert!(end.landed() && end.room == 0.0 && end.flies.is_empty());
    }

    #[test]
    fn without_motion_it_only_lights_up() {
        let (mut board, now) = (Board::new(0), Instant::now());
        let (caps, moving) = board.step(true, &typed(TWO, Answer::Taken, 1), true, now);
        assert!(!moving && caps.room == 1.0 && caps.caps.iter().all(|cap| cap.rises == 1.0));
        assert!(caps.caps[0].lights == 1.0 && caps.caps.iter().all(|cap| cap.aside == 0.0));
        let (caps, _) = board.step(false, &typed(TWO, Answer::Chosen, 2), true, now);
        assert!(caps.landed() && caps.room == 0.0);
        // Begun again, nothing is left of the last one.
        let (caps, _) = board.step(true, &Typing { count: 2, ..Typing::default() }, true, now);
        assert!(caps.last.is_none() && caps.caps[LAST].lights == 0.0);
    }

    #[test]
    fn what_was_typed_before_it_was_drawn_isnt_played_again() {
        let (caps, _) = Board::new(7).step(false, &typed(TWO, Answer::Chosen, 7), false, Instant::now());
        assert!(caps.landed() && caps.last.is_none());
    }
}

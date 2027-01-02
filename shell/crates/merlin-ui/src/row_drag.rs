//! A row picked up out of its list, to be put down elsewhere in it or in a
//! folder. It lifts and stays under the pointer while the others make room.
//! Let go it settles into its place, or shrinks into the folder that takes
//! it. The list is laid out as ever: this says how far each row is from its
//! place, and what is drawn over it.

use std::collections::HashMap;
use std::time::Instant;

use gpui::{
    App, Bounds, DispatchPhase, HitboxBehavior, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Window,
    canvas, prelude::*,
};
use merlin_state::row_order::{Carried, Lanes};
use merlin_theme::motion::lists::order as motion;
use merlin_theme::motion::{Curve, curve, spring};
use merlin_theme::tokens::{lists as shape, space};

use crate::feel::Pace;
use crate::motion::SpringValue;

const TALL: f32 = shape::ROW;
const LANES: Lanes = Lanes { tall: TALL, place: shape::ORDER_PLACE, folder: shape::ORDER_FOLDER };

/// A row that has a place in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    pub key: String,
    /// Others can be dropped into it.
    pub folder: bool,
}

/// A row the pointer has come down on.
#[derive(Clone, Debug)]
pub struct Pressed<T> {
    pub key: String,
    pub what: T,
    pub at: Point<Pixels>,
    /// How far below the row's top that is.
    pub grip: f32,
}

/// What shows of the list: where its top is in the window, and how far down
/// the list that is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    pub top: f32,
    pub scrolled: f32,
}

/// Where a row was let go.
#[derive(Clone, Debug, PartialEq)]
pub enum Put<T> {
    /// Before this row, or at the end.
    Before(T, Option<String>),
    Into(T, String),
    /// Where it was.
    Back,
}

#[derive(Debug)]
enum Stage {
    Held,
    /// On its way to its place.
    Rests,
    /// Into the folder whose top is this far down the list.
    Goes {
        since: Instant,
        from: f32,
        to: f32,
        folder: String,
    },
}

#[derive(Debug)]
struct Lifted<T> {
    key: String,
    what: T,
    order: Vec<Seat>,
    carried: Carried,
    grip: f32,
    pointer: f32,
    pace: Pace,
    /// How far down the list its top is.
    down: SpringValue,
    lift: SpringValue,
    /// How far it has shrunk over a folder.
    small: SpringValue,
    stage: Stage,
}

/// How the row that is carried is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Aloft<T> {
    pub key: String,
    pub what: T,
    /// How far its top is down the list.
    pub down: f32,
    pub size: f32,
    pub strength: f32,
    /// How far it has lifted, for its shadow and the ground under it.
    pub lift: f32,
    /// It shrinks about its icon, into a folder.
    pub goes: bool,
    /// The pointer still has it.
    pub held: bool,
}

/// What a frame did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Beat {
    pub moving: bool,
    /// A row has just gone into this folder.
    pub landed: Option<String>,
}

/// The list's rows between frames.
#[derive(Debug)]
pub struct RowDrag<T> {
    hand: Option<Pressed<T>>,
    lifted: Option<Lifted<T>>,
    /// Rows on their way to another place, which is counted in rows.
    glides: HashMap<String, SpringValue>,
    /// Rows that have only just come.
    fresh: HashMap<String, Instant>,
    /// How strongly folders are lit, and how large their icons are.
    takes: HashMap<String, (SpringValue, SpringValue)>,
}

impl<T> Default for RowDrag<T> {
    fn default() -> Self {
        Self { hand: None, lifted: None, glides: HashMap::new(), fresh: HashMap::new(), takes: HashMap::new() }
    }
}

fn place(at: usize) -> SpringValue {
    SpringValue::at(motion::parts(), at as f64)
}

fn send(value: &mut SpringValue, to: f64, reduce: bool) {
    if reduce { value.jump(to) } else { value.aim(to) }
}

impl<T: Clone> RowDrag<T> {
    /// The button is down on a row that can be picked up.
    pub fn press(&mut self, pressed: Pressed<T>) {
        if !self.holds() {
            self.hand = Some(pressed);
        }
    }

    /// The pointer has a row.
    pub fn holds(&self) -> bool {
        self.lifted.as_ref().is_some_and(|lifted| matches!(lifted.stage, Stage::Held))
    }

    /// The button is down on a row, which may still be a click.
    pub fn pressed(&self) -> bool {
        self.hand.is_some()
    }

    /// The row that is drawn apart from the list.
    pub fn carries(&self, key: &str) -> bool {
        self.lifted.as_ref().is_some_and(|lifted| lifted.key == key)
    }

    /// Where the pointer is while it has a row, for a list that runs along.
    pub fn pointer(&self) -> Option<f32> {
        self.lifted.as_ref().filter(|lifted| matches!(lifted.stage, Stage::Held)).map(|lifted| lifted.pointer)
    }

    /// The pointer has come to `at`. Says whether it has a row. Once it has
    /// gone a little way it picks up the one it came down on, out of
    /// `order`; to the left it pushes the row aside instead.
    pub fn moves(&mut self, at: Point<Pixels>, order: impl FnOnce() -> Vec<Seat>, reduce: bool, now: Instant) -> bool {
        if let Some(lifted) = self.lifted.as_mut().filter(|lifted| matches!(lifted.stage, Stage::Held)) {
            lifted.pointer = at.y.into();
            lifted.pace.feed(at.y.into(), now);
            return true;
        }
        let Some(hand) = &self.hand else { return false };
        let (x, y) = (f32::from(at.x - hand.at.x), f32::from(at.y - hand.at.y));
        if x.hypot(y) <= space::XS {
            return false;
        }
        let Some(hand) = self.hand.take().filter(|_| x >= 0.0 || x.abs() <= y.abs()) else { return false };
        let order = order();
        let Some(from) = order.iter().position(|seat| seat.key == hand.key) else { return false };
        let mut lift = SpringValue::at(motion::lift(), 0.0);
        send(&mut lift, 1.0, reduce);
        self.lifted = Some(Lifted {
            key: hand.key,
            what: hand.what,
            order,
            carried: Carried::new(from),
            grip: hand.grip,
            pointer: at.y.into(),
            pace: Pace::start(at.y.into(), now),
            down: SpringValue::at(motion::parts(), f64::from(from as f32 * TALL)).resting_within(0.1, 2.0),
            lift,
            small: SpringValue::at(motion::takes(), 0.0),
            stage: Stage::Held,
        });
        true
    }

    /// Keeps the row that is held under the pointer, and the others out of
    /// its way. Says whether it has just come over a folder.
    pub fn follow(&mut self, view: View, reduce: bool) -> bool {
        let Some(lifted) = self.lifted.as_mut().filter(|lifted| matches!(lifted.stage, Stage::Held)) else { return false };
        let most = (lifted.order.len() - 1) as f32 * TALL;
        // The row stays near the list, the hand needn't: a folder at either
        // end takes what is right over it, and past that is a place too.
        let down = lifted.pointer - view.top + view.scrolled - lifted.grip;
        lifted.down.jump(f64::from(down.clamp(-shape::ORDER_PAST, most + shape::ORDER_PAST)));
        let folders: Vec<bool> = lifted.order.iter().map(|seat| seat.folder).collect();
        let before = lifted.carried;
        if !lifted.carried.follow(down + TALL / 2.0, LANES, &folders) {
            return false;
        }
        let into = lifted.carried.into;
        send(&mut lifted.small, f64::from(u8::from(into.is_some())), reduce);
        self.part(reduce);
        if before.into != into {
            let folder = |at: Option<usize>| at.and_then(|at| Some(self.lifted.as_ref()?.order[at].key.clone()));
            let (was, is) = (folder(before.into), folder(into));
            self.takes(was, false, reduce);
            self.takes(is, true, reduce);
        }
        into.is_some() && before.into != into
    }

    fn takes(&mut self, folder: Option<String>, takes: bool, reduce: bool) {
        let Some(folder) = folder else { return };
        let (lit, pop) = self.takes.entry(folder).or_insert_with(Self::unlit);
        send(lit, f64::from(u8::from(takes)), reduce);
        send(pop, if takes { motion::POPS } else { 1.0 }, reduce);
    }

    /// A folder's icon jumps from this size: something went in, or came out.
    pub fn jumps(&mut self, folder: &str, from: f64) {
        let (_, pop) = self.takes.entry(folder.to_owned()).or_insert_with(Self::unlit);
        pop.jump(from);
        pop.aim(1.0);
    }

    fn unlit() -> (SpringValue, SpringValue) {
        (SpringValue::at(motion::takes(), 0.0), SpringValue::at(spring::pop(), 1.0))
    }

    /// Sends every other row to the place it has while one is carried.
    fn part(&mut self, reduce: bool) {
        let Some(lifted) = &self.lifted else { return };
        for (rank, seat) in lifted.order.iter().enumerate() {
            let slot = lifted.carried.slot(rank);
            if rank != lifted.carried.from && (slot != rank || self.glides.contains_key(&seat.key)) {
                let glide = self.glides.entry(seat.key.clone()).or_insert_with(|| place(rank));
                send(glide, slot as f64, reduce);
            }
        }
    }

    /// The button is up. Says where the row was put, if one was held. The
    /// list takes on its new order at once; `moved` is told of it.
    pub fn let_go(&mut self, reduce: bool, now: Instant) -> Option<Put<T>> {
        self.hand = None;
        let lifted = self.lifted.as_mut().filter(|lifted| matches!(lifted.stage, Stage::Held))?;
        let (carried, speed) = (lifted.carried, lifted.pace.speed(now));
        let put = match carried.into {
            Some(folder) => {
                let rank = if folder > carried.from { folder - 1 } else { folder };
                let (from, to) = (lifted.down.value() as f32, rank as f32 * TALL);
                let folder = lifted.order[folder].key.clone();
                lifted.stage = Stage::Goes { since: now, from, to, folder: folder.clone() };
                Put::Into(lifted.what.clone(), folder)
            }
            None => {
                lifted.stage = Stage::Rests;
                lifted.down.aim(f64::from(carried.at as f32 * TALL));
                lifted.down.push(f64::from(speed));
                lifted.lift.aim(0.0);
                match carried.at == carried.from {
                    true => Put::Back,
                    false => {
                        let before = carried.before(lifted.order.len()).map(|row| lifted.order[row].key.clone());
                        Put::Before(lifted.what.clone(), before)
                    }
                }
            }
        };
        if reduce {
            self.rest();
        }
        Some(put)
    }

    /// It goes back to where it was. Says whether one was held.
    pub fn put_back(&mut self, reduce: bool) -> bool {
        self.hand = None;
        let Some(lifted) = self.lifted.as_mut().filter(|lifted| matches!(lifted.stage, Stage::Held)) else { return false };
        let into = lifted.carried.into.map(|folder| lifted.order[folder].key.clone());
        lifted.carried = Carried::new(lifted.carried.from);
        lifted.stage = Stage::Rests;
        lifted.down.aim(f64::from(lifted.carried.from as f32 * TALL));
        lifted.lift.aim(0.0);
        lifted.small.aim(0.0);
        self.part(reduce);
        self.takes(into, false, reduce);
        if reduce {
            self.rest();
        }
        true
    }

    /// Everything is where it belongs.
    fn rest(&mut self) {
        if let Some(Stage::Goes { folder, .. }) = self.lifted.take().map(|lifted| lifted.stage) {
            self.takes.remove(&folder);
        }
        self.glides.clear();
        self.fresh.clear();
    }

    /// The list was in the order of `old` and is in that of `new` now: its
    /// rows glide from where they were, and new ones fade in.
    pub fn moved(&mut self, old: &[String], new: &[String], reduce: bool, now: Instant) {
        if reduce {
            return;
        }
        let was: HashMap<&String, usize> = old.iter().enumerate().map(|(rank, key)| (key, rank)).collect();
        for (rank, key) in new.iter().enumerate() {
            if self.carries(key) {
                continue;
            }
            match (self.glides.get_mut(key), was.get(key)) {
                (Some(glide), _) => glide.aim(rank as f64),
                (None, Some(&was)) if was != rank => {
                    let mut glide = place(was);
                    glide.aim(rank as f64);
                    self.glides.insert(key.clone(), glide);
                }
                (None, None) => _ = self.fresh.insert(key.clone(), now),
                _ => {}
            }
        }
    }

    /// Once a frame, before the rows are drawn.
    pub fn frame(&mut self, now: Instant) -> Beat {
        let mut beat = Beat::default();
        let held = self.holds();
        if let Some(lifted) = &mut self.lifted {
            lifted.lift.tick(now);
            lifted.small.tick(now);
            let over = match &lifted.stage {
                Stage::Held => false,
                Stage::Rests => {
                    lifted.down.tick(now);
                    !lifted.down.moving() && !lifted.lift.moving()
                }
                Stage::Goes { since, folder, .. } => {
                    let over = now.saturating_duration_since(*since) >= motion::INTO;
                    beat.landed = over.then(|| folder.clone());
                    over
                }
            };
            if over {
                self.lifted = None;
            } else {
                beat.moving = true;
            }
        }
        if let Some(folder) = beat.landed.clone() {
            self.jumps(&folder, motion::LANDS);
            if let Some((lit, _)) = self.takes.get_mut(&folder) {
                lit.aim(0.0);
            }
        }
        for glide in self.glides.values_mut() {
            glide.tick(now);
        }
        self.glides.retain(|_, glide| held || glide.moving());
        for (lit, pop) in self.takes.values_mut() {
            lit.tick(now);
            pop.tick(now);
        }
        self.takes.retain(|_, (lit, pop)| lit.moving() || pop.moving() || lit.value() > 0.0);
        self.fresh.retain(|_, since| now.saturating_duration_since(*since) < motion::COMES);
        beat.moving |= self.glides.values().any(SpringValue::moving)
            || self.takes.values().any(|(lit, pop)| lit.moving() || pop.moving())
            || !self.fresh.is_empty();
        beat
    }

    /// How far row `rank` is from its place, and how strongly it shows.
    pub fn shift(&self, key: &str, rank: usize, now: Instant) -> (f32, f32) {
        let shift = self.glides.get(key).map_or(0.0, |glide| (glide.value() - rank as f64) as f32 * TALL);
        let strength = self.fresh.get(key).map_or(1.0, |since| {
            let along = now.saturating_duration_since(*since).as_secs_f64() / motion::COMES.as_secs_f64();
            curve::SLIDE.ease(along.min(1.0)) as f32
        });
        (shift, strength)
    }

    /// How strongly a folder is lit, 0 to 1, and how large its icon is.
    pub fn folder(&self, key: &str) -> (f32, f32) {
        self.takes.get(key).map_or((0.0, 1.0), |(lit, pop)| (lit.value().clamp(0.0, 1.0) as f32, pop.value() as f32))
    }

    /// The row that is carried, or on its way to where it was put.
    pub fn aloft(&self, now: Instant) -> Option<Aloft<T>> {
        let lifted = self.lifted.as_ref()?;
        let (lift, small) = (lifted.lift.value().max(0.0) as f32, lifted.small.value() as f32);
        let size = 1.0 + motion::LARGER * lift - motion::SMALLER * small;
        let (down, size, strength) = match lifted.stage {
            Stage::Goes { since, from, to, .. } => {
                let along = now.saturating_duration_since(since).as_secs_f64() / motion::INTO.as_secs_f64();
                let t = Curve::SinInOut.ease(along.min(1.0)) as f32;
                let size = size + (motion::INTO_SIZE - size) * t;
                (from + (to - from) * t, size, ((1.0 - t) * motion::INTO_FADES).min(1.0))
            }
            _ => (lifted.down.value() as f32, size, 1.0),
        };
        Some(Aloft {
            key: lifted.key.clone(),
            what: lifted.what.clone(),
            down,
            size,
            strength,
            lift: lift.min(1.0),
            goes: matches!(lifted.stage, Stage::Goes { .. }),
            held: matches!(lifted.stage, Stage::Held),
        })
    }
}

/// Hears the pointer for a list whose rows can be picked up; it goes over
/// the list, after it. `on_press` is told where the button came down and
/// where the list is. `on_move` says whether the pointer has a row, which
/// then is all it does, and `on_end` is told of the button let go (or lost)
/// and says whether that was the end of a drag.
pub fn drag_area(
    on_press: impl Fn(Point<Pixels>, Bounds<Pixels>, &mut Window, &mut App) + 'static,
    on_move: impl Fn(Point<Pixels>, &mut Window, &mut App) -> bool + 'static,
    on_end: impl Fn(&mut Window, &mut App) -> bool + 'static,
) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds: Bounds<Pixels>, hitbox, window, _| {
            let on_end = std::rc::Rc::new(on_end);
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                let plain = event.button == MouseButton::Left && !event.modifiers.modified();
                if phase == DispatchPhase::Capture && plain && hitbox.is_hovered(window) {
                    on_press(event.position, bounds, window, cx);
                }
            });
            let lost = on_end.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                // Let go where the window couldn't see it.
                let has = if event.dragging() { on_move(event.position, window, cx) } else { lost(window, cx) };
                if has {
                    cx.stop_propagation();
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left && on_end(window, cx) {
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{point, px};

    use super::*;

    const VIEW: View = View { top: 0.0, scrolled: 0.0 };

    fn order() -> Vec<Seat> {
        ["folder", "a", "b", "c"].map(|key| Seat { key: key.into(), folder: key == "folder" }).to_vec()
    }

    fn keys(keys: &[&str]) -> Vec<String> {
        keys.iter().map(|key| (*key).to_owned()).collect()
    }

    /// The row called `key` picked up and held so that its top is `down`.
    fn held(key: &'static str, down: f32, now: Instant) -> RowDrag<&'static str> {
        let rank = order().iter().position(|seat| seat.key == key).unwrap() as f32;
        let mut drag = RowDrag::default();
        drag.press(Pressed { key: key.into(), what: key, at: point(px(200.0), px(rank * TALL + 10.0)), grip: 10.0 });
        assert!(drag.moves(point(px(202.0), px(down + 10.0)), order, false, now));
        drag.follow(VIEW, false);
        drag
    }

    fn run(drag: &mut RowDrag<&'static str>, from: Instant, ms: u64) -> Instant {
        for step in 1..=ms / 10 {
            drag.frame(from + Duration::from_millis(step * 10));
        }
        from + Duration::from_millis(ms)
    }

    #[test]
    fn it_takes_a_little_way_to_pick_a_row_up_and_to_the_left_it_is_pushed() {
        let start = Instant::now();
        let press = |drag: &mut RowDrag<&str>| {
            drag.press(Pressed { key: "b".into(), what: "b", at: point(px(200.0), px(90.0)), grip: 10.0 });
        };
        let mut drag = RowDrag::default();
        press(&mut drag);
        assert!(!drag.moves(point(px(202.0), px(93.0)), order, false, start), "still a click");
        assert!(drag.pressed() && !drag.holds());
        assert!(drag.moves(point(px(202.0), px(95.0)), order, false, start) && drag.holds());
        assert_eq!(drag.let_go(false, start), Some(Put::Back));
        let mut drag = RowDrag::default();
        press(&mut drag);
        assert!(!drag.moves(point(px(190.0), px(92.0)), order, false, start));
        assert!(!drag.pressed() && drag.let_go(false, start).is_none());
    }

    #[test]
    fn the_others_make_room_and_it_settles_where_it_is_put() {
        let start = Instant::now();
        let mut drag = held("c", 42.0, start);
        let now = run(&mut drag, start, 800);
        assert_eq!((drag.shift("a", 1, now).0, drag.shift("b", 2, now).0), (TALL, TALL));
        assert_eq!(drag.aloft(now).unwrap().down, 42.0);
        assert!((drag.aloft(now).unwrap().size - 1.02).abs() < 1e-3);
        assert_eq!(drag.let_go(false, now), Some(Put::Before("c", Some("a".into()))));
        // The list has its new order at once, and nothing jumps.
        drag.moved(&keys(&["folder", "a", "b", "c"]), &keys(&["folder", "c", "a", "b"]), false, now);
        assert_eq!((drag.shift("a", 2, now).0, drag.carries("c")), (0.0, true));
        let now = run(&mut drag, now, 1200);
        assert!(drag.aloft(now).is_none() && !drag.frame(now).moving);
    }

    #[test]
    fn a_folder_lights_up_takes_it_and_jumps() {
        let start = Instant::now();
        let mut drag = held("b", 4.0, start);
        let now = run(&mut drag, start, 400);
        let (lit, size) = drag.folder("folder");
        assert!(lit > 0.99 && size > 1.1, "{lit} {size}");
        assert_eq!(drag.let_go(false, now), Some(Put::Into("b", "folder".into())));
        drag.moved(&keys(&["folder", "a", "b", "c"]), &keys(&["folder", "a", "c"]), false, now);
        let half = now + Duration::from_millis(110);
        let seen = drag.aloft(half).unwrap();
        assert!(seen.goes && seen.size > 0.4 && seen.size < 0.7, "{seen:?}");
        assert_eq!(drag.frame(half).landed, None);
        let beat = drag.frame(now + Duration::from_millis(221));
        assert_eq!(beat.landed.as_deref(), Some("folder"));
        assert!(drag.aloft(now + Duration::from_millis(222)).is_none());
        assert!(drag.folder("folder").1 > 1.2, "its icon jumps");
        let end = run(&mut drag, now + Duration::from_millis(230), 1500);
        assert_eq!(drag.folder("folder"), (0.0, 1.0));
        assert_eq!(drag.shift("c", 2, end), (0.0, 1.0));
    }

    #[test]
    fn escape_puts_it_back() {
        let start = Instant::now();
        let mut drag = held("a", 124.0, start);
        let now = run(&mut drag, start, 300);
        assert!(drag.put_back(false) && !drag.holds() && !drag.put_back(false));
        let now = run(&mut drag, now, 1200);
        assert!(drag.aloft(now).is_none());
        assert_eq!(drag.shift("c", 3, now).0, 0.0);
    }

    #[test]
    fn a_row_held_past_the_ends_stays_near_them() {
        let now = Instant::now();
        assert_eq!(held("a", 900.0, now).aloft(now).unwrap().down, 3.0 * TALL + shape::ORDER_PAST);
        assert_eq!(held("a", -900.0, now).aloft(now).unwrap().down, -shape::ORDER_PAST);
    }

    #[test]
    fn past_a_folder_that_comes_first_there_is_a_place() {
        let now = Instant::now();
        // As near to it as the row itself ever gets, the hand still decides.
        assert_eq!(held("b", -shape::ORDER_PAST, now).let_go(false, now), Some(Put::Into("b", "folder".into())));
        assert_eq!(held("b", -12.0, now).let_go(false, now), Some(Put::Before("b", Some("folder".into()))));
        let mut drag = held("b", -12.0, now);
        drag.follow(VIEW, false);
        assert_eq!(drag.folder("folder").0, 0.0, "it doesn't light up for it");
    }

    #[test]
    fn rows_moved_with_keys_glide_and_new_ones_fade_in() {
        let now = Instant::now();
        let mut drag: RowDrag<&str> = RowDrag::default();
        drag.moved(&keys(&["a", "b"]), &keys(&["b", "a", "new"]), false, now);
        assert_eq!((drag.shift("a", 1, now).0, drag.shift("b", 0, now).0), (-TALL, TALL));
        assert_eq!(drag.shift("new", 2, now), (0.0, 0.0));
        let now = run(&mut drag, now, 1000);
        assert_eq!((drag.shift("a", 1, now), drag.shift("new", 2, now)), ((0.0, 1.0), (0.0, 1.0)));
        drag.moved(&keys(&["a", "b"]), &keys(&["b", "a"]), true, now);
        assert_eq!(drag.shift("a", 1, now).0, 0.0, "at once with Reduce Motion");
    }
}

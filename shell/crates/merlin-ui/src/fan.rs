//! A folder that shows what it holds. Pointed at, its small icons draw
//! apart. Opened, its panel grows out of the tile and the same icons travel
//! to their places in it; the ones there was no room for pop in last.
//! Closed, all of it goes back into the folder.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{AnyElement, App, AvailableSpace, Div, ElementId, Window, canvas, div, point, prelude::*, size};
use merlin_theme::motion::telling::fan as motion;
use merlin_theme::motion::{curve, spring};
use merlin_theme::tokens::{geometry, space, telling as shape};

use crate::button::frame_probe;
use crate::leaving::Ghost;
use crate::motion::SpringValue;
use crate::popover::Frame;
use crate::pour::Pour;
use crate::style::pt;

/// How many icons a folder shows.
pub const SHOWN: usize = 4;

/// The icons of a folder drawing apart.
#[derive(Debug)]
struct Apart {
    ways: [SpringValue; SHOWN],
    since: Option<Instant>,
}

impl Default for Apart {
    fn default() -> Self {
        Self { ways: std::array::from_fn(|_| SpringValue::at(motion::apart(), 0.0)), since: None }
    }
}

impl Apart {
    fn step(&mut self, on: bool, now: Instant) -> ([f32; SHOWN], bool) {
        self.since = on.then(|| self.since.unwrap_or(now));
        let mut moving = false;
        for (index, way) in self.ways.iter_mut().enumerate() {
            match self.since {
                None => way.aim(0.0),
                Some(since) if now.duration_since(since) >= motion::APART_NEXT * index as u32 => way.aim(1.0),
                Some(_) => moving = true,
            }
            way.tick(now);
            moving |= way.moving();
        }
        (self.ways.each_ref().map(|way| way.value() as f32), moving)
    }
}

/// How far each of a folder's icons has drawn apart, while it is pointed at.
pub fn use_apart(id: impl Into<ElementId>, on: bool, reduce: bool, window: &mut Window, cx: &mut App) -> [f32; SHOWN] {
    let apart = window.use_keyed_state(id, cx, |_, _| Apart::default());
    let (ways, moving) = apart.update(cx, |apart, _| apart.step(on && !reduce, Instant::now()));
    if moving {
        window.request_animation_frame();
    }
    ways
}

/// Which way the `index`th of `shown` icons is from the middle of them: two
/// stand side by side, more in two rows.
fn side(index: usize, shown: usize) -> (f32, f32) {
    let across = if index % 2 == 1 { 1.0 } else { -1.0 };
    let down = if index >= 2 { 1.0 } else { -1.0 };
    (across, if shown > 2 { down } else { 0.0 })
}

/// The `index`th of a folder's `shown` icons, `way` of the way apart.
pub fn apart(index: usize, shown: usize, way: f32, icon: impl IntoElement) -> Div {
    let icon = div().relative().flex_none().child(icon);
    if way == 0.0 {
        return icon;
    }
    let (across, down) = side(index, shown);
    icon.left(pt(across * shape::FAN_APART * way)).top(pt(down * shape::FAN_APART * way)).scale(1.0 + motion::LARGER * way)
}

/// The squares a folder's icons are drawn in, this far apart.
pub type Squares = [Frame; SHOWN];

/// Where a folder draws its `shown` icons around `middle`, at `scale`.
pub fn squares(middle: (f32, f32), shown: usize, scale: f32, ways: [f32; SHOWN]) -> Squares {
    std::array::from_fn(|index| {
        let (way, (across, down)) = (ways[index], side(index, shown));
        let out = ((geometry::FAVICON + space::HAIR) / 2.0 + shape::FAN_APART * way) * scale;
        let large = geometry::FAVICON * scale * (1.0 + motion::LARGER * way);
        Frame::new(middle.0 + across * out - large / 2.0, middle.1 + down * out - large / 2.0, large, large)
    })
}

/// A folder's panel between frames.
#[derive(Debug)]
struct Fanning {
    pane: SpringValue,
    shade: SpringValue,
    faces: SpringValue,
    icons: Vec<SpringValue>,
    opened: Option<Instant>,
    left: Option<Instant>,
}

impl Default for Fanning {
    fn default() -> Self {
        Self {
            pane: SpringValue::at(motion::grows(), 0.0),
            shade: SpringValue::at(motion::shade(), 0.0),
            faces: SpringValue::at(motion::faces(), 0.0),
            icons: Vec::new(),
            opened: None,
            left: None,
        }
    }
}

impl Fanning {
    fn step(&mut self, open: bool, count: usize, reduce: bool, now: Instant) -> (Fan, bool) {
        if open {
            self.opened.get_or_insert(now);
            self.left = None;
        } else {
            self.left.get_or_insert(now);
        }
        self.icons.resize_with(count, || SpringValue::at(motion::travels(), 0.0));
        let since = self.opened.map_or(Duration::ZERO, |opened| now.duration_since(opened));
        let left = self.left.map(|left| now.duration_since(left));
        let mut waiting = left.is_some();
        match left {
            Some(left) => {
                self.pane.aim_on(motion::shrinks(), 0.0);
                self.faces.aim_on(motion::faces_back(), 0.0);
                for icon in self.icons.iter_mut().take(SHOWN) {
                    icon.aim_on(motion::returns(), 0.0);
                }
                if left >= motion::SHADE_AFTER {
                    self.shade.aim_on(motion::shade_back(), 0.0);
                }
            }
            None => {
                self.pane.aim_on(motion::grows(), 1.0);
                self.shade.aim_on(motion::shade(), 1.0);
                let mut after = |value: &mut SpringValue, spring, delay: Duration| {
                    if reduce || since >= delay {
                        value.aim_on(spring, 1.0);
                    } else {
                        waiting = true;
                    }
                };
                after(&mut self.faces, motion::faces(), motion::FACES_AFTER);
                for (index, icon) in self.icons.iter_mut().enumerate() {
                    match index.checked_sub(SHOWN) {
                        None => after(icon, motion::travels(), motion::NEXT * index as u32),
                        Some(late) => after(icon, spring::pop(), motion::LATE_AFTER + motion::LATE_NEXT * late as u32),
                    }
                }
            }
        }
        let mut moving = waiting;
        for value in [&mut self.pane, &mut self.shade, &mut self.faces].into_iter().chain(&mut self.icons) {
            if reduce {
                value.jump(value.target());
            }
            value.tick(now);
            moving |= value.moving();
        }
        let goes = left.map_or(0.0, |left| curve::EXIT.ease((left.as_secs_f64() / motion::LATE_GOES.as_secs_f64()).min(1.0)));
        let (travelling, late) = self.icons.split_at(count.min(SHOWN));
        let late = late.iter().map(|icon| {
            let way = icon.value();
            let shown = if way == 0.0 { 0.0 } else { 1.0 - goes };
            ((motion::LATE_FROM + (1.0 - motion::LATE_FROM) * way).max(0.0) as f32, shown as f32)
        });
        let fan = Fan {
            pane: self.pane.value(),
            shade: self.shade.value().clamp(0.0, 1.0),
            faces: self.faces.value().clamp(0.0, 1.0) as f32,
            flying: left.is_some() || travelling.iter().any(|icon| icon.moving() || icon.value() != 1.0),
            ways: travelling.iter().map(SpringValue::value).collect(),
            late: late.collect(),
            ends: Rc::default(),
        };
        (fan, moving && !reduce)
    }
}

/// A folder's panel this frame.
#[derive(Clone, Debug)]
pub struct Fan {
    pane: f64,
    shade: f64,
    faces: f32,
    /// The icons are between the folder and the panel, so neither has them.
    flying: bool,
    ways: Vec<f64>,
    late: Vec<(f32, f32)>,
    ends: Rc<RefCell<Vec<Option<Frame>>>>,
}

/// How a tile of the panel stands: how strongly its face shows, and its icon.
#[derive(Clone, Debug)]
pub struct Inside {
    pub face: f32,
    pub icon: f32,
    pub size: f32,
    index: usize,
    ends: Rc<RefCell<Vec<Option<Frame>>>>,
}

impl Inside {
    /// Says where the icon it is put in belongs.
    pub fn place(&self) -> impl IntoElement + use<> {
        let (index, ends) = (self.index, self.ends.clone());
        frame_probe(Rc::new(move |at: Frame, _: &mut Window, _: &mut App| {
            let mut ends = ends.borrow_mut();
            if ends.len() <= index {
                ends.resize(index + 1, None);
            }
            ends[index] = Some(at);
        }))
    }
}

/// The panel of a folder that holds `count`, while it is `open` or on its way
/// back. Drawn for the first time it is still the folder's tile.
pub fn use_fan(id: impl Into<ElementId>, open: bool, count: usize, reduce: bool, window: &mut Window, cx: &mut App) -> Fan {
    let fanning = window.use_keyed_state(id, cx, |_, _| Fanning::default());
    let (fan, moving) = fanning.update(cx, |fanning, _| fanning.step(open, count, reduce, Instant::now()));
    if moving {
        window.request_animation_frame();
    }
    fan
}

impl Fan {
    /// The panel's glass, from a tile with corners this `round`.
    pub fn pour(&self, round: f32) -> Pour {
        Pour::from_tile(self.pane, self.shade, round)
    }

    /// How strongly the folder's name and its tiles' faces show.
    pub fn faces(&self) -> f32 {
        self.faces
    }

    pub fn tile(&self, index: usize) -> Inside {
        let (size, icon) = match index.checked_sub(self.ways.len()) {
            None => (1.0, if self.flying { 0.0 } else { 1.0 }),
            Some(late) => self.late.get(late).copied().unwrap_or((1.0, 1.0)),
        };
        Inside { face: self.faces, icon, size, index, ends: self.ends.clone() }
    }

    /// The folder's `icons` on their way between the squares it has them in
    /// and their tiles. Drawn after both, over the panel.
    pub fn flight(&self, icons: Vec<AnyElement>, from: Rc<Cell<Squares>>) -> Option<AnyElement> {
        if !self.flying {
            return None;
        }
        let (ends, ways) = (self.ends.clone(), self.ways.clone());
        let placed = move |window: &mut Window, cx: &mut App| {
            let mut drawn = Vec::new();
            for (((icon, from), way), to) in icons.into_iter().zip(from.get()).zip(ways).zip(ends.borrow().iter()) {
                let Some(to) = to else { continue };
                let (x, y, large) = between(from, *to, way);
                let side = size(pt(to.width), pt(to.height));
                let icon = div().size_full().child(div().size_full().scale(large).child(icon));
                let mut icon = Ghost::new(true, icon).into_any_element();
                icon.prepaint_as_root(point(pt(x), pt(y)), side.map(AvailableSpace::Definite), window, cx);
                drawn.push(icon);
            }
            drawn
        };
        let flight = canvas(
            move |_, window, cx| placed(window, cx),
            |_, drawn, window, cx| {
                for mut icon in drawn {
                    icon.paint(window, cx);
                }
            },
        );
        Some(flight.absolute().into_any_element())
    }
}

/// Where an icon is, `way` of the way: the corner of a square as large as
/// `to`, and how much of that it fills. It rises a little in between.
fn between(from: Frame, to: Frame, way: f64) -> (f32, f32, f32) {
    let mix = |a: f32, b: f32| a + (b - a) * way as f32;
    let middle = |frame: Frame| (frame.x + frame.width / 2.0, frame.y + frame.height / 2.0);
    let (a, b) = (middle(from), middle(to));
    let rise = (std::f64::consts::PI * way.clamp(0.0, 1.0)).sin() as f32 * shape::FAN_RISES;
    let large = if to.width > 0.0 { mix(from.width, to.width) / to.width } else { 1.0 };
    (mix(a.0, b.0) - to.width / 2.0, mix(a.1, b.1) - rise - to.height / 2.0, large)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(fanning: &mut Fanning, open: bool, from: Instant, until: u64) -> Vec<Fan> {
        (0..=until / 8).map(|step| fanning.step(open, 6, false, from + Duration::from_millis(8 * step)).0).collect()
    }

    #[test]
    fn its_icons_draw_apart_one_after_another_and_back_together() {
        let (mut icons, start) = (Apart::default(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        let mut ways = [0.0; SHOWN];
        for step in 0..=5 {
            ways = icons.step(true, at(step * 8)).0;
        }
        assert!(ways[0] > ways[1] && ways[1] > 0.0 && ways[2] == 0.0 && ways[3] == 0.0, "{ways:?}");
        for step in 6..=200 {
            ways = icons.step(true, at(step * 8)).0;
        }
        assert!(ways.iter().all(|way| (way - 1.0).abs() < 0.01));
        icons.step(false, at(1608));
        ways = icons.step(false, at(1640)).0;
        assert!(ways.iter().all(|way| *way < 1.0 && (way - ways[0]).abs() < 0.001));
    }

    #[test]
    fn the_icons_travel_to_their_tiles_and_the_hidden_ones_come_last() {
        let (mut fanning, start) = (Fanning::default(), Instant::now());
        let seen = run(&mut fanning, true, start, 1600);
        assert!(seen[0].flying && seen[0].tile(0).icon == 0.0 && seen[0].pane < 0.1);
        let early = &seen[12];
        assert!(early.ways[0] > early.ways[1] && early.ways[1] > early.ways[3], "{:?}", early.ways);
        assert_eq!(early.tile(4).icon, 0.0, "not before the others are on their way");
        assert!(seen[28].tile(4).icon == 1.0 && seen[28].tile(5).size < seen[28].tile(4).size);
        let last = seen.last().unwrap();
        assert!(!last.flying && (0..6).all(|tile| last.tile(tile).icon == 1.0) && last.faces() == 1.0);
        assert!(last.flight(Vec::new(), Rc::default()).is_none());
    }

    #[test]
    fn closed_everything_goes_back_into_the_folder() {
        let (mut fanning, start) = (Fanning::default(), Instant::now());
        run(&mut fanning, true, start, 1600);
        let home = motion::HOME.as_millis() as u64;
        let seen = run(&mut fanning, false, start + Duration::from_millis(1700), home);
        assert!(seen[0].flying && seen[0].tile(0).icon == 0.0, "the tiles let go of them at once");
        let last = seen.last().unwrap();
        assert!(last.ways.iter().all(|way| way.abs() < 0.02), "{:?}", last.ways);
        assert!(last.pane < 0.02 && last.shade < 0.1 && last.tile(5).icon == 0.0);
    }

    #[test]
    fn with_reduced_motion_it_is_open_at_once() {
        let (fan, moving) = Fanning::default().step(true, 6, true, Instant::now());
        assert!(!moving && !fan.flying && fan.pane == 1.0 && fan.faces() == 1.0);
        assert!((0..6).all(|tile| (fan.tile(tile).icon, fan.tile(tile).size) == (1.0, 1.0)));
    }

    #[test]
    fn a_folders_icons_stand_around_its_middle() {
        let middles = |squares: Squares| squares.map(|at| (at.x + at.width / 2.0, at.y + at.height / 2.0));
        let four = middles(squares((100.0, 50.0), 4, 1.0, [0.0; SHOWN]));
        assert_eq!(four, [(91.0, 41.0), (109.0, 41.0), (91.0, 59.0), (109.0, 59.0)]);
        // Two stand side by side, and only move apart across.
        assert_eq!(middles(squares((100.0, 50.0), 2, 1.0, [1.0; SHOWN]))[..2], [(88.5, 50.0), (111.5, 50.0)]);
        let small = squares((100.0, 50.0), 4, 0.5, [0.0; SHOWN])[3];
        assert_eq!(small, Frame::new(100.5, 50.5, 8.0, 8.0));
    }

    #[test]
    fn an_icon_goes_from_middle_to_middle_and_grows_to_its_size() {
        let (from, to) = (Frame::new(10.0, 10.0, 12.0, 12.0), Frame::new(100.0, 60.0, 16.0, 16.0));
        let (x, y, large) = between(from, to, 0.0);
        assert_eq!((x + 8.0, y + 8.0, large), (16.0, 16.0, 0.75));
        let (x, y, large) = between(from, to, 1.0);
        assert!((x - 100.0).abs() < 0.01 && (y - 60.0).abs() < 0.01 && large == 1.0);
        assert!(between(from, to, 0.5).1 < (8.0 + 60.0) / 2.0);
    }
}

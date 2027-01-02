//! A panel that pours out of its button: one pane of glass goes from the
//! button's plate to the panel's place, a little too far and back, and the
//! panel's rows land in it one after another. Closing, the rows fade and the
//! glass is drawn back into the button.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Div, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels,
    Window, div, point, prelude::*, size,
};
use merlin_theme::motion::curve;
use merlin_theme::motion::telling::panel as motion;
use merlin_theme::tokens::telling as shape;

use crate::motion::SpringValue;
use crate::popover::Frame;
use crate::style::pt;

/// How far a panel has poured out in one frame.
#[derive(Clone, Debug)]
pub struct Pour {
    width: f64,
    height: f64,
    place: f64,
    shade: f64,
    landing: Landing,
    /// It grows out of the whole of a tile with corners this round, and what
    /// is in it is in its place from the start.
    tile: Option<f32>,
}

/// The rows of a panel landing in it, counted as they are drawn.
#[derive(Clone, Debug, Default)]
pub struct Landing {
    /// Since it was opened, until the last row has landed.
    since: Option<Duration>,
    /// Since it was let go.
    left: Option<Duration>,
    rows: Rc<Cell<u32>>,
}

/// How far a row has come, and how strongly it shows.
fn landed(row: u32, since: Duration) -> f64 {
    let begins = motion::ROWS_AFTER + motion::ROWS_APART * row.min(motion::ROWS_MOST);
    let way = since.saturating_sub(begins).as_secs_f64() / motion::ROW.as_secs_f64();
    curve::SLIDE.ease(way.min(1.0))
}

impl Landing {
    /// `child` on the next row.
    pub fn row(&self, child: impl IntoElement) -> Div {
        self.rows.set(self.rows.get() + 1);
        self.beside(child)
    }

    /// `child` on the row that was begun last.
    pub fn beside(&self, child: impl IntoElement) -> Div {
        let way = self.since.map_or(1.0, |since| landed(self.rows.get().saturating_sub(1), since));
        let fades = self.left.map_or(0.0, |left| (left.as_secs_f64() / motion::ROWS_FADE.as_secs_f64()).min(1.0));
        let shown = way * (1.0 - curve::EXIT.ease(fades));
        let row = div().relative().child(child);
        if way == 1.0 && shown == 1.0 {
            return row;
        }
        let size = motion::ROW_SIZE + (1.0 - motion::ROW_SIZE) * way;
        row.top(pt((-motion::ROW_FROM * (1.0 - way)) as f32)).scale(size as f32).opacity(shown as f32)
    }
}

/// A panel between frames.
#[derive(Debug)]
struct Pouring {
    width: SpringValue,
    height: SpringValue,
    place: SpringValue,
    shade: SpringValue,
    opened: Option<Instant>,
    left: Option<Instant>,
}

impl Default for Pouring {
    fn default() -> Self {
        Self {
            width: SpringValue::at(motion::width(), 0.0),
            height: SpringValue::at(motion::height(), 0.0),
            place: SpringValue::at(motion::place(), 0.0),
            shade: SpringValue::at(motion::shade(), 0.0),
            opened: None,
            left: None,
        }
    }
}

impl Pouring {
    fn step(&mut self, open: bool, reduce: bool, now: Instant) -> (Pour, bool) {
        if open && self.opened.is_none() {
            (self.opened, self.left) = (Some(now), None);
            self.width.aim_on(motion::width(), 1.0);
            self.height.aim_on(motion::height(), 1.0);
            self.place.aim_on(motion::place(), 1.0);
            self.shade.aim_on(motion::shade(), 1.0);
        } else if !open && self.left.is_none() {
            (self.opened, self.left) = (None, Some(now));
        }
        let left = self.left.map(|left| now.duration_since(left));
        if left.is_some_and(|left| left >= motion::BACK_AFTER) {
            self.width.aim_on(motion::width_back(), 0.0);
            self.height.aim_on(motion::height_back(), 0.0);
            self.place.aim_on(motion::width_back(), 0.0);
        }
        if left.is_some_and(|left| left >= motion::SHADE_AFTER) {
            self.shade.aim_on(motion::shade_back(), 0.0);
        }
        let mut moving = left.is_some();
        for value in [&mut self.width, &mut self.height, &mut self.place, &mut self.shade] {
            if reduce {
                value.jump(value.target());
            }
            value.tick(now);
            moving |= value.moving();
        }
        let since = self.opened.map(|opened| now.duration_since(opened));
        let landing = Landing { since: since.filter(|_| !reduce), left, rows: Rc::default() };
        let pour = Pour {
            width: self.width.value(),
            height: self.height.value(),
            place: self.place.value(),
            shade: self.shade.value().clamp(0.0, 1.0),
            landing,
            tile: None,
        };
        (pour, moving && !reduce)
    }
}

/// How far the panel under `id` has poured out, or gone back. Drawn for the
/// first time it starts in its button.
pub fn use_pour(id: impl Into<ElementId>, open: bool, reduce: bool, window: &mut Window, cx: &mut App) -> Pour {
    let state = window.use_keyed_state(id, cx, |_, _| Pouring::default());
    let (mut pour, moving) = state.update(cx, |pouring, _| pouring.step(open, reduce, Instant::now()));
    let landing = motion::ROWS_AFTER + motion::ROWS_APART * motion::ROWS_MOST + motion::ROW;
    pour.landing.since = pour.landing.since.filter(|since| *since < landing);
    if moving || pour.landing.since.is_some() {
        window.request_animation_frame();
    }
    pour
}

fn mix(from: f32, to: f32, share: f64) -> f32 {
    from + (to - from) * share as f32
}

/// The square a button's symbol is in, when the button itself is wider: at
/// the corner it shares with its panel.
fn plate(button: Frame, held: (f32, f32)) -> Frame {
    let width = button.width.min(button.height.max(shape::PANE_LEAST));
    Frame { x: button.x + held.0 * (button.width - width), width, ..button }
}

impl Pour {
    /// `way` of the way out of a tile, `shade` of it to be seen.
    pub(crate) fn from_tile(way: f64, shade: f64, round: f32) -> Self {
        Self { width: way, height: way, place: way, shade, landing: Landing::default(), tile: Some(round) }
    }

    pub fn landing(&self) -> &Landing {
        &self.landing
    }

    /// How strongly the pane shows.
    pub(crate) fn shade(&self) -> f64 {
        self.shade
    }

    fn resting(&self) -> bool {
        self.width == 1.0 && self.height == 1.0 && self.place == 1.0
    }

    /// The pane and how round it is, between the button at `from` and the
    /// panel at `to`, whose corners are `round`. `held` is the corner they
    /// share: 0 is the left or the top, 1 the right or the bottom.
    fn pane(&self, from: Frame, to: Frame, held: (f32, f32), round: f32) -> (Frame, f32) {
        let width = mix(from.width, to.width, self.width).max(shape::PANE_LEAST);
        let height = mix(from.height, to.height, self.height).max(shape::PANE_LEAST);
        let (x, y) = self.corner(from, to, held);
        let (plate, rounds) = self.tile.map_or((shape::PLATE_ROUND, motion::ROUNDS), |round| (round, 1.0));
        let round = mix(plate, round, (self.width * rounds).clamp(0.0, 1.0));
        (Frame::new(x - held.0 * width, y - held.1 * height, width, height), round)
    }

    /// Where the shared corner is.
    fn corner(&self, from: Frame, to: Frame, held: (f32, f32)) -> (f32, f32) {
        let of = |frame: Frame| (frame.x + held.0 * frame.width, frame.y + held.1 * frame.height);
        let (a, b) = (of(from), of(to));
        (mix(a.0, b.0, self.place), mix(a.1, b.1, self.place))
    }
}

/// A panel's `body` with its pane of glass behind it, on the way from the
/// button at `from`. What is in it moves with the corner they share, and only
/// what is over the glass shows; presses count from the first frame.
pub(crate) struct Poured {
    pub pour: Pour,
    pub from: Frame,
    pub held: (f32, f32),
    pub round: f32,
    pub surface: Box<dyn Fn(f32) -> AnyElement>,
    pub body: AnyElement,
}

impl std::fmt::Debug for Poured {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Poured").field("pour", &self.pour).field("from", &self.from).finish_non_exhaustive()
    }
}

impl gpui::Element for Poured {
    type RequestLayoutState = ();
    type PrepaintState = (AnyElement, Option<ContentMask<Pixels>>);

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.body.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let (tile, to) = (self.pour.tile.is_some(), Frame::of(bounds));
        let from = if tile { self.from } else { plate(self.from, self.held) };
        let (pane, round) = self.pour.pane(from, to, self.held, self.round);
        let (x, y) = if tile {
            (to.x + self.held.0 * to.width, to.y + self.held.1 * to.height)
        } else {
            self.pour.corner(from, to, self.held)
        };
        let shift = point(pt(x - to.x - self.held.0 * to.width), pt(y - to.y - self.held.1 * to.height));
        let (origin, room) = (point(pt(pane.x), pt(pane.y)), size(pt(pane.width), pt(pane.height)));
        let mut surface = div().size_full().relative().child((self.surface)(round)).into_any_element();
        surface.prepaint_as_root(origin, room.map(AvailableSpace::Definite), window, cx);
        window.with_element_offset(shift, |window| self.body.prepaint(window, cx));
        // A mask has square corners, so a tile's stays inside the round ones.
        let inside = if tile { round * (1.0 - std::f32::consts::FRAC_1_SQRT_2) } else { 0.0 };
        let mask = Bounds { origin, size: room }.inset(pt(inside));
        let mask = (!self.pour.resting()).then_some(ContentMask { bounds: mask });
        (surface, mask)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (surface, mask): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        surface.paint(window, cx);
        window.with_content_mask(mask.take(), |window| self.body.paint(window, cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUTTON: Frame = Frame::new(900.0, 10.0, 28.0, 28.0);
    const PANEL: Frame = Frame::new(652.0, 42.0, 276.0, 400.0);
    const END: (f32, f32) = (1.0, 0.0);

    fn run(pouring: &mut Pouring, open: bool, from: Instant, until: u64) -> Vec<Pour> {
        (0..=until / 16).map(|step| pouring.step(open, false, from + Duration::from_millis(16 * step)).0).collect()
    }

    #[test]
    fn it_grows_from_the_buttons_plate_a_little_past_its_size() {
        let (mut pouring, now) = (Pouring::default(), Instant::now());
        let seen = run(&mut pouring, true, now, 1500);
        let first = seen[0].pane(BUTTON, PANEL, END, 20.0);
        assert!(first.0.width < 60.0 && first.0.height < 60.0 && first.1 < 12.0, "{first:?}");
        let tallest = seen.iter().map(|pour| pour.pane(BUTTON, PANEL, END, 20.0).0.height).fold(0.0, f32::max);
        assert!(tallest > 404.0 && tallest < 440.0, "{tallest}");
        // Its right edge never leaves the one they share.
        for pour in &seen {
            let pane = pour.pane(BUTTON, PANEL, END, 20.0).0;
            assert!((pane.x + pane.width - 928.0).abs() < 0.01);
        }
        let last = seen.last().unwrap();
        assert!(last.resting());
        assert_eq!(last.pane(BUTTON, PANEL, END, 20.0), (PANEL, 20.0));
    }

    #[test]
    fn one_that_opens_upwards_keeps_its_foot() {
        let (mut pouring, now) = (Pouring::default(), Instant::now());
        let (button, panel) = (Frame::new(10.0, 760.0, 34.0, 34.0), Frame::new(8.0, 400.0, 300.0, 350.0));
        for pour in run(&mut pouring, true, now, 600) {
            let pane = pour.pane(button, panel, (0.0, 1.0), 20.0).0;
            assert!(pane.y + pane.height <= 794.01 && pane.y + pane.height >= 749.0, "{pane:?}");
        }
    }

    #[test]
    fn a_wide_button_pours_from_the_square_its_symbol_is_in() {
        let wide = Frame::new(10.0, 760.0, 180.0, 30.0);
        assert_eq!(plate(wide, (0.0, 1.0)), Frame::new(10.0, 760.0, 30.0, 30.0));
        assert_eq!(plate(wide, END), Frame::new(160.0, 760.0, 30.0, 30.0));
        assert_eq!(plate(BUTTON, END), BUTTON);
    }

    #[test]
    fn closing_it_goes_back_into_the_button_and_fades_last() {
        let (mut pouring, now) = (Pouring::default(), Instant::now());
        run(&mut pouring, true, now, 1500);
        let seen = run(&mut pouring, false, now + Duration::from_millis(1600), 480);
        assert_eq!(seen[1].pane(BUTTON, PANEL, END, 20.0).0, PANEL, "the rows fade first");
        assert_eq!(seen[12].shade, 1.0);
        let last = seen.last().unwrap();
        assert!(last.pane(BUTTON, PANEL, END, 20.0).0.width < 60.0);
        assert!(last.shade < 0.1);
        assert!(last.landing.left.unwrap() > motion::ROWS_FADE);
    }

    #[test]
    fn rows_land_one_after_another() {
        let at = |row, since| landed(row, Duration::from_millis(since));
        assert_eq!((at(0, 60), at(0, 310), at(3, 172)), (0.0, 1.0, 0.0));
        assert!(at(0, 150) > at(1, 150) && at(1, 150) > at(2, 150));
    }

    #[test]
    fn out_of_a_tile_it_starts_as_the_tile() {
        let (tile, panel) = (Frame::new(70.0, 90.0, 52.0, 45.0), Frame::new(8.0, 141.0, 300.0, 180.0));
        let held = (0.5, 0.0);
        assert_eq!(Pour::from_tile(0.0, 1.0, 14.0).pane(tile, panel, held, 20.0), (tile, 14.0));
        assert_eq!(Pour::from_tile(1.0, 1.0, 14.0).pane(tile, panel, held, 20.0), (panel, 20.0));
    }

    #[test]
    fn with_reduced_motion_it_is_there_at_once() {
        let (pour, moving) = Pouring::default().step(true, true, Instant::now());
        assert!(pour.resting() && !moving && pour.shade == 1.0 && pour.landing.since.is_none());
    }
}

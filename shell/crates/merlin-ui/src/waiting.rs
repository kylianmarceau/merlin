//! Waiting, drawn one way everywhere but in tabs, whose loading is the bar
//! under the address: the tiles, which are Merlin's only spinner, and words
//! with a light passing over them while something works.

use std::f64::consts::PI;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, Div, Element, ElementId, FadeEdge, FadeMask, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Role as AxRole, SharedString, StrokeOptions, Window, canvas,
    div, point, prelude::*, px,
};
use merlin_theme::motion::{Curve, curve, duration, spring, waiting};
use merlin_theme::tokens::{geometry, waiting as shape};
use merlin_theme::{Role, Theme};

use crate::glyph::{tick, tick_at};
use crate::icon::IconSize;
use crate::motion::{use_since, use_tween};
use crate::roll::turning;
use crate::style::{Space, TextVariant, Tokens, color, pt, text, theme};

/// How large the tiles are: beside words and in buttons, or alone in a panel
/// and at the foot of a list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TilesSize {
    #[default]
    Small,
    Large,
}

impl TilesSize {
    pub const fn points(self) -> f32 {
        match self {
            Self::Small => geometry::ICON,
            Self::Large => geometry::ICON * 2.0,
        }
    }
}

/// What a wait has come to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wait {
    #[default]
    On,
    /// Something was checked or made: the tiles fly together into a tick.
    Done,
    /// What was waited for is here: the tiles make way for it.
    Over,
}

/// A shape of the tiles' drawing, on a square [`shape::UNITS`] across, from
/// its middle.
#[derive(Clone, Debug, PartialEq)]
enum Mark {
    Tile { at: (f32, f32), side: f32, corner: f32, strength: f32 },
    Line { points: Vec<(f32, f32)>, width: f32, strength: f32 },
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Where the tiles are `t` seconds in and how strongly each shows; they all
/// come up to full strength as `lit` goes to 1.
fn tiles_at(t: f64, lit: f64) -> [(f64, f64, f64); 3] {
    use waiting::tiles as motion;
    const PLACES: [(f64, f64); 4] = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let step = motion::STEP.as_secs_f64();
    let (turn, into) = ((t / step).floor() as usize, t / step - (t / step).floor());
    let slid = motion::slide().sample(0.0, 1.0, 0.0, into * step).0.min(motion::PAST);
    let calm = |x: f64| Curve::SinInOut.ease(x.clamp(0.0, 1.0));
    [0, 1, 2].map(|tile| {
        // The one behind the empty place moves; the one before it is done.
        let moved = (turn + tile) / 3;
        let (moves, rests) = (turn % 3 == 2 - tile, turn % 3 == (3 - tile) % 3);
        let (from, to) = (PLACES[(tile + moved) % 4], PLACES[(tile + moved + 1) % 4]);
        let way = if moves { slid } else { 0.0 };
        let glow = match (moves, rests) {
            (true, _) => calm(into * motion::LIGHTS),
            (_, true) => 1.0 - calm(into * motion::DIMS),
            _ => 0.0,
        };
        let place = f64::from(shape::PLACE);
        (
            mix(from.0, to.0, way) * place,
            mix(from.1, to.1, way) * place,
            mix(motion::REST + (1.0 - motion::REST) * glow, 1.0, lit),
        )
    })
}

/// The point `share` of the way along the tick.
fn on_tick(share: f64) -> (f64, f64) {
    let [a, b, c] = shape::TICK.map(|(x, y)| (f64::from(x), f64::from(y)));
    let length = |a: (f64, f64), b: (f64, f64)| (b.0 - a.0).hypot(b.1 - a.1);
    let (short, long) = (length(a, b), length(b, c));
    let along = share.clamp(0.0, 1.0) * (short + long);
    let (from, to, t) = if along < short { (a, b, along / short) } else { (b, c, (along - short) / long) };
    (mix(from.0, to.0, t), mix(from.1, to.1, t))
}

/// What the tiles show `t` after they came and `into` after the wait came
/// to `wait`, drawn `size` points across: the shapes, and the size to draw
/// them at.
fn drawing(t: Duration, wait: Wait, into: Duration, size: f32, reduce: bool) -> (Vec<Mark>, f32) {
    use waiting::tiles as motion;
    let share = |time: Duration, of: Duration| (time.as_secs_f64() / of.as_secs_f64()).clamp(0.0, 1.0);
    let calm = |x: f64| Curve::SinInOut.ease(x.clamp(0.0, 1.0));
    let come = curve::SLIDE.ease(share(t, motion::COME));
    let gone = if wait == Wait::Over { curve::SLIDE.ease(share(into, motion::GO)) } else { 0.0 };
    let done = if wait == Wait::Done { share(into, motion::TICK) } else { 0.0 };
    let shown = come * (1.0 - gone);
    let line = f64::from(shape::LINE) * (f64::from(shape::UNITS) / f64::from(size)).powf(f64::from(shape::LINE_EASES));
    let (side, corner) = (f64::from(shape::TILE), f64::from(shape::CORNER));
    let tile = |(x, y): (f64, f64), side: f64, corner: f64, strength: f64| Mark::Tile {
        at: (x as f32, y as f32),
        side: side as f32,
        corner: corner as f32,
        strength: strength as f32,
    };
    let stroke = |points: Vec<(f32, f32)>, width: f64, strength: f64| Mark::Line {
        points,
        width: width as f32,
        strength: strength as f32,
    };
    let along = |from: f64, to: f64, steps: usize| {
        (0..=steps).map(move |i| on_tick(mix(from, to, i as f64 / steps as f64))).collect::<Vec<_>>()
    };
    if reduce {
        let breath = motion::STILL + motion::BREATH * (t.as_secs_f64() * motion::BREATHS).cos();
        let strength = motion::STILL * shown * breath * (1.0 - done);
        let mut marks: Vec<_> = tiles_at(0.1, 0.0).iter().map(|(x, y, _)| tile((*x, *y), side, corner, strength)).collect();
        if done > 0.0 {
            let points = along(0.0, 1.0, 32).into_iter().map(|(x, y)| (x as f32, y as f32)).collect();
            marks.push(stroke(points, line, shown * done));
        }
        return (marks, 1.0);
    }
    let made = ((done - motion::LIT) / (1.0 - motion::LIT)).clamp(0.0, 1.0);
    let swell = motion::SWELL * (PI * ((made - 0.5) / 0.5).clamp(0.0, 1.0)).sin();
    let scale = mix(motion::COME_FROM, 1.0, come) * mix(1.0, motion::GO_TO, gone) * (1.0 + swell);
    if made <= 0.0 {
        let tiles = tiles_at(t.as_secs_f64(), calm(done / motion::LIT));
        let marks = tiles.iter().map(|(x, y, strength)| tile((*x, *y), side, corner, strength * shown)).collect();
        return (marks, scale as f32);
    }
    // They set off from where they were as the last of them lit up.
    let left = t.saturating_sub(into).as_secs_f64() + motion::TICK.as_secs_f64() * motion::LIT;
    let mut from = tiles_at(left, 1.0);
    let order = |(x, y, _): &(f64, f64, f64)| x - y * f64::from(shape::LEFT_FIRST);
    from.sort_by(|a, b| order(a).total_cmp(&order(b)));
    let mut marks = Vec::new();
    for (index, (x, y, _)) in from.into_iter().enumerate() {
        let way = motion::LAND.ease(((made - motion::APART * index as f64) / motion::FLIGHT).clamp(0.0, 1.0));
        let middle = (index as f64 + 0.5) / 3.0;
        let to = on_tick(middle);
        if way < 1.0 {
            let side = mix(side, line, way);
            let corner = mix(corner, side / 2.0, (way * 2.5).min(1.0));
            marks.push(tile((mix(x, to.0, way), mix(y, to.1, way)), side, corner, shown));
        }
        let drawn = calm((way - motion::DRAWS) / (1.0 - motion::DRAWS));
        if drawn > 0.0 {
            let reach = drawn / 6.0;
            let points = along(middle - reach, middle + reach, 16)
                .into_iter()
                .map(|(px, py)| (mix(x, px, way) as f32, mix(y, py, way) as f32))
                .collect();
            marks.push(stroke(points, mix(side, line, (way * 1.2).min(1.0)), shown));
        }
    }
    (marks, scale as f32)
}

/// Whether the drawing still changes.
fn turns(wait: Wait, into: Duration) -> bool {
    match wait {
        Wait::On => true,
        Wait::Done => into < waiting::tiles::TICK,
        Wait::Over => into < waiting::tiles::GO,
    }
}

fn paint(bounds: Bounds<Pixels>, marks: &[Mark], scale: f32, ink: gpui::Hsla, window: &mut Window) {
    let unit = f32::from(bounds.size.width) / shape::UNITS * scale;
    let middle = bounds.center();
    let at = |x: f32, y: f32| point(middle.x + px(x * unit), middle.y + px(y * unit));
    for mark in marks {
        let (path, strength) = match mark {
            Mark::Tile { at: (x, y), side, corner, strength } => {
                let (half, corner) = (side / 2.0, corner.min(side / 2.0));
                let round = point(px(corner * unit), px(corner * unit));
                let mut path = PathBuilder::fill();
                path.move_to(at(x - half + corner, y - half));
                for (line, arc) in [
                    ((half - corner, -half), (half, -half + corner)),
                    ((half, half - corner), (half - corner, half)),
                    ((-half + corner, half), (-half, half - corner)),
                    ((-half, -half + corner), (-half + corner, -half)),
                ] {
                    path.line_to(at(x + line.0, y + line.1));
                    path.arc_to(round, px(0.0), false, true, at(x + arc.0, y + arc.1));
                }
                path.close();
                (path.build(), strength)
            }
            Mark::Line { points, width, strength } => {
                let mut path = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
                    line_width: width * unit,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..StrokeOptions::default()
                }));
                for (index, (x, y)) in points.iter().enumerate() {
                    if index == 0 { path.move_to(at(*x, *y)) } else { path.line_to(at(*x, *y)) }
                }
                (path.build(), strength)
            }
        };
        if let Ok(path) = path {
            window.paint_path(path, ink.opacity(*strength));
        }
    }
}

/// The tiles' clock: when they came, and what the wait came to when.
#[derive(Debug)]
struct Turning {
    since: Instant,
    wait: Wait,
    changed: Instant,
}

/// Merlin's spinner.
#[derive(IntoElement)]
pub struct Tiles {
    id: ElementId,
    size: f32,
    tone: Role,
    wait: Wait,
}

debug_fields!(Tiles { id, size, tone, wait });

/// The tiles, for as long as they are drawn.
pub fn tiles(id: impl Into<ElementId>, size: TilesSize) -> Tiles {
    Tiles { id: id.into(), size: size.points(), tone: Role::Accent, wait: Wait::On }
}

impl Tiles {
    pub fn tone(mut self, tone: Role) -> Self {
        self.tone = tone;
        self
    }
    pub fn wait(mut self, wait: Wait) -> Self {
        self.wait = wait;
        self
    }
}

impl RenderOnce for Tiles {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let now = Instant::now();
        let wait = self.wait;
        let state = window.use_keyed_state((self.id.clone(), "tiles"), cx, |_, _| Turning { since: now, wait, changed: now });
        let (t, into) = state.update(cx, |turning, _| {
            if turning.wait != wait {
                if wait == Wait::On {
                    turning.since = now;
                }
                (turning.wait, turning.changed) = (wait, now);
            }
            (now.duration_since(turning.since), now.duration_since(turning.changed))
        });
        if turns(wait, into) {
            window.request_animation_frame();
        }
        let ink = color(theme.colors.get(self.tone));
        let (marks, scale) = drawing(t, wait, into, self.size, theme.reduce_motion);
        canvas(|_, _, _| {}, move |bounds, (), window, _| paint(bounds, &marks, scale, ink, window))
            .size(pt(self.size))
            .flex_none()
    }
}

/// The tiles while `on`, and as they make way afterwards; then nothing.
/// What they make way for can come in over them at once.
pub fn tiles_while(id: impl Into<ElementId>, on: bool, size: TilesSize, window: &mut Window, cx: &mut App) -> Option<Tiles> {
    let id = id.into();
    let now = Instant::now();
    let state = window.use_keyed_state((id.clone(), "while"), cx, |_, _| (on, None::<Instant>));
    let leaves = state.update(cx, |(was, left), _| {
        if *was != on {
            *was = on;
            *left = (!on).then_some(now);
        }
        left.filter(|left| now.duration_since(*left) < waiting::tiles::GO).is_some()
    });
    (on || leaves).then(|| tiles(id, size).wait(if on { Wait::On } else { Wait::Over }))
}

/// The tiles while `busy`, and then `mark` in their place: it pops in as
/// they make way.
pub fn tiles_then(
    id: impl Into<ElementId>,
    busy: bool,
    size: TilesSize,
    mark: impl FnOnce(&mut Window, &mut App) -> AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = id.into();
    let reduce = theme(cx).reduce_motion;
    let waits = tiles_while((id.clone(), "tiles"), busy, size, window, cx);
    let since = use_since((id, "mark"), busy, true, window, cx).filter(|_| !reduce);
    let mark = (!busy).then(|| {
        let mark = mark(window, cx);
        let Some(since) = since.filter(|since| *since < waiting::tiles::MARK_SETTLES) else { return mark };
        window.request_animation_frame();
        let t = since.as_secs_f64();
        let there = (t / waiting::tiles::GO.as_secs_f64()).min(1.0) as f32;
        let grown = spring::pop().sample(waiting::tiles::MARK_FROM, 1.0, 0.0, t).0 as f32;
        div().opacity(there).scale(grown).child(mark).into_any_element()
    });
    div()
        .relative()
        .flex_none()
        .size(pt(size.points()))
        .flex()
        .items_center()
        .justify_center()
        .children(mark)
        .children(waits.map(|waits| div().absolute().inset_0().child(waits)))
        .into_any_element()
}

/// Draws `child` only where a light on its way across it falls: `middle` and
/// `half` are shares of its width.
struct Lit {
    child: AnyElement,
    middle: f32,
    half: f32,
}

/// The part of a light's half that is at full strength.
const SOLID: f32 = 0.16;

impl Element for Lit {
    type RequestLayoutState = ();
    type PrepaintState = ();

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
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let width = bounds.size.width;
        let band = Bounds::from_corners(
            point(bounds.left() + width * (self.middle - self.half), bounds.top()),
            point(bounds.left() + width * (self.middle + self.half), bounds.bottom()),
        );
        let length = width * (self.half * (1.0 - SOLID));
        let child = &mut self.child;
        window.with_fade_mask(FadeMask { bounds: band, edge: FadeEdge::Leading, length }, |window| {
            window.with_fade_mask(FadeMask { bounds: band, edge: FadeEdge::Trailing, length }, |window| child.paint(window, cx));
        });
    }
}

/// A light that crosses a line once, `since` it set off: `words` are that
/// line again in the light's colour, to lie on top of it, and show only where
/// it falls. Nothing once it is past.
pub fn sheen(words: impl IntoElement, since: Duration, window: &Window) -> Option<AnyElement> {
    use merlin_theme::motion::marks::copied;
    let t = since.as_secs_f64() / copied::LIGHT.as_secs_f64();
    if t >= 1.0 {
        return None;
    }
    window.request_animation_frame();
    let middle = mix(copied::FROM, copied::TO, Curve::SinInOut.ease(t)) as f32;
    Some(Lit { child: words.into_any_element(), middle, half: copied::HALF as f32 }.into_any_element())
}

/// A line at rest, or with a light passing over it while `busy`: `drawn`
/// draws it, twice while it is lit. With Reduce Motion it stands at full
/// strength.
pub fn lit(id: impl Into<ElementId>, busy: bool, drawn: impl Fn(&Theme) -> Div, window: &mut Window, cx: &mut App) -> AnyElement {
    use waiting::words as motion;
    let id = id.into();
    let theme = theme(cx);
    let moving = busy && !theme.reduce_motion;
    // Between rest and work the words dim and come back.
    let dim = use_tween(
        (id.clone(), "dim"),
        if moving { 1.0 } else { 0.0 },
        duration::BASE,
        curve::MOVE,
        theme.reduce_motion,
        window,
        cx,
    );
    if !moving && dim <= 0.0 {
        return drawn(&theme).into_any_element();
    }
    let since = use_since((id, "light"), moving, false, window, cx).unwrap_or_default();
    window.request_animation_frame();
    let round = (since.as_secs_f64() / motion::ROUND.as_secs_f64()).fract();
    let middle = mix(-motion::OUTSIDE, 1.0 + motion::OUTSIDE, round) as f32;
    div()
        .relative()
        .min_w_0()
        .child(drawn(&theme).opacity(mix(1.0, motion::REST, dim) as f32))
        .child(div().absolute().inset_0().opacity(dim as f32).child(Lit {
            child: drawn(&theme).into_any_element(),
            middle,
            half: (motion::WIDTH / 2.0) as f32,
        }))
        .into_any_element()
}

/// How a line of words that says how something is getting on shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Plain,
    /// A light passes over it.
    Busy,
    /// A tick draws itself before it.
    Done,
}

/// A line that says how something is getting on. New words roll up into the
/// place of the old, so nothing around it moves. Words too long for their
/// place go on below.
pub fn said(
    id: impl Into<ElementId>,
    words: impl Into<SharedString>,
    mood: Mood,
    variant: TextVariant,
    tone: Option<Role>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = id.into();
    let words: SharedString = words.into();
    let line = variant.style().line;
    let inner = id.clone();
    let drawn =
        turning((id.clone(), "line"), (words.clone(), mood), line, window, cx, move |(words, mood), since, window, cx| {
            let theme = theme(cx);
            let (drawn, moving) = tick_at(since, theme.reduce_motion);
            if *mood == Mood::Done && moving {
                window.request_animation_frame();
            }
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_t(Space::Xs)
                .when(*mood == Mood::Done, |line| {
                    line.child(tick(drawn, IconSize::Small, tone.unwrap_or(variant.default_tone()), &theme))
                })
                .child(div().min_w_0().child(lit(
                    (inner.clone(), words.clone()),
                    *mood == Mood::Busy,
                    |theme| text(words.clone(), variant, tone, theme),
                    window,
                    cx,
                )))
                .into_any_element()
        });
    div().id(id).role(AxRole::Status).aria_label(words).min_w_0().child(drawn).into_any_element()
}

#[cfg(test)]
mod tests {
    use merlin_theme::motion::waiting::tiles as motion;

    use super::*;

    const ON: Duration = Duration::from_secs(2);

    fn tiles_of(marks: &[Mark]) -> Vec<(f32, f32)> {
        marks.iter().filter_map(|mark| if let Mark::Tile { at, .. } = mark { Some(*at) } else { None }).collect()
    }

    #[test]
    fn three_tiles_take_turns_and_leave_one_place_empty() {
        let step = motion::STEP.as_secs_f64();
        let place = f64::from(shape::PLACE);
        for turn in 0..24 {
            // Just before the next one sets off, each is in a place of its own.
            let tiles = tiles_at((turn as f64 + 0.999) * step, 0.0);
            let mut corners: Vec<(bool, bool)> = tiles
                .iter()
                .map(|(x, y, _)| {
                    assert!((x.abs() - place).abs() < 0.1 && (y.abs() - place).abs() < 0.1, "{x} {y}");
                    (*x > 0.0, *y > 0.0)
                })
                .collect();
            corners.sort_unstable();
            corners.dedup();
            assert_eq!(corners.len(), 3);
            // Only one moves at a time, and nothing jumps as the turn passes.
            let after = tiles_at((turn as f64 + 1.0) * step, 0.0);
            for (a, b) in tiles.iter().zip(&after) {
                assert!((a.0 - b.0).abs() < 0.1 && (a.1 - b.1).abs() < 0.1 && (a.2 - b.2).abs() < 0.02);
            }
        }
    }

    #[test]
    fn the_one_that_moves_is_the_strongest() {
        let step = motion::STEP.as_secs_f64();
        for turn in 0..6 {
            let (before, after) = (tiles_at(turn as f64 * step, 0.0), tiles_at((turn as f64 + 0.5) * step, 0.0));
            let moved = |k: usize| (before[k].0 - after[k].0).hypot(before[k].1 - after[k].1);
            let mover = (0..3).max_by(|a, b| moved(*a).total_cmp(&moved(*b))).unwrap();
            assert!((0..3).all(|k| after[k].2 <= after[mover].2));
            assert!(after[mover].2 > 0.99);
        }
    }

    #[test]
    fn done_they_fly_into_one_whole_tick_and_stop() {
        let (marks, scale) = drawing(ON + motion::TICK, Wait::Done, motion::TICK, 16.0, false);
        assert!(tiles_of(&marks).is_empty(), "no tile is left over");
        assert_eq!(marks.len(), 3);
        assert!((scale - 1.0).abs() < 1e-3);
        let ends: Vec<_> = marks
            .iter()
            .map(|mark| match mark {
                Mark::Line { points, width, strength } => {
                    assert!((width - shape::LINE).abs() < 1e-3 && *strength == 1.0);
                    (points[0], *points.last().unwrap())
                }
                Mark::Tile { .. } => unreachable!(),
            })
            .collect();
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1) < 1e-3;
        assert!(near(ends[0].0, shape::TICK[0]) && near(ends[2].1, shape::TICK[2]));
        assert!(near(ends[0].1, ends[1].0) && near(ends[1].1, ends[2].0), "the three stretches meet");
        assert!(!turns(Wait::Done, motion::TICK) && turns(Wait::On, ON));
    }

    #[test]
    fn nothing_jumps_between_the_tiles_and_the_tick() {
        let mut last: Option<Vec<(f32, f32)>> = None;
        for ms in 0..=(motion::TICK.as_millis() as u64) {
            let into = Duration::from_millis(ms);
            let (marks, _) = drawing(ON + into, Wait::Done, into, 16.0, false);
            let mut now = tiles_of(&marks);
            now.sort_by(|a, b| (a.0 - a.1 * shape::LEFT_FIRST).total_cmp(&(b.0 - b.1 * shape::LEFT_FIRST)));
            if let Some(last) = last.filter(|last| last.len() == now.len()) {
                for (a, b) in last.iter().zip(&now) {
                    assert!((a.0 - b.0).hypot(a.1 - b.1) < 1.0, "at {ms} ms: {a:?} to {b:?}");
                }
            }
            last = Some(now);
        }
    }

    #[test]
    fn making_way_they_shrink_and_fade_to_nothing() {
        let strength = |into: Duration| {
            let (marks, scale) = drawing(ON, Wait::Over, into, 32.0, false);
            let strongest = marks
                .iter()
                .map(|mark| match mark {
                    Mark::Tile { strength, .. } | Mark::Line { strength, .. } => *strength,
                })
                .fold(0.0, f32::max);
            (strongest, scale)
        };
        assert!(strength(Duration::ZERO).0 > 0.9);
        let (end, scale) = strength(motion::GO);
        assert!(end < 1e-6 && (f64::from(scale) - motion::GO_TO).abs() < 1e-6);
    }

    #[test]
    fn with_reduce_motion_they_stand_still_and_only_breathe() {
        let at = |ms| drawing(Duration::from_millis(ms), Wait::On, Duration::ZERO, 16.0, true).0;
        assert_eq!(tiles_of(&at(1000)), tiles_of(&at(1700)));
        assert_ne!(at(1000), at(1700));
        let done = drawing(ON, Wait::Done, motion::TICK, 16.0, true).0;
        assert!(matches!(done.last(), Some(Mark::Line { strength, .. }) if *strength == 1.0));
    }
}

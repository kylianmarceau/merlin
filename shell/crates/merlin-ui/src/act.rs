//! Icons that act out their job, once as the pointer comes to them: a bell
//! swings from its top, a moon rocks, a key turns. The whole symbol moves,
//! and only the symbol. The others have one small move each
//! ([`crate::stir`]).

use std::f64::consts::PI;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, ElementId, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, SharedString, StrokeOptions,
    TransformationMatrix, Window, canvas, div, point, prelude::*, size,
};
use merlin_theme::motion::{Curve, acts, curve};
use merlin_theme::tokens::asking as shape;
use merlin_theme::{Rgba, Role, Theme};

use crate::icon::{IconSize, IconWeight, symbol_mask};
use crate::stir::{Stir, stirred_icon, use_stir};
use crate::style::{color, pt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Bell,
    Moon,
    Brush,
    Share,
    Camera,
    Microphone,
    Pin,
    Printer,
    Key,
    Flip,
    Drop,
    Cup,
}

/// Where a symbol is in its act, about a point given as shares of its square.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    about: (f64, f64),
    /// Points right and down, for an icon 16 points across.
    shift: (f64, f64),
    /// Degrees, clockwise.
    turn: f64,
    scale: (f64, f64),
}

impl Pose {
    const fn about(x: f64, y: f64) -> Self {
        Self { about: (x, y), shift: (0.0, 0.0), turn: 0.0, scale: (1.0, 1.0) }
    }

    /// Draws a symbol whose square is `bounds` in this pose: `paint` gets the
    /// square where it is to draw it, still upright.
    fn within(self, bounds: Bounds<Pixels>, window: &mut Window, paint: impl FnOnce(Bounds<Pixels>, &mut Window)) {
        let unit = f64::from(f32::from(bounds.size.width)) / UNITS;
        let shift = point(pt((self.shift.0 * unit) as f32), pt((self.shift.1 * unit) as f32));
        let about = point(bounds.size.width * self.about.0 as f32, bounds.size.height * self.about.1 as f32);
        let (moved, turn) = (bounds + shift, gpui::Radians(self.turn.to_radians() as f32));
        window.with_transform_xy(moved.origin + about, self.scale.0 as f32, self.scale.1 as f32, turn, |window| {
            paint(moved, window);
        });
    }
}

/// What the moves are measured for.
const UNITS: f64 = 16.0;

/// The symbol for where somebody is.
const PLACE: &str = "mappin";

fn fade(t: f64, power: f64) -> f64 {
    (1.0 - t).powf(power)
}

fn swing(t: f64, times: f64) -> f64 {
    (t * PI * times).sin()
}

/// Up and down, and a little up again.
fn hop(t: f64) -> f64 {
    if t < 0.53 { (PI * (t * 1.9).min(1.0)).sin() } else { (PI * (t - 0.53) / 0.47).sin() * 0.28 }
}

impl Act {
    pub fn of(symbol: &str) -> Option<Self> {
        Some(match symbol {
            "bell" | "bell.badge" | "bell.slash" => Self::Bell,
            "moon" => Self::Moon,
            "paintbrush" => Self::Brush,
            "square.and.arrow.up" => Self::Share,
            "camera" | "video" => Self::Camera,
            "mic" => Self::Microphone,
            "pin" | "pin.slash" | "mappin" => Self::Pin,
            "printer" => Self::Printer,
            "key" => Self::Key,
            "translate" | "character.bubble" => Self::Flip,
            "arrow.down.to.line" | "arrow.down" => Self::Drop,
            "cup.and.saucer" => Self::Cup,
            _ => return None,
        })
    }

    pub fn length(self) -> Duration {
        match self {
            Self::Bell => acts::BELL,
            Self::Moon => acts::MOON,
            Self::Brush => acts::BRUSH,
            Self::Share => acts::SHARE,
            Self::Camera => acts::CAMERA,
            Self::Microphone => acts::MICROPHONE,
            Self::Pin => acts::PIN,
            Self::Printer => acts::PRINTER,
            Self::Key => acts::KEY,
            Self::Flip => acts::FLIP,
            Self::Drop => acts::DROP,
            Self::Cup => acts::CUP,
        }
    }

    /// Where it is `t` of the way through, 0 to 1. It starts and ends as it
    /// rests.
    pub fn pose(self, t: f64) -> Pose {
        let t = t.clamp(0.0, 1.0);
        let both = |t: f64| Curve::Bezier(0.45, 0.0, 0.55, 1.0).ease(t.clamp(0.0, 1.0));
        let along = |from: f64, over: f64| ((t - from) / over).clamp(0.0, 1.0);
        match self {
            Self::Bell => Pose { turn: swing(t, 6.0) * 22.0 * fade(t, 1.4), ..Pose::about(0.5, 0.12) },
            Self::Moon => Pose { turn: -swing(t, 4.0) * 20.0 * fade(t, 1.4), ..Pose::about(0.5, 0.95) },
            Self::Brush => {
                let sweep = swing(t, 5.0) * fade(t, 0.8);
                Pose { shift: (sweep * 3.6, 0.0), turn: sweep * 16.0, ..Pose::about(0.6, 0.4) }
            }
            Self::Share => {
                let up = hop(t);
                Pose { shift: (0.0, -4.5 * up), scale: (1.0 - 0.1 * up, 1.0 + 0.1 * up), ..Pose::about(0.5, 0.6) }
            }
            Self::Camera => {
                let blink = hop(t);
                Pose { shift: (-2.5 * blink, 0.0), scale: (1.0 - 0.16 * blink, 1.0 + 0.03 * blink), ..Pose::about(0.35, 0.5) }
            }
            Self::Microphone => {
                let loud = swing(t, 4.0).abs() * fade(t, 0.6);
                Pose { scale: (1.0 + loud * 0.07, 1.0 + loud * 0.2), ..Pose::about(0.5, 0.9) }
            }
            Self::Pin => {
                let lifted = curve::SLIDE.ease(along(0.0, 0.55)) * (1.0 - along(0.55, 0.18));
                let sticks = 1.0 - 0.16 * (PI * along(0.7, 0.3)).sin();
                Pose { shift: (0.0, -5.0 * lifted), turn: -16.0 * lifted, scale: (1.0, sticks), ..Pose::about(0.5, 1.0) }
            }
            Self::Printer => Pose {
                shift: (0.0, -1.8 * swing(t, 5.0).abs() * fade(t, 0.4)),
                turn: swing(t, 5.0) * 3.0 * fade(t, 0.5),
                ..Pose::about(0.5, 1.0)
            },
            Self::Key => Pose { turn: 42.0 * (PI * both(t)).sin() * (1.0 + 0.1 * swing(t, 3.0)), ..Pose::about(0.31, 0.5) },
            Self::Flip => Pose { scale: ((PI * 2.0 * both(t)).cos(), 1.0), ..Pose::about(0.5, 0.5) },
            Self::Drop => {
                let lifted = curve::SLIDE.ease(along(0.0, 0.3)) * (1.0 - along(0.3, 0.16));
                let lands = 1.0 - 0.18 * (PI * along(0.44, 0.5)).sin() * fade(t, 0.4);
                Pose { shift: (0.0, -3.5 * lifted), scale: (1.0, lands), ..Pose::about(0.5, 1.0) }
            }
            Self::Cup => {
                Pose { turn: -24.0 * (PI * both(t)).sin(), shift: (0.0, -1.5 * (PI * t).sin()), ..Pose::about(0.35, 0.8) }
            }
        }
    }
}

/// An act between frames.
#[derive(Default)]
struct Stage {
    over: bool,
    since: Option<Instant>,
}

/// Where `act` is, while it is on: it starts as `over` turns true and runs
/// once to its end.
pub fn use_act(id: impl Into<ElementId>, act: Act, over: bool, reduce: bool, window: &mut Window, cx: &mut App) -> Option<Pose> {
    let stage = window.use_keyed_state(id, cx, |_, _| Stage::default());
    let now = Instant::now();
    let since = stage.update(cx, |stage, _| {
        let begins = over && !std::mem::replace(&mut stage.over, over);
        if begins && stage.since.is_none_or(|since| now.duration_since(since) >= act.length()) {
            stage.since = Some(now);
        }
        stage.since.map(|since| now.duration_since(since))
    })?;
    if reduce {
        return None;
    }
    if since < act.length() {
        window.request_animation_frame();
        return Some(act.pose(since.as_secs_f64() / act.length().as_secs_f64()));
    }
    None
}

/// An icon in its act. Painted as a mask, which turns as it is told to.
fn acting_icon(
    symbol: &SharedString,
    ink: Rgba,
    points: f32,
    weight: IconWeight,
    pose: Pose,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let image = symbol_mask(symbol, points, weight, window, cx);
    div()
        .flex_none()
        .size(pt(points))
        .children(image.map(|image| {
            canvas(
                |_, _, _| {},
                move |bounds: gpui::Bounds<gpui::Pixels>, (), window, _| {
                    let pixels = image.size(0).map(|side| side.0 as f32);
                    let fit = f32::from(bounds.size.width) / pixels.width.max(pixels.height).max(1.0);
                    let place = gpui::Bounds::centered_at(bounds.center(), pixels.map(|side| gpui::px(side * fit)));
                    let device = window.scale_factor();
                    let unit = points as f64 / UNITS;
                    let pivot =
                        bounds.origin + point(bounds.size.width * pose.about.0 as f32, bounds.size.height * pose.about.1 as f32);
                    let shift = point(pt((pose.shift.0 * unit) as f32), pt((pose.shift.1 * unit) as f32));
                    let back = point(-pivot.x, -pivot.y);
                    let moved = TransformationMatrix::unit()
                        .translate((pivot + shift).scale(device))
                        .rotate(gpui::Radians(pose.turn.to_radians() as f32))
                        .scale(size(pose.scale.0 as f32, pose.scale.1 as f32))
                        .translate(back.scale(device));
                    let _ = window.paint_image_mask(place, image, 0, moved, color(ink));
                },
            )
            .size_full()
        }))
        .into_any_element()
}

/// An icon with whatever it does while the pointer is `over` it: its act, or
/// the small move it has, on top of where its own state has it.
#[allow(clippy::too_many_arguments, reason = "an icon's look, and what it does")]
pub fn lively_icon(
    id: impl Into<ElementId>,
    symbol: impl Into<SharedString>,
    tone: Role,
    size: IconSize,
    weight: IconWeight,
    over: bool,
    own: Stir,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (id, symbol) = (id.into(), symbol.into());
    let acting = Act::of(&symbol).and_then(|act| use_act((id.clone(), "act"), act, over, theme.reduce_motion, window, cx));
    if let Some(pose) = acting {
        return acting_icon(&symbol, theme.colors.get(tone), size.points(), weight, pose, window, cx);
    }
    let stir = use_stir(id, &symbol, over, theme.reduce_motion, window, cx);
    stirred_icon(symbol, tone, size, weight, stir.and(own), theme, window, cx)
}

/// A place on a map, `points` across: the Mac's own pin is a needle, too thin
/// to lead a question with.
fn place_pin(ink: Rgba, points: f32, pose: Pose) -> AnyElement {
    let drawing = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            pose.within(bounds, window, |bounds, window| {
                let unit = bounds.size.width / shape::PIN_UNITS;
                let at = |x: f32, y: f32| bounds.origin + point(unit * x, unit * y);
                let mut line = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
                    line_width: f32::from(unit) * shape::PIN_LINE,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..StrokeOptions::default()
                }));
                let (middle, head, wide, foot) = (shape::PIN_UNITS / 2.0, shape::PIN_HEAD, shape::PIN_ROUND, shape::PIN_FOOT);
                let (left, right, bend) = (middle - wide, middle + wide, head + shape::PIN_BEND);
                line.move_to(at(middle, foot));
                line.cubic_bezier_to(at(left, head), at(middle, foot), at(left, bend));
                line.arc_to(point(unit * wide, unit * wide), pt(0.0), false, true, at(right, head));
                line.cubic_bezier_to(at(middle, foot), at(right, bend), at(middle, foot));
                line.close();
                let eye = shape::PIN_EYE;
                line.move_to(at(middle - eye, head));
                for x in [middle + eye, middle - eye] {
                    line.arc_to(point(unit * eye, unit * eye), pt(0.0), false, true, at(x, head));
                }
                line.close();
                if let Ok(line) = line.build() {
                    window.paint_path(line, color(ink));
                }
            });
        },
    );
    div().flex_none().size(pt(points)).child(drawing.size_full()).into_any_element()
}

/// A symbol `since` it began to act, or at rest: for one that is told when to
/// ([`crate::asking`]).
pub(crate) fn icon_at(
    symbol: &SharedString,
    ink: Rgba,
    points: f32,
    since: Option<Duration>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let pose = Act::of(symbol).zip(since).filter(|(act, since)| *since < act.length());
    let pose = pose.map_or(Pose::about(0.5, 0.5), |(act, since)| act.pose(since.as_secs_f64() / act.length().as_secs_f64()));
    if symbol == PLACE {
        return place_pin(ink, points, pose);
    }
    acting_icon(symbol, ink, points, IconWeight::Medium, pose, window, cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [&str; 12] = [
        "bell",
        "moon",
        "paintbrush",
        "square.and.arrow.up",
        "camera",
        "mic",
        "pin",
        "printer",
        "key",
        "translate",
        "arrow.down.to.line",
        "cup.and.saucer",
    ];

    #[test]
    fn every_act_starts_and_ends_at_rest_and_goes_somewhere_between() {
        for symbol in ALL {
            let act = Act::of(symbol).unwrap();
            for end in [0.0, 1.0] {
                let Pose { shift, turn, scale, .. } = act.pose(end);
                let still = shift.0.abs() + shift.1.abs() + turn.abs() + (scale.0 - 1.0).abs() + (scale.1 - 1.0).abs();
                assert!(still < 1e-6, "{act:?} at {end}: {still}");
            }
            let moved = (1..20).any(|step| act.pose(f64::from(step) / 20.0) != act.pose(0.0));
            assert!(moved && act.length() < Duration::from_secs(1), "{act:?}");
            assert_eq!(Stir::of(symbol), None, "{symbol} has one move, not two");
        }
    }

    #[test]
    fn no_act_makes_a_symbol_much_larger() {
        for symbol in ALL {
            for step in 0..=40 {
                let (x, y) = Act::of(symbol).unwrap().pose(f64::from(step) / 40.0).scale;
                assert!(x <= 1.08 && y <= 1.21, "{symbol}: {x} by {y}");
            }
        }
    }
}

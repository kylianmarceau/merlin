//! One glyph turning into another in a button: Reload into Stop, two
//! sheets into a tick that draws itself.

use std::time::Duration;

use gpui::{AnyElement, App, ElementId, IntoElement, LineCap, LineJoin, PathBuilder, PathStyle, StrokeOptions, Window, canvas};
use gpui::{div, point, prelude::*};
use merlin_theme::motion::{Curve, GLYPH_FROM, duration, marks::copied as motion, spring};
use merlin_theme::tokens::{marks as shape, waiting::UNITS};
use merlin_theme::{Rgba, Role, Theme};

use crate::icon::IconSize;
use crate::motion::{use_spring, use_tween};
use crate::style::{color, pt};

/// Where the tick's corners are in its square, and how thick its line is.
const TICK: [(f32, f32); 3] = [(0.2, 0.54), (0.41, 0.74), (0.8, 0.29)];
const TICK_LINE: f32 = 0.115;

/// The part of the tick drawn first, up to its corner.
fn tick_corner() -> f32 {
    let length = |a: (f32, f32), b: (f32, f32)| (b.0 - a.0).hypot(b.1 - a.1);
    let (short, long) = (length(TICK[0], TICK[1]), length(TICK[1], TICK[2]));
    short / (short + long)
}

/// The line `drawn` of the way along the tick, 0 to 1, as corners to join.
fn tick_line(drawn: f32) -> Vec<(f32, f32)> {
    let toward = |a: (f32, f32), b: (f32, f32), t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    let corner = tick_corner();
    if drawn <= corner {
        vec![TICK[0], toward(TICK[0], TICK[1], drawn / corner)]
    } else {
        vec![TICK[0], TICK[1], toward(TICK[1], TICK[2], (drawn - corner) / (1.0 - corner))]
    }
}

/// How much of a tick is drawn `since` it was asked for: it waits a moment,
/// then draws. True while it still moves.
pub fn tick_at(since: Duration, reduce: bool) -> (f64, bool) {
    if reduce {
        return (1.0, false);
    }
    let into = since.saturating_sub(duration::TICK_DELAY).as_secs_f64() / duration::TICK.as_secs_f64();
    (Curve::CubicOut.ease(into.min(1.0)), into < 1.0)
}

/// A tick, `drawn` of the way.
pub fn tick(drawn: f64, size: IconSize, tone: Role, theme: &Theme) -> impl IntoElement + use<> {
    tick_ink(drawn, size.points(), theme.colors.get(tone))
}

/// [`tick`] in a size and colour of its own.
pub fn tick_ink(drawn: f64, points: f32, ink: Rgba) -> impl IntoElement {
    let ink = color(ink);
    let drawn = drawn.clamp(0.0, 1.0) as f32;
    div().flex_none().size(pt(points)).when(drawn > 0.0, |square| {
        square.child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    let at =
                        |(x, y): (f32, f32)| point(bounds.left() + bounds.size.width * x, bounds.top() + bounds.size.height * y);
                    let mut line = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
                        line_width: f32::from(bounds.size.width) * TICK_LINE,
                        line_cap: LineCap::Round,
                        line_join: LineJoin::Round,
                        ..StrokeOptions::default()
                    }));
                    for (index, corner) in tick_line(drawn).into_iter().enumerate() {
                        if index == 0 { line.move_to(at(corner)) } else { line.line_to(at(corner)) }
                    }
                    if let Ok(line) = line.build() {
                        window.paint_path(line, ink);
                    }
                },
            )
            .size_full(),
        )
    })
}

/// How far the two sheets of a copy have closed, 0 apart and 1 when they are
/// the tick.
pub fn use_sheets(id: impl Into<ElementId>, copied: bool, reduce: bool, window: &mut Window, cx: &mut App) -> f64 {
    use_spring(id, spring::glide(), f64::from(u8::from(copied)), reduce, window, cx)
}

/// Copying: two sheets that close up and turn into a tick, which is `drawn`
/// of the way. `shut` is from [`use_sheets`].
pub fn sheets(shut: f64, drawn: f64, size: IconSize, tone: Role, theme: &Theme) -> AnyElement {
    let t = shut.clamp(0.0, 1.0);
    let part = |from: f64| ((t - from) / (1.0 - from)).clamp(0.0, 1.0);
    let (left, there) = (1.0 - part(motion::SHEETS_FADE), part(motion::TICK_FROM));
    let ink = color(theme.colors.get(tone)).opacity(left as f32);
    let close = (motion::CLOSE * shut) as f32;
    let drawing = canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let unit = bounds.size.width / UNITS;
            let at = |x: f32, y: f32| bounds.origin + point(unit * x, unit * y);
            let mut line = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
                line_width: f32::from(unit) * shape::SHEET_LINE,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..StrokeOptions::default()
            }));
            let corner = shape::SHEET_CORNER;
            let turn = point(unit * corner, unit * corner);
            let none = pt(0.0);
            // The one behind: open where the front one covers it.
            let (near, far, open) = shape::SHEET_BEHIND;
            let back = |x: f32, y: f32| at(x + close, y + close);
            line.move_to(back(far, open));
            line.line_to(back(far, near + corner));
            line.arc_to(turn, none, false, false, back(far - corner, near));
            line.line_to(back(near + corner, near));
            line.arc_to(turn, none, false, false, back(near, near + corner));
            line.line_to(back(near, far - corner));
            line.arc_to(turn, none, false, false, back(near + corner, far));
            line.line_to(back(open, far));
            let (near, far) = shape::SHEET_FRONT;
            let front = |x: f32, y: f32| at(x - close, y - close);
            line.move_to(front(near + corner, near));
            for (to, round) in [
                ((far - corner, near), (far, near + corner)),
                ((far, far - corner), (far - corner, far)),
                ((near + corner, far), (near, far - corner)),
                ((near, near + corner), (near + corner, near)),
            ] {
                line.line_to(front(to.0, to.1));
                line.arc_to(turn, none, false, true, front(round.0, round.1));
            }
            line.close();
            if let Ok(line) = line.build() {
                window.paint_path(line, ink);
            }
        },
    );
    let grown = (motion::TICK_SIZE + (1.0 - motion::TICK_SIZE) * t) as f32;
    div()
        .relative()
        .flex_none()
        .size(pt(size.points()))
        .when(left > 0.0, |square| square.child(drawing.absolute().inset_0()))
        .when(there > 0.0, |square| {
            let tick = tick(drawn, size, Role::TextAccent, theme);
            square.child(div().absolute().inset_0().opacity(there as f32).scale(grown).child(tick))
        })
        .into_any_element()
}

/// How far a glyph has turned into its other one, 0 to 1: quickly there,
/// more slowly back.
pub fn use_swap(id: impl Into<ElementId>, on: bool, reduce: bool, window: &mut Window, cx: &mut App) -> f64 {
    let (target, length) = if on { (1.0, duration::BASE) } else { (0.0, duration::GLYPH_BACK) };
    use_tween(id, target, length, Curve::CubicOut, reduce, window, cx)
}

/// `from` and `to` in one square, `swapped` of the way between them: the one
/// leaving shrinks and fades as the other grows in its place.
pub fn swap(from: impl IntoElement, to: impl IntoElement, swapped: f64) -> AnyElement {
    let sized = |there: f64| (GLYPH_FROM + (1.0 - GLYPH_FROM) * there) as f32;
    let away = 1.0 - swapped;
    div()
        .relative()
        .flex_none()
        .child(div().opacity(away as f32).when(away < 1.0, |glyph| glyph.scale(sized(away))).child(from))
        .when(swapped > 0.0, |square| {
            square.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity(swapped as f32)
                    .when(swapped < 1.0, |glyph| glyph.scale(sized(swapped)))
                    .child(to),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tick_waits_then_draws_its_short_stroke_first() {
        assert_eq!(tick_at(Duration::ZERO, false), (0.0, true));
        assert_eq!(tick_at(duration::TICK_DELAY, false), (0.0, true));
        assert_eq!(tick_at(duration::TICK_DELAY + duration::TICK, false), (1.0, false));
        assert_eq!(tick_at(Duration::ZERO, true), (1.0, false), "no motion with Reduce Motion");
        assert_eq!(tick_line(0.0), [TICK[0], TICK[0]]);
        assert_eq!(tick_line(tick_corner() / 2.0).len(), 2, "not round the corner yet");
        let whole = tick_line(1.0);
        assert_eq!(whole.len(), 3);
        assert!((whole[2].0 - TICK[2].0).abs() < 1e-5 && (whole[2].1 - TICK[2].1).abs() < 1e-5);
    }
}

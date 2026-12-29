//! What fits in the sidebar's header, and the Downloads glyph it shares
//! with the tab strip.
use std::f32::consts::TAU;

use gpui::{App, Bounds, IntoElement, PathBuilder, Pixels, Styled, Window, canvas, point};
use merlin_theme::motion::{curve, duration};
use merlin_theme::tokens::{geometry, space};

use crate::feedback::arc;
use crate::motion::{Segment, sequence, use_since};
use crate::style::pt;

/// How much of the circle's ink stays as the ring's track.
const TRACK: f32 = 0.25;

/// How many of the header's two buttons, Downloads then More, fit beside
/// the Space's title in `room`. It goes by the width alone: the same
/// buttons stay put whatever a Space is called.
pub fn header_controls(room: f32) -> usize {
    let spare = room - geometry::SPACE_TITLE_MIN;
    (spare / (geometry::CONTROL + space::HAIR)).floor().clamp(0.0, 2.0) as usize
}

/// An arrow in a circle, on a 20-unit grid. While files arrive the circle
/// fades to a track for the progress ring drawn over it.
pub fn download_mark(ink: gpui::Hsla, active: bool, dip: f32) -> impl IntoElement {
    let side = geometry::DOWNLOAD_MARK;
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, (), window, _| {
            let unit = side / 20.0;
            let at = |x, y| bounds.origin + point(pt(unit * x), pt(unit * y));
            let stroke = unit * 1.55;
            let mut circle = PathBuilder::stroke(pt(if active { geometry::RING_STROKE } else { stroke }));
            let radius = side / 2.0 - if active { geometry::RING_STROKE } else { stroke } / 2.0;
            circle.add_polygon(&arc(bounds.center(), radius, 0.0, TAU), true);
            if let Ok(circle) = circle.build() {
                window.paint_path(circle, if active { ink.opacity(TRACK) } else { ink });
            }
            let mut path = PathBuilder::stroke(pt(stroke));
            if let gpui::PathStyle::Stroke(style) = &mut path.style {
                style.line_cap = gpui::LineCap::Round;
                style.line_join = gpui::LineJoin::Round;
            }
            path.move_to(at(10.0, 6.0 + dip));
            path.line_to(at(10.0, 13.6 + dip));
            path.move_to(at(6.9, 10.6 + dip));
            path.line_to(at(10.0, 13.6 + dip));
            path.line_to(at(13.1, 10.6 + dip));
            if let Ok(path) = path.build() {
                window.paint_path(path, ink);
            }
        },
    )
    .size(pt(side))
    .flex_none()
}

/// An arrow onto a line, on an 18-unit grid: Downloads at the end of the tabs
/// along the top, where a ring shows only while files arrive.
pub fn download_arrow(ink: gpui::Hsla, dip: f32) -> impl IntoElement {
    let side = geometry::ICON_MEDIUM;
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, (), window, _| {
            let unit = side / 18.0;
            let at = |x, y| bounds.origin + point(pt(unit * x), pt(unit * y));
            let mut path = PathBuilder::stroke(pt(unit * 1.7));
            if let gpui::PathStyle::Stroke(style) = &mut path.style {
                style.line_cap = gpui::LineCap::Round;
                style.line_join = gpui::LineJoin::Round;
            }
            path.move_to(at(9.0, 2.7 + dip));
            path.line_to(at(9.0, 11.3 + dip));
            path.move_to(at(5.5, 8.0 + dip));
            path.line_to(at(9.0, 11.5 + dip));
            path.line_to(at(12.5, 8.0 + dip));
            path.move_to(at(3.2, 14.8));
            path.line_to(at(14.8, 14.8));
            if let Ok(path) = path.build() {
                window.paint_path(path, ink);
            }
        },
    )
    .size(pt(side))
    .flex_none()
}

/// Lift the point slightly, dip it towards the circle's edge and return to rest.
pub fn hover_dip(over: bool, window: &mut Window, cx: &mut App) -> f32 {
    let Some(elapsed) = use_since("download-hover", over, true, window, cx).filter(|_| over) else { return 0.0 };
    let (shift, done) = sequence(
        0.0,
        &[
            Segment::new(-1.1, duration::GROW, curve::MOVE),
            Segment::new(0.85, duration::BASE, curve::MOVE),
            Segment::new(0.0, duration::FAST, curve::MOVE),
        ],
        elapsed,
    );
    if !done {
        window.request_animation_frame();
    }
    shift as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloads_goes_up_before_more_and_neither_squeezes_the_title() {
        let button = geometry::CONTROL + space::HAIR;
        assert_eq!(header_controls(geometry::SPACE_TITLE_MIN + button - 1.0), 0);
        assert_eq!(header_controls(geometry::SPACE_TITLE_MIN + button), 1);
        assert_eq!(header_controls(geometry::SPACE_TITLE_MIN + 2.0 * button - 1.0), 1);
        assert_eq!(header_controls(geometry::SPACE_TITLE_MIN + 2.0 * button), 2);
        assert_eq!(header_controls(400.0), 2);
        assert_eq!(header_controls(0.0), 0);
    }
}

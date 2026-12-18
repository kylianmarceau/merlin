//! Header and footer sizing, and the Ripple glyph shared with the tab strip.
use gpui::{App, Bounds, IntoElement, PathBuilder, Pixels, Styled, Window, canvas, point};
use merlin_theme::motion::{curve, duration};
use merlin_theme::tokens::{geometry, space};

use crate::motion::{Segment, sequence, use_since};
use crate::style::pt;

/// Reserve the full name first. Hide direct shortcuts before truncating
/// the name, and keep the chevron even in a narrow, floating sidebar.
pub fn shortcut_count(room: f32, name: f32, others: usize) -> usize {
    let picker = geometry::SPACE_ART + geometry::CHEVRON + 2.0 * space::SM + name.ceil();
    let capacity = ((room - picker) / geometry::CONTROL).floor().max(0.0) as usize;
    others.min(2).min(capacity)
}

/// Leave room for both the resting label and the status. Keep the hit
/// target and popover anchor still when a transfer starts or finishes.
pub fn download_width(room: f32, words: f32) -> f32 {
    let needed = geometry::CONTROL + space::XS + words;
    if room < needed { geometry::CONTROL } else { (needed + space::SM).min(room) }
}

/// Ripple uses a 20-unit grid. Its open oval gives way to the progress
/// ring around a smaller version of the same arrow.
pub fn ripple(ink: gpui::Hsla, active: bool, dip: f32) -> impl IntoElement {
    let side = if active { geometry::ICON_LARGE - geometry::HAIRLINE } else { geometry::ICON + geometry::HAIRLINE };
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, (), window, _| {
            let unit = side / 20.0;
            let at = |x, y| bounds.origin + point(pt(unit * x), pt(unit * y));
            let arrow = |x: f32, y: f32| if active { at(3.0 + x * 0.7, 5.0 + y * 0.7) } else { at(x, y + dip) };
            let mut path = PathBuilder::stroke(pt(unit * if active { 1.5 } else { 1.55 }));
            if let gpui::PathStyle::Stroke(style) = &mut path.style {
                style.line_cap = gpui::LineCap::Round;
                style.line_join = gpui::LineJoin::Round;
            }
            path.move_to(arrow(10.0, 2.1));
            path.line_to(arrow(10.0, 12.2));
            path.move_to(arrow(6.0, 8.1));
            path.line_to(arrow(10.0, 12.2));
            path.line_to(arrow(14.0, 8.1));
            if !active {
                path.move_to(at(5.2, 11.6));
                path.cubic_bezier_to(at(2.0, 14.2), at(3.2, 12.2), at(2.0, 13.1));
                path.cubic_bezier_to(at(10.0, 17.5), at(2.0, 16.1), at(5.5, 17.5));
                path.cubic_bezier_to(at(18.0, 14.2), at(14.5, 17.5), at(18.0, 16.1));
                path.cubic_bezier_to(at(14.8, 11.6), at(18.0, 13.1), at(16.8, 12.2));
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, ink);
            }
        },
    )
    .size(pt(side))
    .flex_none()
}

/// Lift the point slightly, dip it into the oval and return to rest.
pub fn hover_dip(over: bool, window: &mut Window, cx: &mut App) -> f32 {
    let Some(elapsed) = use_since("ripple-hover", over, true, window, cx).filter(|_| over) else { return 0.0 };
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
    fn header_prioritizes_the_current_name_and_never_invents_shortcuts() {
        let room = |width| width - geometry::SIDEBAR_COLLAPSED_INSET - geometry::SIDEBAR_INSET;
        assert_eq!(shortcut_count(room(231.0), 37.0, 0), 0);
        assert_eq!(shortcut_count(room(231.0), 37.0, 1), 1);
        assert_eq!(shortcut_count(room(231.0), 37.0, 11), 2);
        assert_eq!(shortcut_count(room(206.0), 37.0, 11), 1);
        assert_eq!(shortcut_count(room(180.0), 37.0, 11), 0);
        assert_eq!(shortcut_count(room(231.0), 230.0, 11), 0);
        assert_eq!(shortcut_count(room(180.0) - geometry::CONTROL, 37.0, 1), 0);
    }

    #[test]
    fn download_caption_yields_to_controls_in_narrow_footers() {
        for room in [28.0, 84.0, 96.0] {
            assert_eq!(download_width(room, 65.0), geometry::CONTROL);
        }
        assert_eq!(download_width(97.0, 65.0), 97.0);
        assert_eq!(download_width(106.0, 65.0), download_width(300.0, 65.0));
    }
}

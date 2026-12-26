//! Merlin's falcon, drawn: six feathers that pivot about the shoulder of the
//! original mark, in its own 24 × 30 coordinates at any backing scale.

use gpui::{Bounds, IntoElement, PathBuilder, Pixels, Styled, canvas, linear_color_stop, linear_gradient, point};
use merlin_theme::tokens::new_tab::{FALCON_RISE, Falcon};

use crate::style::{color, pt};

/// How it holds itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stance {
    /// How far each feather is turned for every one above it, in degrees.
    pub turns: [f32; 6],
    /// How far it has folded away, 0 to 1.
    pub fold: f32,
    /// This much lower than its place.
    pub down: f32,
}

/// The falcon `mark` wide, in the middle of its parent.
pub fn falcon(mark: f32, stance: Stance, inks: Falcon) -> impl IntoElement {
    let Stance { turns, fold, down } = stance;
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let unit = mark / 24. * (1. - 0.2 * fold);
            let center = bounds.center();
            let at = |x: f32, y: f32| {
                point(center.x + pt((x - 11.) * unit), center.y + pt((y - 6.) * unit + FALCON_RISE * fold + down))
            };
            for (i, ink) in inks.feathers.into_iter().enumerate().rev() {
                // Under the body, shut.
                if turns[i].abs() < 0.01 {
                    continue;
                }
                let (s, c) = ((i + 1) as f32 * turns[i]).to_radians().sin_cos();
                let p = |x: f32, y: f32| {
                    let (dx, dy) = (x - 16.85, y - 8.58);
                    at(16.85 + c * dx - s * dy, 8.58 + s * dx + c * dy)
                };
                let mut wing = PathBuilder::fill();
                wing.move_to(p(0.55, 2.46));
                wing.cubic_bezier_to(p(14.6, 5.77), p(4.57, 5.86), p(11.57, 3.45));
                wing.cubic_bezier_to(p(17., 8.55), p(16.45, 7.), p(15.92, 8.95));
                wing.line_to(p(16.66, 9.85));
                wing.line_to(p(13., 10.71));
                wing.cubic_bezier_to(p(0.55, 2.46), p(8.14, 10.66), p(2.18, 6.72));
                wing.close();
                if let Ok(path) = wing.build() {
                    window.paint_path(path, color(ink));
                }
            }
            let mut bird = PathBuilder::fill();
            bird.move_to(at(0.55, 2.46));
            bird.cubic_bezier_to(at(14.6, 5.77), at(4.57, 5.86), at(11.57, 3.45));
            bird.cubic_bezier_to(at(16.86, 8.58), at(16.45, 7.), at(15.92, 8.95));
            bird.cubic_bezier_to(at(19.29, 8.05), at(17.52, 8.34), at(18.21, 7.89));
            bird.cubic_bezier_to(at(20.97, 8.69), at(20.16, 8.03), at(20.36, 8.49));
            bird.curve_to(at(21.36, 9.63), at(21.6, 8.93));
            bird.cubic_bezier_to(at(20.19, 9.41), at(21.16, 9.23), at(20.8, 9.12));
            bird.cubic_bezier_to(at(18.33, 11.63), at(19.2, 9.96), at(18.88, 10.34));
            bird.cubic_bezier_to(at(12.45, 16.06), at(16.92, 14.84), at(14.83, 15.48));
            bird.cubic_bezier_to(at(5., 19.54), at(9.15, 16.94), at(6.7, 17.57));
            bird.cubic_bezier_to(at(13., 10.71), at(6.33, 16.38), at(9.08, 12.92));
            bird.cubic_bezier_to(at(0.55, 2.46), at(8.14, 10.66), at(2.18, 6.72));
            bird.close();
            if let Ok(path) = bird.build() {
                let body = inks.body.map(color);
                let ink = linear_gradient(159., linear_color_stop(body[0], 0.14), linear_color_stop(body[1], 0.96));
                window.paint_path(path, ink);
            }
        },
    )
    .size_full()
}

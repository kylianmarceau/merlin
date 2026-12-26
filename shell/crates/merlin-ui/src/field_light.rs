//! The light round the new tab page's field: from under the falcon it runs
//! both ways and meets at the foot. A fine bright line, and the soft one
//! that falls from it.

use std::f32::consts::PI;

use gpui::{
    Bounds, IntoElement, PathBuilder, Pixels, Styled, Window, canvas, fill, linear_color_stop, linear_gradient, point, px,
};
use merlin_theme::Mode;
use merlin_theme::blend::{Hue, along};
use merlin_theme::motion::new_tab::Light;
use merlin_theme::tokens::new_tab::light as token;

use crate::style::{color, pt};
use crate::surface::shadow_of;

/// Darker than this it isn't drawn.
const FAINTEST: f32 = 0.004;

/// Half of a round rectangle's edge, from the middle of its top to the
/// middle of its foot.
#[derive(Clone, Copy, Debug)]
struct Edge {
    width: f32,
    height: f32,
    radius: f32,
}

/// Which way a piece of it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Run {
    Across,
    Down,
    Round,
}

impl Edge {
    fn top(self) -> f32 {
        self.width / 2.0 - self.radius
    }

    fn arc(self) -> f32 {
        PI * self.radius / 2.0
    }

    fn side(self) -> f32 {
        self.height - 2.0 * self.radius
    }

    fn length(self) -> f32 {
        2.0 * (self.top() + self.arc()) + self.side()
    }

    /// Where `along` of the way is, from the middle of the top.
    fn at(self, along: f32) -> (f32, f32) {
        let Self { width, height, radius } = self;
        let mut rest = along;
        if rest < self.top() {
            return (rest, 0.0);
        }
        rest -= self.top();
        if rest < self.arc() {
            let (sin, cos) = (rest / radius).sin_cos();
            return (self.top() + radius * sin, radius - radius * cos);
        }
        rest -= self.arc();
        if rest < self.side() {
            return (width / 2.0, radius + rest);
        }
        rest -= self.side();
        if rest < self.arc() {
            let (sin, cos) = (rest / radius).sin_cos();
            return (self.top() + radius * cos, height - radius + radius * sin);
        }
        (self.top() - (rest - self.arc()), height)
    }

    /// The pieces it is drawn in: where each starts and ends.
    fn pieces(self) -> impl Iterator<Item = (Run, f32, f32)> {
        let runs = [
            (Run::Across, self.top(), token::ALONG),
            (Run::Round, self.arc(), token::CORNER),
            (Run::Down, self.side(), token::SIDE),
            (Run::Round, self.arc(), token::CORNER),
            (Run::Across, self.top(), token::ALONG),
        ];
        let mut from = 0.0;
        runs.into_iter().flat_map(move |(run, long, count)| {
            let start = from;
            from += long;
            let step = long / count as f32;
            (0..count).map(move |i| (run, start + step * i as f32, start + step * (i + 1) as f32))
        })
    }
}

fn paint(edge: Edge, light: Light, ramp: [Hue; 3], mode: Mode, bounds: Bounds<Pixels>, window: &mut Window) {
    let long = edge.length();
    let ink = |at: f32, share: f32| {
        let t = at / long;
        let ink = token::ink(mode, along(&ramp, t), light.at(t).clamp(0.0, 1.0));
        ink.with_alpha(ink.a * share)
    };
    let foot = point(bounds.center().x, bounds.top());
    // The soft light first, all of it under the line.
    for soft in [true, false] {
        for side in [1.0, -1.0] {
            for (run, from, to) in edge.pieces() {
                let middle = ink((from + to) / 2.0, 1.0);
                if middle.a < FAINTEST {
                    continue;
                }
                let place = |along: f32| {
                    let (x, y) = edge.at(along);
                    foot + point(pt(side * x), pt(y))
                };
                let (a, b) = (place(from), place(to));
                let around = |thick: f32| {
                    let half = pt(thick / 2.0);
                    // A piece of a corner is a dot: turned boxes can't glow.
                    let (across, down) = match run {
                        Run::Across => (px(0.0), half),
                        Run::Down => (half, px(0.0)),
                        Run::Round => (half, half),
                    };
                    let (low, high) = (point(a.x.min(b.x), a.y.min(b.y)), point(a.x.max(b.x), a.y.max(b.y)));
                    let spread = point(across, down);
                    Bounds::from_corners(low - spread, high + spread)
                };
                if soft {
                    let mut fall = token::FALL;
                    if run == Run::Round {
                        // As much light as the piece it stands for has.
                        fall.opacity *= (to - from) / (to - from + token::HALO);
                    }
                    let tint = middle.with_alpha(1.0);
                    fall.opacity *= middle.a;
                    window.paint_drop_shadows(around(token::HALO), Default::default(), &shadow_of(fall, tint, false));
                    continue;
                }
                match run {
                    Run::Across => {
                        let turn = if a.x < b.x { 90.0 } else { 270.0 };
                        let line = linear_gradient(
                            turn,
                            linear_color_stop(color(ink(from, 1.0)), 0.0),
                            linear_color_stop(color(ink(to, 1.0)), 1.0),
                        );
                        window.paint_quad(fill(around(token::LINE), line));
                    }
                    Run::Down => window.paint_quad(fill(around(token::LINE), color(middle))),
                    Run::Round => {
                        let mut line = PathBuilder::stroke(pt(token::LINE));
                        line.move_to(a);
                        line.line_to(b);
                        if let Ok(line) = line.build() {
                            window.paint_path(line, color(middle));
                        }
                    }
                }
            }
        }
    }
}

/// `light` round its parent, whose corners are `radius`.
pub fn field_light(light: Light, ramp: [Hue; 3], mode: Mode, radius: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let edge = Edge { width: bounds.size.width.into(), height: bounds.size.height.into(), radius };
            if edge.top() > 0.0 && edge.side() >= 0.0 {
                paint(edge, light, ramp, mode, bounds, window);
            }
        },
    )
    .absolute()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGE: Edge = Edge { width: 510.0, height: 58.0, radius: 18.0 };

    #[test]
    fn it_runs_from_the_middle_of_the_top_to_the_middle_of_the_foot() {
        let near = |(x, y): (f32, f32), (a, b): (f32, f32)| (x - a).abs() < 0.01 && (y - b).abs() < 0.01;
        assert!(near(EDGE.at(0.0), (0.0, 0.0)));
        assert!(near(EDGE.at(EDGE.top() + EDGE.arc()), (255.0, 18.0)));
        assert!(near(EDGE.at(EDGE.length()), (0.0, 58.0)));
        let half = EDGE.at(EDGE.length() / 2.0);
        assert!(near(half, (255.0, 29.0)), "{half:?}");
    }

    #[test]
    fn its_pieces_leave_no_gap() {
        let pieces: Vec<_> = EDGE.pieces().collect();
        assert_eq!(pieces.len(), 2 * (token::ALONG + token::CORNER) + token::SIDE);
        assert!(pieces.windows(2).all(|pair| (pair[0].2 - pair[1].1).abs() < 0.001));
        assert!((pieces.last().unwrap().2 - EDGE.length()).abs() < 0.001);
    }
}

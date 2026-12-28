//! Merlin's tulip in flat colours: three petals that turn about its foot, in
//! the logo's own 1024 units at any backing scale. `painted_tulip.rs` has the
//! one with brush strokes.

use gpui::{Bounds, IntoElement, Path, PathBuilder, Pixels, Styled, canvas, fill, point, size};
use merlin_theme::Rgba;
use merlin_theme::tokens::new_tab::tulip::{DROP, FOOT, GATHER, SHUT};

use crate::style::{color, pt};

type At = (f32, f32);

/// Where petal `index` puts a point of the logo while it is `open`: 0 is a
/// bud, 1 the logo, and a little past it is wide open.
pub(crate) fn turned(index: usize, open: f32) -> impl Fn(At) -> At {
    let shut = 1. - open;
    let (sin, cos, by) = match index {
        0 => (0., 1., (0., DROP * shut)),
        _ => {
            let side = if index == 1 { 1. } else { -1. };
            let (sin, cos) = (side * SHUT * shut).to_radians().sin_cos();
            let (x, y) = GATHER[index - 1];
            (sin, cos, (x * shut.max(0.), y * shut.max(0.)))
        }
    };
    move |(x, y)| {
        let (x, y) = (x - FOOT.0, y - FOOT.1);
        (FOOT.0 + cos * x - sin * y + by.0, FOOT.1 + sin * x + cos * y + by.1)
    }
}

/// The right petal, from its tip: down the outside to the base, and back up.
/// Its corners are rounded.
const PETAL: (At, [[At; 3]; 6]) = (
    (778.8, 297.1),
    [
        [(785., 344.7), (793.5, 410.4), (793.5, 465.)],
        [(793.5, 635.), (684., 761.), (512., 761.)],
        [(494.9, 761.), (477.2, 760.1), (462.6, 758.3)],
        [(456.6, 757.6), (452.6, 752.8), (452.2, 746.7)],
        [(440.7, 569.6), (528.2, 345.7), (763.1, 286.3)],
        [(772.2, 284.), (777.6, 288.), (778.8, 297.1)],
    ],
);
/// The middle one, from the right of its tip. Its foot is behind the others.
const MIDDLE: (At, [[At; 3]; 4]) = (
    (523.2, 203.),
    [
        [(580., 270.), (664., 416.), (600., 540.)],
        [(570., 540.), (454., 540.), (424., 540.)],
        [(360., 416.), (444., 270.), (500.8, 203.)],
        [(506.8, 195.8), (517.2, 195.8), (523.2, 203.)],
    ],
);

fn petal(index: usize, place: impl Fn(At) -> gpui::Point<Pixels>) -> Option<Path> {
    let (start, curves): (At, &[[At; 3]]) = if index == 0 { (MIDDLE.0, &MIDDLE.1) } else { (PETAL.0, &PETAL.1) };
    // The left petal is the right one's mirror.
    let at = |(x, y): At| place(if index == 1 { (2. * FOOT.0 - x, y) } else { (x, y) });
    let mut path = PathBuilder::fill();
    path.move_to(at(start));
    for [a, b, to] in curves {
        path.cubic_bezier_to(at(*to), at(*a), at(*b));
    }
    path.close();
    path.build().ok()
}

/// A small tulip in the middle of its parent, `tall` from its tip to the end
/// of its stem. `inks` are the petals', the middle one's first.
pub fn tulip(tall: f32, open: f32, inks: [Rgba; 3], stem: Rgba) -> impl IntoElement {
    /// From the tip of the logo to the end of this one's stem.
    const TOP: f32 = 190.;
    const END: f32 = 950.;
    const STEM: f32 = 48.;
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let unit = tall / (END - TOP);
            let center = bounds.center();
            let place = |(x, y): At| center + point(pt((x - FOOT.0) * unit), pt((y - (TOP + END) / 2.) * unit));
            let stalk = Bounds::new(place((FOOT.0 - STEM / 2., 740.)), size(pt(STEM * unit), pt((END - 740.) * unit)));
            window.paint_quad(fill(stalk, color(stem)));
            for (index, ink) in inks.into_iter().enumerate() {
                let turn = turned(index, open);
                if let Some(path) = petal(index, |at| place(turn(at))) {
                    window.paint_path(path, color(ink));
                }
            }
        },
    )
    .size_full()
}

/// The flower dot by dot, for Signal's display: open, half open and shut. 2
/// is the petal behind, 3 the left one and 4 the right one, with a dark line
/// between them.
const FLOWER: [[&[u8; DOTS_WIDE]; 12]; 3] = [
    [
        b".......2.......",
        b"3.....222.....4",
        b"33...22222...44",
        b"3333.2222..4444",
        b"33333.22.444444",
        b"3333333.4444444",
        b"3333333.4444444",
        b"333333.44444444",
        b"333333.44444444",
        b".33333.4444444.",
        b"..3333.444444..",
        b"....33.4444....",
    ],
    [
        b"...............",
        b"..3....2....4..",
        b"..33..222..44..",
        b"..333.222.444..",
        b"..3333.2.4444..",
        b"..33333.44444..",
        b"..33333.44444..",
        b"..3333.444444..",
        b"..3333.444444..",
        b"...333.44444...",
        b"....33.4444....",
        b".....3.444.....",
    ],
    [
        b"...............",
        b".......2.......",
        b"......3.4......",
        b".....33.44.....",
        b"....333.444....",
        b"....333.444....",
        b"....33.4444....",
        b"....33.4444....",
        b"....33.4444....",
        b".....3.444.....",
        b".....3.444.....",
        b"......444......",
    ],
];
/// How bright each of those is, and the stem.
const PETALS: [f32; 3] = [0.55, 0.8, 1.];
const STEM: f32 = 0.8;

/// How many dots across the flower is.
pub const DOTS_WIDE: usize = 15;

/// How bright the dot `x` across and `y` down is, with the flower `open`.
pub fn dotted(x: usize, y: usize, open: f32) -> f32 {
    let Some(row) = y.checked_sub(FLOWER[0].len()) else {
        let shut = (1. - open).clamp(0., 1.) * 2.;
        let from = (shut as usize).min(1);
        let t = shut - from as f32;
        let at = |n: usize| match FLOWER[n][y][x] {
            petal @ b'2'..=b'4' => PETALS[usize::from(petal - b'2')],
            _ => 0.,
        };
        return at(from) + (at(from + 1) - at(from)) * t * t * (3. - 2. * t);
    };
    if x == 7 && row < 5 { STEM } else { 0. }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_it_is_the_logo_and_shut_its_petals_come_together() {
        for index in 0..3 {
            let (x, y) = turned(index, 1.)((700., 300.));
            assert!((x - 700.).abs() < 0.001 && (y - 300.).abs() < 0.001);
        }
        let (left, right) = (turned(1, 0.)((247., 283.)), turned(2, 0.)((777., 283.)));
        assert!(right.0 - left.0 < 250., "{left:?} {right:?}");
        assert!(turned(0, 0.)((512., 190.)).1 > 220.);
    }

    #[test]
    fn dot_by_dot_the_flower_shuts_over_the_same_stem() {
        let lit =
            |open: f32| (0..12).flat_map(|y| (0..15).map(move |x| dotted(x, y, open))).filter(|bright| *bright > 0.).count();
        assert!(lit(1.) > lit(0.5) && lit(0.5) > lit(0.));
        for open in [0., 0.5, 1., 1.2] {
            assert_eq!((dotted(7, 12, open), dotted(7, 16, open), dotted(6, 14, open)), (STEM, STEM, 0.));
        }
    }
}

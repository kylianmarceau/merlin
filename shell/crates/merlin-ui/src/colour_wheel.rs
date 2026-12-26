//! What a Space's colours are mixed on: a wheel that is a sunflower of
//! dots, each in the colour it stands for, a feather for how strong they
//! are, sand for their texture and a dial for which way they run.

use std::sync::OnceLock;

use gpui::{Bounds, IntoElement, PathBuilder, Pixels, Point, Styled, Window, canvas, fill, point, size};
use merlin_theme::blend::{Hue, along};
use merlin_theme::tokens::colour_panel as token;
use merlin_theme::tokens::colour_panel::wheel;
use merlin_theme::{Mode, Rgba};

use crate::controls::slider_place;
use crate::style::{color, pt};
use crate::surface::shadow_of;

/// The angle between one dot of a sunflower and the next, in radians.
const GOLDEN: f32 = 2.399_963;

struct Seed {
    place: Hue,
    rich: f32,
    /// On a light panel, and a dark one.
    inks: [Rgba; 2],
}

fn seeds() -> &'static [Seed] {
    static SEEDS: OnceLock<Vec<Seed>> = OnceLock::new();
    SEEDS.get_or_init(|| {
        (0..wheel::SEEDS)
            .map(|i| {
                let rich = ((i as f32 + 0.5) / wheel::SEEDS as f32).sqrt();
                let (sin, cos) = (i as f32 * GOLDEN).sin_cos();
                let place = Hue { x: rich * cos, y: rich * sin };
                Seed { place, rich, inks: [Mode::Light, Mode::Dark].map(|mode| token::seed(mode, place)) }
            })
            .collect()
    })
}

/// Something that draws the dots round it nearer and larger.
#[derive(Clone, Copy, Debug)]
pub struct Pull {
    pub at: Hue,
    pub force: f32,
    /// How far it reaches.
    pub wide: f32,
}

/// A change spreading over the wheel.
#[derive(Clone, Copy, Debug)]
pub struct Ripple {
    pub from: Hue,
    /// 0 as it sets out, 1 when it has gone.
    pub way: f32,
    pub force: f32,
}

/// The wheel this frame.
#[derive(Clone, Debug, Default)]
pub struct WheelFace {
    /// How far the dots have come out of the middle, 0 to 1.
    pub bloom: f32,
    pub pulls: Vec<Pull>,
    pub ripples: Vec<Ripple>,
    /// Each colour, and how far it has come: a thread runs from the first.
    pub colours: [(Hue, f32); 3],
}

/// Where a dot is, how large, and how strong.
fn dot(seed: &Seed, face: &WheelFace) -> Option<(f32, f32, f32, f32)> {
    let born = (face.bloom * 1.7 - seed.rich * 0.7).clamp(0.0, 1.0);
    if born <= 0.0 {
        return None;
    }
    let (mut x, mut y, mut swell) = (seed.place.x, seed.place.y, 0.0);
    for pull in &face.pulls {
        let (dx, dy) = (seed.place.x - pull.at.x, seed.place.y - pull.at.y);
        let far = dx * dx + dy * dy;
        let near = (-far / pull.wide).exp() * pull.force;
        let away = far.sqrt() + 0.02;
        swell += near;
        x += dx / away * near * 0.045;
        y += dy / away * near * 0.045;
    }
    for ripple in &face.ripples {
        let (dx, dy) = (seed.place.x - ripple.from.x, seed.place.y - ripple.from.y);
        let away = dx.hypot(dy) + 0.001;
        let near = (-((away - ripple.way * 1.7) / 0.13).powi(2)).exp() * (1.0 - ripple.way) * ripple.force;
        swell += near * 0.7;
        x += dx / away * near * 0.05;
        y += dy / away * near * 0.05;
    }
    let round = (1.25 + 0.55 * seed.rich + swell.min(1.4) * 1.75) * born;
    Some((x, y, round, born * (0.56 + 0.16 * seed.rich + swell * 0.5).clamp(0.0, 1.0)))
}

/// Where a colour is on a wheel whose middle is `middle`.
pub fn on_wheel(middle: Point<Pixels>, place: Hue) -> Point<Pixels> {
    middle + point(pt(place.x * wheel::RADIUS), pt(place.y * wheel::RADIUS))
}

/// The colour at `position` on it.
pub fn off_wheel(middle: Point<Pixels>, position: Point<Pixels>) -> Hue {
    let away = position - middle;
    Hue { x: f32::from(away.x) / wheel::RADIUS, y: f32::from(away.y) / wheel::RADIUS }
}

fn round_dot(at: Point<Pixels>, round: f32, ink: Rgba, window: &mut Window) {
    let half = pt(round);
    let bounds = Bounds::new(at - point(half, half), size(half * 2.0, half * 2.0));
    window.paint_quad(fill(bounds, color(ink)).corner_radii(half));
}

/// The wheel, in the middle of its parent.
pub fn wheel_face(face: WheelFace, mode: Mode) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let middle = bounds.center();
            for seed in seeds() {
                let Some((x, y, round, strong)) = dot(seed, &face) else { continue };
                let ink = seed.inks[usize::from(mode.is_dark())];
                round_dot(on_wheel(middle, Hue { x, y }), round, ink.with_alpha(strong), window);
            }
            let first = face.colours[0].0;
            for (other, shown) in &face.colours[1..] {
                if *shown <= 0.02 {
                    continue;
                }
                // It bows a little towards the middle.
                let bow = Hue { x: (first.x + other.x) * 0.46, y: (first.y + other.y) * 0.46 };
                let mut thread = PathBuilder::stroke(pt(wheel::THREAD));
                thread.move_to(on_wheel(middle, first));
                thread.curve_to(on_wheel(middle, *other), on_wheel(middle, bow));
                if let Ok(thread) = thread.build() {
                    let ink = token::thread(mode);
                    window.paint_path(thread, color(ink.with_alpha(ink.a * shown.min(1.0))));
                }
            }
        },
    )
    .absolute()
    .size_full()
}

/// A slider drawn as what it changes.
#[derive(Clone, Copy, Debug)]
pub struct SliderLook {
    pub value: f32,
    /// How fast it is moving, a second.
    pub speed: f32,
    pub ramp: [Hue; 3],
    pub mode: Mode,
}

fn eased(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn thumb(x: Pixels, middle: Pixels, window: &mut Window) {
    let (width, height) = token::THUMB;
    let bounds = Bounds::new(point(x - pt(width / 2.0), middle - pt(height / 2.0)), size(pt(width), pt(height)));
    let corners = pt(width / 2.0);
    window.paint_drop_shadows(bounds, gpui::Corners::all(corners), &shadow_of(token::THUMB_SHADOW, Rgba::BLACK, false));
    window.paint_quad(fill(bounds, color(Rgba::WHITE)).corner_radii(corners));
}

/// How strong the colours are: a feather, its barbs coloured up to the
/// thumb and leaning out of its way as it passes.
pub fn paint_feather(look: SliderLook, bounds: Bounds<Pixels>, window: &mut Window) {
    let width = f32::from(bounds.size.width);
    let (left, middle) = (bounds.left(), bounds.center().y);
    let at = slider_place(look.value, width);
    let gust = (look.speed * 0.5).clamp(-1.0, 1.0);
    let ink = |t: f32| token::filled(look.mode, along(&look.ramp, t), 1.2);
    let plain = token::unfilled(look.mode);
    let round = |mut path: PathBuilder| {
        if let gpui::PathStyle::Stroke(style) = &mut path.style {
            style.line_cap = gpui::LineCap::Round;
        }
        path
    };
    let mut bare = round(PathBuilder::stroke(pt(token::BARB)));
    for i in 0..token::BARBS {
        let t = i as f32 / (token::BARBS - 1) as f32;
        let x = 3.0 + t * (width - 22.0);
        let long = (0.1 + 0.9 * eased(t / 0.78)) * (1.0 - 0.62 * eased((t - 0.8) / 0.2));
        let blown = (-((x - at) / 28.0).powi(2)).exp() * gust;
        let mut own = round(PathBuilder::stroke(pt(token::BARB)));
        let lit = x <= at;
        let path = if lit { &mut own } else { &mut bare };
        for side in [-1.0, 1.0] {
            let p = |x: f32, y: f32| point(left + pt(x), middle + pt(y));
            path.move_to(p(x, 0.0));
            path.curve_to(
                p(x + long * (17.0 - blown * 22.0), side * long * (14.0 - blown.abs() * 3.0)),
                p(x + long * 9.0, side * long * 3.0),
            );
        }
        if lit && let Ok(barb) = own.build() {
            window.paint_path(barb, color(ink(t).with_alpha(0.55 + 0.45 * t)));
        }
    }
    if let Ok(bare) = bare.build() {
        window.paint_path(bare, color(plain));
    }
    for (from, to, ink) in [(3.0, at, ink(0.0)), (at, width - 6.0, plain)] {
        let line =
            Bounds::new(point(left + pt(from), middle - pt(token::BARB / 2.0)), size(pt((to - from).max(0.0)), pt(token::BARB)));
        window.paint_quad(fill(line, color(ink)));
    }
    thumb(left + pt(at), middle, window);
}

/// How much texture there is: sand, more of it the further along.
pub fn paint_sand(look: SliderLook, bounds: Bounds<Pixels>, window: &mut Window) {
    let width = f32::from(bounds.size.width);
    let (left, middle) = (bounds.left(), bounds.center().y);
    let at = slider_place(look.value, width);
    let plain = token::unfilled(look.mode);
    for i in 0..token::GRAINS {
        let i = i as f32;
        let t = (i * 0.618_03).fract().powf(0.8);
        // Numbers with no pattern in them, the same each time.
        let (over, own) = ((i * 91.7).sin(), (i * 37.3).sin());
        let x = 5.0 + t * (width - 10.0);
        let stirred = own * look.speed * 2.5 * (-((x - at) / 24.0).powi(2)).exp();
        let y = over * t.powf(1.3) * 13.0 + stirred.clamp(-6.0, 6.0);
        let lit = token::filled(look.mode, along(&look.ramp, t), 1.05).with_alpha(0.55 + 0.45 * own.abs());
        round_dot(point(left + pt(x), middle + pt(y)), 0.7 + 0.75 * own.abs(), if x <= at { lit } else { plain }, window);
    }
    thumb(left + pt(at), middle, window);
}

/// The dial's notch, on the side the first colour has: `angle` as a Space
/// keeps it, clockwise from up, is the way the colours run from there.
pub fn needle(angle: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let (sin, cos) = (angle + 90.0).to_radians().sin_cos();
            let out = f32::from(bounds.size.width) / 2.0 - token::NEEDLE / 2.0 + 1.0;
            let at = |far: f32| bounds.center() + point(pt(cos * far), pt(sin * far));
            for (thick, ink) in [(token::NEEDLE + 1.5, Rgba::BLACK.with_alpha(0.3)), (token::NEEDLE, Rgba::WHITE)] {
                let mut notch = PathBuilder::stroke(pt(thick));
                if let gpui::PathStyle::Stroke(style) = &mut notch.style {
                    style.line_cap = gpui::LineCap::Round;
                }
                notch.move_to(at(out));
                notch.line_to(at(out - (token::NEEDLE_LENGTH - token::NEEDLE)));
                if let Ok(notch) = notch.build() {
                    window.paint_path(notch, color(ink));
                }
            }
        },
    )
    .absolute()
    .size_full()
}

/// Which way the colours run with the notch under `position`, 0 to 360.
pub fn dial_angle(middle: Point<Pixels>, position: Point<Pixels>) -> f64 {
    let away = position - middle;
    f64::from(f32::from(away.y).atan2(f32::from(away.x)).to_degrees() - 90.0).rem_euclid(360.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_on_the_wheel_is_read_back() {
        let middle = point(gpui::px(200.0), gpui::px(120.0));
        let place = Hue::at(130.0, 0.6);
        let back = off_wheel(middle, on_wheel(middle, place));
        assert!((back.x - place.x).abs() < 1e-4 && (back.y - place.y).abs() < 1e-4);
    }

    #[test]
    fn the_dial_points_at_the_first_colours_side() {
        let middle = point(gpui::px(100.0), gpui::px(100.0));
        let at = |x: f32, y: f32| dial_angle(middle, point(gpui::px(x), gpui::px(y)));
        // From the left, colours run to the right: 90 clockwise from up.
        assert_eq!(at(0.0, 100.0), 90.0);
        assert_eq!(at(100.0, 0.0), 180.0);
        assert_eq!(at(200.0, 100.0), 270.0);
    }

    #[test]
    fn dots_come_from_the_middle_and_swell_under_a_colour() {
        let plain = WheelFace { bloom: 1.0, ..Default::default() };
        let seeds = seeds();
        assert!(seeds.iter().all(|seed| dot(seed, &plain).is_some()));
        assert!(dot(&seeds[600], &WheelFace { bloom: 0.2, ..Default::default() }).is_none());
        let pull = Pull { at: seeds[300].place, force: 1.0, wide: 0.04 };
        let pulled = WheelFace { pulls: vec![pull], ..plain.clone() };
        assert!(dot(&seeds[300], &pulled).unwrap().2 > dot(&seeds[300], &plain).unwrap().2);
    }
}

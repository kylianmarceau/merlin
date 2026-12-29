//! A Space's colours together: one to three of them, each with its own side
//! of the window, melting into one another across it. A colour here is a
//! hue and how rich it is. How light it shows is worked out for where it
//! goes, so the tabs' names read on every one and none has to fade.

use crate::space_tint::{encoded, from_oklab, linear, oklab};
use crate::{Mode, Rgba};

/// The chroma at the wheel's rim, in OKLab.
pub(crate) const RIM: f32 = 0.2;

/// A place on the colour wheel: the hue is its angle, and how rich it is
/// its distance from the middle, 1 at the rim.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hue {
    pub x: f32,
    pub y: f32,
}

impl Hue {
    pub const GREY: Self = Self { x: 0.0, y: 0.0 };

    pub fn of(color: Rgba) -> Self {
        let [_, a, b] = oklab(linear(color));
        Self { x: a / RIM, y: b / RIM }
    }

    /// `degrees` round the wheel, `rich` of the way out.
    pub fn at(degrees: f32, rich: f32) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Self { x: rich * cos, y: rich * sin }
    }

    pub fn rich(self) -> f32 {
        self.x.hypot(self.y)
    }

    pub fn degrees(self) -> f32 {
        self.y.atan2(self.x).to_degrees().rem_euclid(360.0)
    }

    pub fn towards(self, other: Self, t: f32) -> Self {
        Self { x: self.x + (other.x - self.x) * t, y: self.y + (other.y - self.y) * t }
    }

    pub fn turned(self, degrees: f32) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Self { x: self.x * cos - self.y * sin, y: self.x * sin + self.y * cos }
    }

    /// The nearest place on the wheel.
    pub fn held(self) -> Self {
        let rich = self.rich();
        if rich > 1.0 { Self { x: self.x / rich, y: self.y / rich } } else { self }
    }

    /// This colour as light as `light`, 0 to 1, and `share` as rich as it
    /// is here. What the screen can't show is made less rich, never another
    /// hue or lightness.
    pub fn ink(self, light: f32, share: f32) -> Rgba {
        shown([light, self.x * RIM * share, self.y * RIM * share]).0
    }

    /// The colour on its own, as a Space keeps it: at the lightness nearest
    /// the middle that shows it whole.
    pub fn solid(self) -> Rgba {
        let at = |light: f32| shown([light, self.x * RIM, self.y * RIM]);
        let mut best = at(LIGHTS[0]);
        for light in &LIGHTS[1..] {
            if best.1 >= 1.0 {
                break;
            }
            let next = at(*light);
            if next.1 > best.1 {
                best = next;
            }
        }
        best.0
    }
}

/// Where `Hue::solid` looks, from the middle out.
const LIGHTS: [f32; 11] = [0.66, 0.62, 0.7, 0.58, 0.74, 0.54, 0.78, 0.5, 0.83, 0.88, 0.93];

/// A colour in OKLab as the screen shows it, and how much of its richness
/// that is.
fn shown(lab: [f32; 3]) -> (Rgba, f32) {
    let (fine, share) = finely(lab);
    let [r, g, b] = fine.map(|part| part.round() as u8);
    (Rgba::new(r, g, b, 1.0), share)
}

/// The same before it is rounded, each part 0 to 255.
fn finely(lab: [f32; 3]) -> ([f32; 3], f32) {
    let (lab, share) = held_in(lab);
    (from_oklab(lab).map(encoded), share)
}

/// A colour in OKLab made only as rich as the screen can show.
pub(crate) fn eased_in(lab: [f32; 3]) -> [f32; 3] {
    held_in(lab).0
}

/// The same, and how much of its richness is left.
fn held_in([l, a, b]: [f32; 3]) -> ([f32; 3], f32) {
    const SLACK: f32 = 0.0005;
    let inside = |c: [f32; 3]| c.iter().all(|v| (-SLACK..1.0 + SLACK).contains(v));
    let at = |share: f32| from_oklab([l, a * share, b * share]);
    let mut share = 1.0;
    if !inside(at(1.0)) {
        let (mut low, mut high) = (0.0f32, 1.0f32);
        for _ in 0..8 {
            let middle = (low + high) / 2.0;
            if inside(at(middle)) { low = middle } else { high = middle }
        }
        share = low;
    }
    ([l, a * share, b * share], share)
}

/// The colours in order, as three: one is all three, and two have their
/// own middle.
pub fn ramp(stops: &[Hue]) -> [Hue; 3] {
    match *stops {
        [] => [Hue::GREY; 3],
        [one] => [one; 3],
        [a, b] => [a, a.towards(b, 0.5), b],
        [a, b, c, ..] => [a, b, c],
    }
}

/// `t` of the way along a ramp, 0 to 1.
pub fn along(ramp: &[Hue; 3], t: f32) -> Hue {
    let t = t.clamp(0.0, 1.0) * 2.0;
    if t < 1.0 { ramp[0].towards(ramp[1], t) } else { ramp[1].towards(ramp[2], t - 1.0) }
}

/// How light the window is in one colour at `strength`, and how much of the
/// colour's richness it takes: darker, or on a light window lighter, than
/// anything the tabs' names wouldn't read on. A yellow has to be a little
/// lighter to be yellow at all.
fn shell(hue: Hue, strength: f32, mode: Mode) -> (f32, f32) {
    const YELLOW: f32 = 100.0;
    let rich = hue.rich();
    let lean = (hue.degrees() - YELLOW).to_radians().cos().max(0.0).powi(3) * (rich * 1.6).min(1.0);
    if mode.is_dark() {
        (0.2 + 0.215 * strength + 0.012 * strength * lean, 0.1 + 0.8 * strength)
    } else {
        (0.965 - 0.15 * strength + 0.05 * strength * lean, 0.1 + 0.62 * strength)
    }
}

/// How a window without a Space's colours runs on under its new tab page:
/// the way a new Space's do, and faint.
pub const PLAIN: (f64, f64) = (135.0, 0.25);

/// A Space's colours spread over its window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blend {
    /// Where the first colour is, in degrees clockwise from the right.
    angle: f32,
    /// How far round from there each colour is.
    spread: [f32; 3],
    /// Each colour in OKLab.
    colours: [[f32; 3]; 3],
    /// How much lighter the first colour's side is.
    lean: f32,
}

impl Blend {
    /// `stops`, one to three. `angle` is the way they run, as a Space keeps
    /// it: clockwise from up.
    pub fn new(stops: &[Hue], angle: f64, strength: f64, mode: Mode) -> Self {
        // The second of two is opposite the first, with their middle
        // between them; three share the way round.
        let (hues, spread) = match *stops {
            [a, b] => ([a, b, a.towards(b, 0.5)], [0.0, 180.0, 90.0]),
            _ => (ramp(stops), [0.0, 118.0, 242.0]),
        };
        let colours = hues.map(|hue| {
            let (light, share) = shell(hue, strength as f32, mode);
            [light, hue.x * RIM * share, hue.y * RIM * share]
        });
        Self { angle: angle as f32 + 90.0, spread, colours, lean: if mode.is_dark() { 0.022 } else { 0.016 } }
    }

    /// The colours as the dial that turns them shows them: all as light, and
    /// as rich as they are.
    pub fn face(stops: &[Hue], angle: f64, mode: Mode) -> Self {
        let light = if mode.is_dark() { 0.62 } else { 0.76 };
        let colours = Self::new(stops, angle, 0.0, mode);
        let of = |i: usize| match *stops {
            [a, b] => [a, b, a.towards(b, 0.5)][i],
            _ => ramp(stops)[i],
        };
        Self { colours: std::array::from_fn(|i| [light, of(i).x * RIM, of(i).y * RIM]), lean: 0.05, ..colours }
    }

    /// `self` on its way to `other`, 0 to 1, turning the short way round.
    pub fn towards(&self, other: &Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let turn = (other.angle - self.angle + 540.0).rem_euclid(360.0) - 180.0;
        Self {
            angle: self.angle + turn * t,
            spread: std::array::from_fn(|i| mix(self.spread[i], other.spread[i])),
            colours: std::array::from_fn(|i| std::array::from_fn(|c| mix(self.colours[i][c], other.colours[i][c]))),
            lean: mix(self.lean, other.lean),
        }
    }

    /// Where each colour is, on a square from -1 to 1.
    fn spots(&self) -> [(f32, f32); 3] {
        self.spread.map(|by| {
            let (sin, cos) = (self.angle + by).to_radians().sin_cos();
            (cos, sin)
        })
    }

    fn mixed(&self, spots: &[(f32, f32); 3], x: f32, y: f32) -> [f32; 3] {
        let (u, v) = (x * 2.0 - 1.0, y * 2.0 - 1.0);
        let (mut all, mut lab) = (0.0, [0.0f32; 3]);
        for (spot, colour) in spots.iter().zip(&self.colours) {
            let near = ((u - spot.0).powi(2) + (v - spot.1).powi(2) + 0.22).powf(-1.7);
            all += near;
            for (sum, part) in lab.iter_mut().zip(colour) {
                *sum += part * near;
            }
        }
        let [l, a, b] = lab.map(|sum| sum / all);
        [l + self.lean * (u * spots[0].0 + v * spots[0].1), a, b]
    }

    /// The colour at a place in the window, from its top left, 0 to 1.
    pub fn at(&self, x: f32, y: f32) -> Rgba {
        shown(self.mixed(&self.spots(), x, y)).0
    }

    /// The whole of it as a small picture to stretch over the window, row by
    /// row from the top. The outer pixels are the window's very edges.
    pub fn picture(&self, width: usize, height: usize) -> impl Iterator<Item = Rgba> + '_ {
        self.places(width, height).map(|lab| shown(lab).0)
    }

    /// The same with each part, 0 to 255, not yet rounded: for one that is
    /// made larger before it is.
    pub fn fine_picture(&self, width: usize, height: usize) -> impl Iterator<Item = [f32; 3]> + '_ {
        self.places(width, height).map(|lab| finely(lab).0)
    }

    fn places(&self, width: usize, height: usize) -> impl Iterator<Item = [f32; 3]> + '_ {
        let spots = self.spots();
        let part = |at: usize, of: usize| at as f32 / (of.max(2) - 1) as f32;
        (0..height).flat_map(move |y| (0..width).map(move |x| self.mixed(&spots, part(x, width), part(y, height))))
    }

    /// The same for the part of the window from `from` to `to`, each across
    /// and down it from 0 to 1.
    pub fn fine_part(
        &self,
        (from, to): ((f32, f32), (f32, f32)),
        width: usize,
        height: usize,
    ) -> impl Iterator<Item = [f32; 3]> + '_ {
        let spots = self.spots();
        let place = move |at: usize, of: usize, from: f32, to: f32| from + (to - from) * at as f32 / (of.max(2) - 1) as f32;
        (0..height).flat_map(move |y| {
            let down = place(y, height, from.1, to.1);
            (0..width).map(move |x| finely(self.mixed(&spots, place(x, width, from.0, to.0), down)).0)
        })
    }

    /// `self` as a key.
    pub fn key(&self) -> [u32; 14] {
        let colours = self.colours.as_flattened();
        std::array::from_fn(|i| match i {
            0..9 => colours[i],
            9..12 => self.spread[i - 9],
            12 => self.angle,
            _ => self.lean,
        })
        .map(f32::to_bits)
    }
}

/// Colours to put on together, named for the bird that wears them: where
/// they run, then each one's hue and richness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plumage {
    pub name: &'static str,
    pub angle: f64,
    colours: &'static [(f32, f32)],
}

impl Plumage {
    pub fn hues(&self) -> impl ExactSizeIterator<Item = Hue> + '_ {
        self.colours.iter().map(|&(degrees, rich)| Hue::at(degrees, rich))
    }
}

const fn bird(name: &'static str, angle: f64, colours: &'static [(f32, f32)]) -> Plumage {
    Plumage { name, angle, colours }
}

pub const PLUMAGES: [Plumage; 12] = [
    bird("Kingfisher", 125.0, &[(240.0, 0.85), (200.0, 0.7), (52.0, 0.9)]),
    bird("Peacock", 110.0, &[(188.0, 0.8), (258.0, 0.85), (302.0, 0.75)]),
    bird("Starling", 125.0, &[(302.0, 0.8), (255.0, 0.62), (165.0, 0.7)]),
    bird("Flamingo", 135.0, &[(2.0, 0.8), (38.0, 0.8)]),
    bird("Robin", 125.0, &[(42.0, 0.85), (72.0, 0.5), (232.0, 0.3)]),
    bird("Goldfinch", 135.0, &[(96.0, 0.85), (62.0, 0.75), (20.0, 0.85)]),
    bird("Bee-eater", 120.0, &[(150.0, 0.75), (92.0, 0.85), (38.0, 0.9)]),
    bird("Lorikeet", 140.0, &[(262.0, 0.85), (18.0, 0.9), (142.0, 0.8)]),
    bird("Oriole", 130.0, &[(76.0, 0.9), (42.0, 0.9)]),
    bird("Mallard", 125.0, &[(160.0, 0.7), (246.0, 0.7)]),
    bird("Jay", 130.0, &[(252.0, 0.8), (350.0, 0.5)]),
    bird("Dove", 125.0, &[(350.0, 0.22), (262.0, 0.24)]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chrome::classic_look;
    use crate::{Theme, contrast_ratio};
    use merlin_protocol::Appearance;
    use merlin_protocol::vocabulary::{AppearanceAccent, AppearanceMode};

    fn theme(dark: bool) -> Theme {
        let appearance = Appearance { mode: AppearanceMode::System, accent: AppearanceAccent::Ocean, reduce_motion: false };
        Theme::resolve(&appearance, dark, false, classic_look())
    }

    /// The least contrast the tabs' names have anywhere on `blend`.
    fn least(blend: &Blend, theme: &Theme) -> f64 {
        blend.picture(12, 8).map(|c| contrast_ratio(theme.colors.tab_text, c)).fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn a_colour_keeps_its_place_on_the_wheel() {
        for degrees in (0..360).step_by(15) {
            let hue = Hue::at(degrees as f32, 0.6);
            let back = Hue::of(hue.solid());
            assert!((back.x - hue.x).hypot(back.y - hue.y) < 0.03, "{degrees}: {hue:?} {back:?}");
        }
        assert_eq!(Hue::of(Rgba::hex(0x8e8e8e)).rich().round(), 0.0);
        assert!((Hue::at(300.0, 1.4).held().rich() - 1.0).abs() < 1e-4);
        assert!((Hue::at(20.0, 0.5).turned(50.0).degrees() - 70.0).abs() < 1e-3);
    }

    #[test]
    fn tabs_read_on_every_colour_at_every_strength() {
        for dark in [false, true] {
            let theme = theme(dark);
            for strength in [0.0, 0.25, 0.55, 0.8, 1.0] {
                for bird in &PLUMAGES {
                    let hues: Vec<Hue> = bird.hues().collect();
                    let contrast = least(&Blend::new(&hues, bird.angle, strength, theme.mode), &theme);
                    assert!(contrast >= 4.5, "{} at {strength}, dark {dark}: {contrast}", bird.name);
                }
                for degrees in (0..360).step_by(10) {
                    let one = [Hue::at(degrees as f32, 1.0)];
                    let contrast = least(&Blend::new(&one, 135.0, strength, theme.mode), &theme);
                    assert!(contrast >= 4.5, "{degrees}° at {strength}, dark {dark}: {contrast}");
                }
            }
        }
    }

    #[test]
    fn each_colour_has_its_own_side() {
        let (red, blue) = (Hue::at(20.0, 0.9), Hue::at(250.0, 0.9));
        // They run from the left to the right.
        let blend = Blend::new(&[red, blue], 90.0, 0.8, Mode::Dark);
        let nearer = |color: Rgba, to: Hue, than: Hue| {
            let away = |hue: Hue| (Hue::of(color).degrees() - hue.degrees() + 540.0).rem_euclid(360.0) - 180.0;
            away(to).abs() < away(than).abs()
        };
        assert!(nearer(blend.at(0.0, 0.5), red, blue));
        assert!(nearer(blend.at(1.0, 0.5), blue, red));
        let turned = Blend::new(&[red, blue], 270.0, 0.8, Mode::Dark);
        assert!(nearer(turned.at(1.0, 0.5), red, blue));
    }

    #[test]
    fn a_picture_has_the_windows_corners_in_its_own() {
        let hues: Vec<Hue> = PLUMAGES[0].hues().collect();
        let blend = Blend::new(&hues, PLUMAGES[0].angle, 0.7, Mode::Light);
        let picture: Vec<Rgba> = blend.picture(24, 15).collect();
        assert_eq!(picture.len(), 24 * 15);
        assert_eq!(picture[0], blend.at(0.0, 0.0));
        assert_eq!(picture[23], blend.at(1.0, 0.0));
        assert_eq!(picture[24 * 14], blend.at(0.0, 1.0));
    }

    #[test]
    fn a_part_of_it_is_what_the_whole_has_there() {
        let hues: Vec<Hue> = PLUMAGES[0].hues().collect();
        let blend = Blend::new(&hues, PLUMAGES[0].angle, 0.7, Mode::Dark);
        let whole: Vec<[f32; 3]> = blend.fine_picture(5, 5).collect();
        assert_eq!(blend.fine_part(((0.0, 0.0), (1.0, 1.0)), 5, 5).collect::<Vec<_>>(), whole);
        let part: Vec<[f32; 3]> = blend.fine_part(((0.25, 0.5), (0.75, 1.0)), 3, 3).collect();
        assert_eq!((part[0], part[2], part[6], part[8]), (whole[11], whole[13], whole[21], whole[23]));
    }

    #[test]
    fn one_blend_turns_into_another_the_short_way() {
        let one = Blend::new(&[Hue::at(20.0, 0.8)], 350.0, 0.6, Mode::Dark);
        let other = Blend::new(&[Hue::at(200.0, 0.8)], 10.0, 0.6, Mode::Dark);
        assert_eq!(one.towards(&other, 0.0), one);
        assert!((one.towards(&other, 0.5).angle - 450.0).abs() < 1e-3);
        assert_ne!(one.key(), other.key());
    }

    #[test]
    fn two_colours_have_a_middle_and_one_is_the_same_throughout() {
        let (a, b) = (Hue::at(0.0, 0.8), Hue::at(90.0, 0.8));
        let same = |one: Hue, other: Hue| (one.x - other.x).abs() < 1e-6 && (one.y - other.y).abs() < 1e-6;
        assert!(same(along(&ramp(&[a, b]), 0.0), a));
        assert!(same(along(&ramp(&[a, b]), 1.0), b));
        assert!(same(along(&ramp(&[a]), 0.7), a));
        assert_eq!(ramp(&[]), [Hue::GREY; 3]);
    }
}

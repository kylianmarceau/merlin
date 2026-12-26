//! A Space's colour worn by colours drawn for another. Each keeps its own
//! brightness, so what reads in one Space reads in all of them, and takes
//! the Space's hue, as strongly as the Space's colour is strong: Neutral
//! leaves greys.

use crate::Rgba;

/// How strong the nine Space colours are, about: the strongest of them wears
/// a colour at full strength, and a mix stronger still goes little further.
const FULL: f32 = 0.14;
const MOST: f32 = 1.15;
/// The nine beside each other: what a page's own backdrop goes by.
const USUAL: f32 = 0.11;

/// The Space's colour without its brightness: where it lies between green and
/// red, and between blue and yellow, in OKLab.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpaceTint {
    a: f32,
    b: f32,
}

impl SpaceTint {
    /// No colour at all: a private window's.
    pub const GREY: Self = Self { a: 0.0, b: 0.0 };

    pub fn of(space: Rgba) -> Self {
        let [_, a, b] = oklab(linear(space));
        Self { a, b }
    }

    /// `self` on its way to `other`, 0 to 1.
    pub fn towards(self, other: Self, t: f32) -> Self {
        Self { a: self.a + (other.a - self.a) * t, b: self.b + (other.b - self.b) * t }
    }

    /// Rounded to steps no one can tell apart in a picture, so a colour being
    /// dragged doesn't paint it afresh for every pixel moved.
    pub fn stepped(self) -> Self {
        let step = |v: f32| (v / PICTURE_STEP).round() * PICTURE_STEP;
        Self { a: step(self.a), b: step(self.b) }
    }

    /// `self` as a key: only `stepped` tints are told apart.
    pub fn key(self) -> [i16; 2] {
        [self.a, self.b].map(|v| (v / PICTURE_STEP).round() as i16)
    }

    fn strength(self) -> f32 {
        self.a.hypot(self.b)
    }

    /// `color` in the Space's hue: as bright as it was, and as colourful as
    /// it was beside the Space's own strength.
    pub fn wear(self, color: Rgba) -> Rgba {
        self.with_strength(color, |own| own * (self.strength() / FULL).min(MOST))
    }

    /// A picture's pixel, red, green and blue, in the Space's hue.
    pub fn wear_pixel(self, [r, g, b]: [u8; 3]) -> [u8; 3] {
        let ink = self.wear(Rgba::new(r, g, b, 1.0));
        [ink.r, ink.g, ink.b]
    }

    /// `color`, a light on a dark page, in the Space's hue. Few hues can be
    /// as bright as lime and still be seen: this one dims until it holds its
    /// colour, never past what reads.
    pub fn shine(self, color: Rgba) -> Rgba {
        let from = linear(color);
        let full = luminance(from);
        let steps = SHINE_STEPS as f32;
        (0..=SHINE_STEPS)
            .map(|step| full + (LEAST_SHINE - full).min(0.0) * step as f32 / steps)
            .map(|light| self.paint(from, light, |own| own * (self.strength() / FULL).min(MOST)))
            .find(|(_, held)| *held >= SHINE_HOLDS)
            .map_or_else(|| self.wear(color), |(ink, _)| ink.with_alpha(color.a))
    }

    /// `color`, a backdrop near white or black, with at least `most` of the
    /// Space's colour in it.
    pub fn wash(self, color: Rgba, most: f32) -> Rgba {
        self.with_strength(color, |own| own.max(most) * (self.strength() / USUAL).min(MOST))
    }

    fn with_strength(self, color: Rgba, strength: impl Fn(f32) -> f32) -> Rgba {
        let from = linear(color);
        self.paint(from, luminance(from), strength).0.with_alpha(color.a)
    }

    /// `from` in this hue at the brightness `light`, and how much of the
    /// colour asked for the screen can show there, 0 to 1.
    fn paint(self, from: [f32; 3], light: f32, strength: impl Fn(f32) -> f32) -> (Rgba, f32) {
        let [l, a, b] = oklab(from);
        let own = self.strength();
        let share = if own > 0.0 { strength(a.hypot(b)) / own } else { 0.0 };
        let worn = from_oklab([l, self.a * share, self.b * share]);
        // Hues at one lightness aren't equally bright: level them, then ease
        // what the screen can't show towards the grey of the same brightness.
        let level = luminance(worn);
        let worn = worn.map(|v| if level > 0.0 { v * light / level } else { light });
        let fit = worn.iter().fold(1.0f32, |fit, &v| {
            let room = if v > 1.0 {
                (1.0 - light) / (v - light)
            } else if v < 0.0 {
                light / (light - v)
            } else {
                1.0
            };
            fit.min(room)
        });
        let [r, g, b] = worn.map(|v| encode(light + (v - light) * fit));
        (Rgba::new(r, g, b, 1.0), fit)
    }
}

/// How far a light dims at most, in how many steps, and how much of its
/// colour is enough.
const LEAST_SHINE: f32 = 0.3;
const SHINE_STEPS: u8 = 16;
const SHINE_HOLDS: f32 = 0.92;

/// A picture is painted afresh for tints this far apart.
const PICTURE_STEP: f32 = 0.01;

pub(crate) fn linear(color: Rgba) -> [f32; 3] {
    [color.r, color.g, color.b].map(|v| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    })
}

pub(crate) fn encode(v: f32) -> u8 {
    encoded(v).round() as u8
}

/// The same before it is rounded to what a screen can show, 0 to 255.
pub(crate) fn encoded(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    let v = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    v * 255.0
}

fn luminance([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub(crate) fn oklab([r, g, b]: [f32; 3]) -> [f32; 3] {
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

pub(crate) fn from_oklab([l, a, b]: [f32; 3]) -> [f32; 3] {
    let x = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let y = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let z = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z,
        -1.268_438 * x + 2.609_757_4 * y - 0.341_319_38 * z,
        -0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::contrast_ratio;

    const BLUE: Rgba = Rgba::hex(0x4691C3);
    const RED: Rgba = Rgba::hex(0xC1575C);
    const GREY: Rgba = Rgba::hex(0x8E8E93);

    fn spread(color: Rgba) -> u8 {
        color.r.max(color.g).max(color.b) - color.r.min(color.g).min(color.b)
    }

    #[test]
    fn a_colour_takes_the_hue_and_keeps_its_brightness() {
        for own in [0x3458E9, 0xADCFFF, 0x1E349C, 0x236B33, 0xC1FB88, 0x008080, 0x000080] {
            let own = Rgba::hex(own);
            for space in [BLUE, RED, GREY, Rgba::hex(0xE3AC38), Rgba::hex(0x00FF00), Rgba::hex(0x0000FF)] {
                let worn = SpaceTint::of(space).wear(own);
                assert!(contrast_ratio(own, worn) < 1.04, "{own} became {worn}");
            }
        }
        let red = SpaceTint::of(RED).wear(Rgba::hex(0x3458E9));
        assert!(red.r > red.g && red.r > red.b, "{red}");
        let blue = SpaceTint::of(BLUE).wear(Rgba::hex(0x236B33));
        assert!(blue.b > blue.r && blue.b > blue.g, "{blue}");
    }

    #[test]
    fn a_bright_light_dims_until_its_colour_shows() {
        let lime = Rgba::hex(0xC1FB88);
        let page = Rgba::hex(0x0C110F);
        for space in [BLUE, RED, Rgba::hex(0xD37B8B), Rgba::hex(0x7873AF)] {
            let tint = SpaceTint::of(space);
            let (worn, shone) = (tint.wear(lime), tint.shine(lime));
            assert!(spread(shone) > spread(worn) + 30, "{space}: {worn} and {shone}");
            assert!(contrast_ratio(shone, page) > 6.0, "{space}: {shone}");
        }
        assert_eq!(SpaceTint::GREY.shine(lime), SpaceTint::GREY.wear(lime), "white stays as bright");
    }

    #[test]
    fn neutral_leaves_greys_and_greys_and_alphas_stay() {
        assert!(spread(SpaceTint::of(GREY).wear(Rgba::hex(0x3458E9))) < 16);
        assert_eq!(spread(SpaceTint::GREY.wear(Rgba::hex(0x3458E9))), 0);
        for grey in [Rgba::WHITE, Rgba::BLACK, Rgba::hex(0xC0C0C0)] {
            assert!(spread(SpaceTint::of(RED).wear(grey)) < 2, "{grey}");
        }
        assert_eq!(SpaceTint::of(RED).wear(Rgba::hex(0x3458E9).with_alpha(0.25)).a, 0.25);
    }

    #[test]
    fn a_backdrop_is_washed_even_when_it_had_no_colour() {
        let light = SpaceTint::of(RED).wash(Rgba::hex(0xF4F4F4), 0.015);
        assert!(light.r > light.g && spread(light) > 6, "{light}");
        assert_eq!(spread(SpaceTint::GREY.wash(Rgba::hex(0xF4F6FB), 0.015)), 0);
    }

    #[test]
    fn one_tint_melts_into_another_and_near_ones_share_a_picture() {
        let (blue, red) = (SpaceTint::of(BLUE), SpaceTint::of(RED));
        assert_eq!(blue.towards(red, 0.0), blue);
        assert!((blue.towards(red, 1.0).a - red.a).abs() < 1e-6);
        assert_eq!(blue.key(), SpaceTint::of(Rgba::hex(0x4692C3)).key());
        assert_ne!(blue.key(), red.key());
        assert_eq!(blue.stepped().key(), blue.key());
    }
}

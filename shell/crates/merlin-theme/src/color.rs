//! Colours as the shell writes them: 8-bit channels and an alpha. The
//! arithmetic is the React shell's (`tokens.ts`), rounding included, so both
//! shells draw the same values.

use std::fmt;

/// An sRGB colour with straight alpha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

impl Rgba {
    pub const TRANSPARENT: Self = Self::new(0, 0, 0, 0.0);
    pub const WHITE: Self = Self::hex(0xFFFFFF);
    pub const BLACK: Self = Self::hex(0x000000);

    /// `0xRRGGBB`, opaque.
    pub const fn hex(rgb: u32) -> Self {
        Self { r: (rgb >> 16) as u8, g: (rgb >> 8) as u8, b: rgb as u8, a: 1.0 }
    }

    /// `#RRGGBBAA` as `0xRRGGBB` and `0xAA`.
    pub const fn hexa(rgb: u32, alpha: u8) -> Self {
        Self { a: alpha as f32 / 255.0, ..Self::hex(rgb) }
    }

    pub const fn new(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// `#RGB`, `#RRGGBB`, `#RRGGBBAA`, `rgb(…)`, `rgba(…)` or `transparent`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.eq_ignore_ascii_case("transparent") {
            return Some(Self::TRANSPARENT);
        }
        if let Some(hex) = text.strip_prefix('#') {
            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            let digits: String = match hex.len() {
                3 => hex.chars().flat_map(|c| [c, c]).collect(),
                6 | 8 => hex.to_owned(),
                _ => return None,
            };
            let rgb = u32::from_str_radix(&digits[..6], 16).ok()?;
            return Some(match digits.get(6..8) {
                Some(alpha) => Self::hexa(rgb, u8::from_str_radix(alpha, 16).ok()?),
                None => Self::hex(rgb),
            });
        }
        let inner = text.strip_prefix("rgba(").or_else(|| text.strip_prefix("rgb("))?.strip_suffix(')')?;
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        let channel = |i: usize| parts.get(i)?.parse::<f64>().ok().map(|v| v.round().clamp(0.0, 255.0) as u8);
        let a = match parts.len() {
            3 => 1.0,
            4 => parts[3].parse::<f32>().ok()?.clamp(0.0, 1.0),
            _ => return None,
        };
        Some(Self { r: channel(0)?, g: channel(1)?, b: channel(2)?, a })
    }

    /// `#RRGGBB` and nothing else: a site's colour as Chromium reports it.
    pub fn parse_opaque_hex(text: &str) -> Option<Self> {
        (text.len() == 7 && text.starts_with('#')).then(|| Self::parse(text)).flatten()
    }

    /// The same colour with `alpha`.
    pub const fn with_alpha(self, alpha: f32) -> Self {
        Self { a: alpha, ..self }
    }

    /// `self` moved towards `other` by `t` (0 to 1), opaque, as `mixColor`.
    pub fn mix(self, other: Self, t: f64) -> Self {
        let lerp = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * t).round().clamp(0.0, 255.0) as u8;
        Self::new(lerp(self.r, other.r), lerp(self.g, other.g), lerp(self.b, other.b), 1.0)
    }

    /// `self` on its way to `other`, 0 to 1, with its strength: one that is
    /// clear brings no colour of its own.
    pub fn towards(self, other: Self, t: f32) -> Self {
        if t <= 0.0 || self == other {
            return self;
        }
        if t >= 1.0 {
            return other;
        }
        let alpha = self.a + (other.a - self.a) * t;
        let share = if alpha > 0.0 { other.a * t / alpha } else { t };
        self.mix(other, f64::from(share)).with_alpha(alpha)
    }

    /// WCAG relative luminance, ignoring alpha.
    pub fn luminance(self) -> f64 {
        let linear = |v: u8| {
            let c = v as f64 / 255.0;
            if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }

    /// `#RRGGBB`.
    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Channels from 0 to 1, for drawing.
    pub fn unit(self) -> [f32; 4] {
        [self.r as f32 / 255.0, self.g as f32 / 255.0, self.b as f32 / 255.0, self.a]
    }
}

impl fmt::Display for Rgba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.a >= 1.0 {
            f.write_str(&self.to_hex())
        } else {
            write!(f, "rgba({}, {}, {}, {})", self.r, self.g, self.b, self.a)
        }
    }
}

/// A colour that must parse: for values written in this crate.
pub fn c(text: &str) -> Rgba {
    Rgba::parse(text).unwrap_or_else(|| panic!("not a colour: {text}"))
}

/// WCAG contrast ratio between two colours.
pub fn contrast_ratio(a: Rgba, b: Rgba) -> f64 {
    let (x, y) = (a.luminance(), b.luminance());
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Rounded to thousandths, as the React shell rounds glass alphas.
pub fn thousandths(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_spelling_the_tokens_use() {
        assert_eq!(Rgba::parse("#1F6688"), Some(Rgba::hex(0x1F6688)));
        assert_eq!(Rgba::parse("#abc"), Some(Rgba::hex(0xAABBCC)));
        assert_eq!(Rgba::parse("#dd665d32"), Some(Rgba::hexa(0xDD665D, 0x32)));
        assert_eq!(Rgba::parse("rgba(228, 228, 228, 0.84)"), Some(Rgba::new(228, 228, 228, 0.84)));
        assert_eq!(Rgba::parse("rgba(255,255,255,0.025)"), Some(Rgba::new(255, 255, 255, 0.025)));
        assert_eq!(Rgba::parse("transparent"), Some(Rgba::TRANSPARENT));
        assert_eq!(Rgba::parse("#12345"), None);
        assert_eq!(Rgba::parse("blue"), None);
        assert_eq!(Rgba::parse_opaque_hex("#abc"), None);
    }

    #[test]
    fn mixes_and_measures_contrast_as_the_react_shell_does() {
        assert_eq!(Rgba::hex(0x000000).mix(Rgba::WHITE, 0.5).to_hex(), "#808080");
        assert!((contrast_ratio(Rgba::WHITE, Rgba::BLACK) - 21.0).abs() < 1e-9);
        assert_eq!(Rgba::new(1, 2, 3, 0.5).to_string(), "rgba(1, 2, 3, 0.5)");
    }
}

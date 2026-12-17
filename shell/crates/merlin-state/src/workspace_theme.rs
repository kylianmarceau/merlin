//! A workspace's colour over the window (`state/workspaceTheme.ts`).

use serde::{Deserialize, Serialize};

/// The textures a workspace colour can take.
pub const TEXTURES: [&str; 4] = ["grain", "sand", "denim", "tweed"];

/// `WorkspaceTheme`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceTheme {
    /// One to three "#rrggbb" colours.
    pub stops: Vec<String>,
    pub intensity: f64,
    pub translucency: f64,
    pub angle: f64,
    pub noise: f64,
    pub texture: String,
}

impl WorkspaceTheme {
    /// A new theme of one colour.
    pub fn new(color: impl Into<String>) -> Self {
        Self { stops: vec![color.into()], intensity: 0.55, translucency: 0.7, angle: 135.0, noise: 0.0, texture: "grain".into() }
    }
}

fn is_hex(stop: &str) -> bool {
    stop.len() == 7 && stop.starts_with('#') && stop[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// A theme read back, or `None` for anything malformed.
pub fn parse_workspace_theme(value: &serde_json::Value) -> Option<WorkspaceTheme> {
    let theme: WorkspaceTheme = serde_json::from_value(value.clone()).ok()?;
    let amount = |n: f64| (0.0..=1.0).contains(&n);
    let ok = (1..=3).contains(&theme.stops.len())
        && theme.stops.iter().all(|s| is_hex(s))
        && amount(theme.intensity)
        && amount(theme.translucency)
        && amount(theme.noise)
        && theme.angle.is_finite()
        && (0.0..=360.0).contains(&theme.angle)
        && TEXTURES.contains(&theme.texture.as_str());
    ok.then_some(theme)
}

impl WorkspaceTheme {
    /// How strongly it shows over the shell (`WorkspaceTint`).
    pub fn opacity(&self) -> f64 {
        self.intensity * (1.0 - self.translucency * 0.4)
    }

    /// The diagonal lines its texture draws over a `width` by `height` area,
    /// as (line width, spacing, slant, crossed): each line runs from `x` at
    /// the top to `x + height * slant` at the bottom; tweed crosses them.
    pub fn stripes(&self) -> Option<Stripes> {
        if self.noise <= 0.0 {
            return None;
        }
        let texture = self.texture.as_str();
        Some(Stripes {
            width: if texture == "denim" { 1.2 } else { 0.6 },
            spacing: match texture {
                "sand" => 3.0,
                "tweed" => 6.0,
                _ => 4.0,
            },
            slant: match texture {
                "grain" => 0.15,
                "sand" => 0.5,
                _ => 1.0,
            },
            crossed: texture == "tweed",
            alpha: self.noise.min(1.0) * 0.22,
        })
    }
}

/// A texture's lines (`ShellGradient.swift`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stripes {
    pub width: f64,
    pub spacing: f64,
    pub slant: f64,
    pub crossed: bool,
    /// Black at this alpha.
    pub alpha: f64,
}

/// The theme of the space shown, or Appearance's for one without its own.
pub fn space_theme<'a>(
    spaces: &'a [crate::spaces::Space],
    active: Option<&str>,
    fallback: Option<&'a WorkspaceTheme>,
) -> Option<&'a WorkspaceTheme> {
    active.and_then(|id| spaces.iter().find(|s| s.id == id)).and_then(|s| s.theme.as_ref()).or(fallback)
}

/// The workspace gradient runs between points in the area's unit square,
/// `angle` degrees clockwise from pointing up, so on an area that isn't
/// square its ramp leans with the area's shape: along it the colour moves
/// `0.5 + dx·sin(angle)/width − dy·cos(angle)/height` from the middle.
/// This gives that ramp as an angle and two stops in the convention of a
/// renderer that, like GPUI's, stretches the angle's direction to the long
/// side and measures stops along that side.
pub fn stretched_ramp(angle: f64, width: f64, height: f64) -> (f64, f64, f64) {
    let (sin, cos) = angle.to_radians().sin_cos();
    if width <= 0.0 || height <= 0.0 {
        return (angle, 0.0, 1.0);
    }
    // The ramp's own direction and how fast it climbs.
    let along = (sin / width, -cos / height);
    let rise = (along.0 * along.0 + along.1 * along.1).sqrt();
    if rise == 0.0 {
        return (angle, 0.0, 1.0);
    }
    let turned = (sin * height * height).atan2(cos * width * width);
    let (tsin, tcos) = turned.sin_cos();
    let direction = if width > height { (tsin, -tcos * height / width) } else { (tsin * width / height, -tcos) };
    let extent = if direction.0.abs() > direction.1.abs() { width } else { height };
    let span = 1.0 / (extent * rise);
    (turned.to_degrees().rem_euclid(360.0), 0.5 - span / 2.0, 0.5 + span / 2.0)
}

/// `#rrggbb` from a hue in degrees and saturation and lightness from 0 to 1
/// (`ThemeEditor.tsx`'s `toHex`).
pub fn to_hex(hue: f64, saturation: f64, lightness: f64) -> String {
    let a = saturation * lightness.min(1.0 - lightness);
    let component = |n: f64| {
        let k = (n + hue / 30.0).rem_euclid(12.0);
        let channel = lightness - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (255.0 * channel).round().clamp(0.0, 255.0) as u8
    };
    format!("#{:02x}{:02x}{:02x}", component(0.0), component(8.0), component(4.0))
}

/// A colour's hue in degrees, and saturation and lightness from 0 to 1.
pub fn to_hsl(hex: &str) -> (f64, f64, f64) {
    let channel = |i: usize| hex.get(i..i + 2).and_then(|c| u8::from_str_radix(c, 16).ok()).unwrap_or(0) as f64 / 255.0;
    let (r, g, b) = (channel(1), channel(3), channel(5));
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let lightness = (max + min) / 2.0;
    let sector = if delta == 0.0 {
        0.0
    } else if max == r {
        (g - b) / delta
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    let saturation = if delta == 0.0 { 0.0 } else { delta / (1.0 - (2.0 * lightness - 1.0).abs()) };
    ((sector * 60.0 + 360.0) % 360.0, saturation, lightness)
}

/// The most colours a gradient takes.
pub const MOST_STOPS: usize = 3;

impl WorkspaceTheme {
    /// Stop `index` changed to `color`.
    pub fn with_stop(&self, index: usize, color: String) -> Self {
        let mut next = self.clone();
        if let Some(stop) = next.stops.get_mut(index) {
            *stop = color;
        }
        next
    }

    /// Another colour at the end, while there is room.
    pub fn with_added(&self, color: String) -> Self {
        let mut next = self.clone();
        if next.stops.len() < MOST_STOPS {
            next.stops.push(color);
        }
        next
    }

    /// Stop `index` taken away, keeping at least one.
    pub fn without(&self, index: usize) -> Self {
        let mut next = self.clone();
        if next.stops.len() > 1 && index < next.stops.len() {
            next.stops.remove(index);
        }
        next
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn colours_survive_a_trip_through_hsl() {
        for hex in ["#ff0000", "#3a7bd5", "#808080", "#000000", "#ffffff", "#1d2531"] {
            let (h, s, l) = super::to_hsl(hex);
            assert_eq!(super::to_hex(h, s, l), hex);
        }
        assert_eq!(super::to_hsl("#00ff00"), (120.0, 1.0, 0.5));
    }

    #[test]
    fn a_gradient_keeps_one_to_three_colours() {
        let one = super::WorkspaceTheme::new("#112233");
        assert_eq!(one.without(0).stops, ["#112233"]);
        let three = one.with_added("#445566".into()).with_added("#778899".into());
        assert_eq!(three.with_added("#000000".into()).stops.len(), 3);
        assert_eq!(three.without(1).stops, ["#112233", "#778899"]);
        assert_eq!(three.with_stop(2, "#ffffff".into()).stops[2], "#ffffff");
    }

    use super::*;
    use serde_json::json;

    fn close(a: (f64, f64, f64), b: (f64, f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6 && (a.2 - b.2).abs() < 1e-6
    }

    /// A renderer's colour fraction at a point, as GPUI's shader works it out.
    fn shaded(ramp: (f64, f64, f64), width: f64, height: f64, x: f64, y: f64) -> f64 {
        let r = (ramp.0 - 90.0).to_radians();
        let mut d = (r.cos(), r.sin());
        if width > height {
            d.1 *= height / width;
        } else {
            d.0 *= width / height;
        }
        let extent = if d.0.abs() > d.1.abs() { width } else { height };
        let len = (d.0 * d.0 + d.1 * d.1).sqrt();
        let span = ramp.2 - ramp.1;
        let t = ((x - width / 2.0) * d.0 + (y - height / 2.0) * d.1) / (len * extent * span) + (0.5 - ramp.1) / span;
        t.clamp(0.0, 1.0)
    }

    #[test]
    fn a_straight_ramp_spans_the_area() {
        assert!(close(stretched_ramp(90.0, 260.0, 900.0), (90.0, 0.0, 1.0)));
        assert!(close(stretched_ramp(180.0, 260.0, 900.0), (180.0, 0.0, 1.0)));
        assert!(close(stretched_ramp(0.0, 900.0, 260.0), (0.0, 0.0, 1.0)));
    }

    #[test]
    fn a_slanted_ramp_matches_the_unit_square_everywhere() {
        for (angle, width, height) in [(135.0, 260.0, 900.0), (135.0, 1200.0, 44.0), (30.0, 500.0, 500.0), (300.0, 700.0, 90.0)] {
            let ramp = stretched_ramp(angle, width, height);
            let (sin, cos) = f64::to_radians(angle).sin_cos();
            for (x, y) in [(0.0, 0.0), (width, height), (width * 0.3, height * 0.8), (width / 2.0, height / 2.0)] {
                let want = (0.5 + (x - width / 2.0) * sin / width - (y - height / 2.0) * cos / height).clamp(0.0, 1.0);
                let got = shaded(ramp, width, height, x, y);
                assert!((want - got).abs() < 1e-6, "{angle}° on {width}×{height} at ({x}, {y}): {got}, not {want}");
            }
        }
    }

    #[test]
    fn the_space_shown_picks_its_theme() {
        let mut home = crate::spaces::first_space(Some("home".into()));
        let work = WorkspaceTheme::new("#336699");
        let fallback = WorkspaceTheme::new("#aa0000");
        assert_eq!(space_theme(std::slice::from_ref(&home), Some("home"), Some(&fallback)), Some(&fallback));
        home.theme = Some(work.clone());
        assert_eq!(space_theme(std::slice::from_ref(&home), Some("home"), Some(&fallback)), Some(&work));
        assert_eq!(space_theme(std::slice::from_ref(&home), Some("gone"), None), None);
    }

    #[test]
    fn a_texture_draws_lines_only_with_noise() {
        let mut theme = WorkspaceTheme::new("#336699");
        assert_eq!(theme.stripes(), None);
        theme.noise = 0.5;
        theme.texture = "tweed".into();
        let stripes = theme.stripes().unwrap();
        assert!(stripes.crossed && stripes.spacing == 6.0 && (stripes.alpha - 0.11).abs() < 1e-9);
        assert!((theme.opacity() - 0.55 * (1.0 - 0.7 * 0.4)).abs() < 1e-9);
    }

    #[test]
    fn only_well_formed_themes_are_read() {
        let good = json!({ "stops": ["#112233", "#AABBCC"], "intensity": 0.5, "translucency": 1, "angle": 90, "noise": 0, "texture": "sand" });
        assert_eq!(parse_workspace_theme(&good).unwrap().stops.len(), 2);
        for bad in [
            json!({ "stops": [], "intensity": 0.5, "translucency": 1, "angle": 90, "noise": 0, "texture": "sand" }),
            json!({ "stops": ["red"], "intensity": 0.5, "translucency": 1, "angle": 90, "noise": 0, "texture": "sand" }),
            json!({ "stops": ["#112233"], "intensity": 2, "translucency": 1, "angle": 90, "noise": 0, "texture": "sand" }),
            json!({ "stops": ["#112233"], "intensity": 0.5, "translucency": 1, "angle": 400, "noise": 0, "texture": "sand" }),
            json!({ "stops": ["#112233"], "intensity": 0.5, "translucency": 1, "angle": 90, "noise": 0, "texture": "silk" }),
            json!(null),
        ] {
            assert!(parse_workspace_theme(&bad).is_none(), "{bad}");
        }
    }
}

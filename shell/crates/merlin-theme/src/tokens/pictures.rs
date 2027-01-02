//! The small pictures in Settings › Appearance: how large they are, and the
//! colours of what they are painted from. What takes the Space's colours is
//! worked out from those (`merlin_ui::scenery`).

use super::shadow::Shadow;
use crate::Rgba;

/// How high a picture is: the colour schemes', and the two smaller choices'.
pub const SCHEME: f32 = 94.0;
pub const CHOICE: f32 = 84.0;
/// The widest one gets, and the narrowest before two choices that stand side
/// by side go under each other.
pub const WIDEST: f32 = 180.0;
pub const NARROWEST: f32 = 84.0;
/// The room between two pictures, in a row of its own and in half of one.
pub const GAP: f32 = 10.0;
pub const PAIR_GAP: f32 = 12.0;
/// The room either side of the line between two choices.
pub const GROUPS: f32 = 14.0;
/// The room over a choice and under it, and under its title.
pub const ABOVE: f32 = 12.0;
pub const BELOW: f32 = 11.0;
pub const TITLE: f32 = 5.0;
/// The name under a picture.
pub const NAME: f32 = 8.0;

pub const ROUND: f32 = 10.0;
/// A picture's edge: a light line on a dark one.
pub const EDGE_LIGHT: (Rgba, f32, f32) = (Rgba::WHITE, 0.16, 0.5);
pub const EDGE_DARK: (Rgba, f32, f32) = (Rgba::BLACK, 0.1, 1.0);
/// The ring round the chosen one: how far out it stands, and how thick.
pub const RING: f32 = 4.0;
pub const RING_LINE: f32 = 2.0;
/// What the keyboard puts round that.
pub const HALO: (f32, f32) = (3.0, 0.35);

/// The shadow of a picture lifted this far, 0 to 1.
pub fn shadow(up: f32) -> Shadow {
    let up = up.max(0.0);
    Shadow { opacity: 0.08 + 0.2 * up, radius: 1.0 + 6.5 * up, offset_y: 1.0 + 6.0 * up }
}

/// Where Auto's day gives way to its night, as shares of the width: along
/// the top, and along the foot.
pub const SLANT: (f32, f32) = (0.6, 0.4);

/// How far the background goes past the picture on every side, and how far
/// it shifts as the pointer goes from the middle to an edge.
pub const OVER: f32 = 7.0;
pub const FAR: (f32, f32) = (3.0, 2.0);
/// How far what stands before it goes the other way.
pub const WINDOW_SHIFTS: (f32, f32) = (4.5, 3.0);
pub const CORNER_SHIFTS: (f32, f32) = (4.0, 3.0);
pub const PANEL_SHIFTS: (f32, f32) = (5.0, 3.5);

/// The light some of the folds catch: this hue, this far towards it, and
/// less of it from a Space with little colour.
pub const WARM: (f32, f32) = (0.33, 0.5);
pub const WARMTH: f32 = 0.62;
pub const WARMS: f32 = 1.5;

/// One fold: how high it stands at the right and at the left, as shares of
/// the picture's height, how much it bows, and how near it lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fold {
    pub top: f32,
    pub foot: f32,
    pub bow: f32,
    pub near: f32,
}

/// From the furthest to the nearest.
pub const FOLDS: [Fold; 5] = [
    Fold { top: -0.18, foot: 1.02, bow: 0.2, near: 0.1 },
    Fold { top: 0.04, foot: 0.86, bow: 0.42, near: 0.34 },
    Fold { top: 0.22, foot: 0.78, bow: 0.2, near: 0.58 },
    Fold { top: 0.46, foot: 0.8, bow: 0.5, near: 0.82 },
    Fold { top: 0.72, foot: 0.84, bow: 0.3, near: 1.0 },
];
/// How soft a fold's shadow is and how far up it lies, in a picture this wide.
pub const FOLDS_DRAWN_AT: f32 = 150.0;
pub const FOLD_SOFT: f32 = 5.5;
pub const FOLD_LIFTS: f32 = 2.0;

/// The small window by day and by night: its words, its bar with the open
/// tab, and its page.
pub const WINDOW_INK: (Rgba, Rgba) = (Rgba::hex(0x282828), Rgba::hex(0xECECEC));
pub const WINDOW_BAR: (Rgba, Rgba) = (Rgba::hex(0xF7F5F6), Rgba::hex(0x383439));
pub const WINDOW_PAGE: (Rgba, Rgba) = (Rgba::hex(0xFFFFFF), Rgba::hex(0x262427));
/// Three sites' icons.
pub const SITES: [(Rgba, Rgba); 3] = [
    (Rgba::hex(0x608CC8), Rgba::hex(0x78AADC)),
    (Rgba::hex(0xE2A046), Rgba::hex(0xE8B060)),
    (Rgba::hex(0x60A878), Rgba::hex(0x82BE92)),
];
/// The window's own buttons.
pub const LIGHTS: [Rgba; 3] = [Rgba::hex(0xFF605C), Rgba::hex(0xFFBD44), Rgba::hex(0x00CA4E)];
/// The widest it is drawn whole.
pub const WINDOW_MOST: f32 = 112.0;
/// The corner of one is drawn larger: points to a unit of its drawing, at
/// least and at most.
pub const CORNER_UNIT: (f32, f32) = (1.36, 1.7);

/// The panel: at most this large, solid by day and by night, and the words
/// on it by day.
pub const PANEL_MOST: (f32, f32) = (80.0, 58.0);
pub const PANEL_ROUND: f32 = 9.5;
pub const PANEL: (Rgba, Rgba) = (Rgba::hex(0xFFFFFF), Rgba::hex(0x262626));
pub const PANEL_INK: Rgba = Rgba::hex(0x121416);
/// Its tiles, and how much of each there is.
pub const GLASS_TILE_BY_DAY: (Rgba, f32) = (Rgba::WHITE, 0.38);
pub const GLASS_TILE_BY_NIGHT: (Rgba, f32) = (Rgba::hex(0x121214), 0.24);
pub const SOLID_TILE_BY_DAY: (Rgba, f32) = (Rgba::hex(0x1E2D24), 0.075);
pub const SOLID_TILE_BY_NIGHT: (Rgba, f32) = (Rgba::WHITE, 0.1);
pub const SOLID_EDGE_BY_DAY: (Rgba, f32) = (Rgba::hex(0x14281E), 0.14);
pub const SOLID_EDGE_BY_NIGHT: (Rgba, f32) = (Rgba::WHITE, 0.13);

/// How much glass blurs what is behind it, in points: less than the real
/// one, as the picture is smaller.
pub const FROST: f32 = 3.4;

/// How the system's glass tones what lies behind it, as fitted to
/// photographs of it: how light comes through, and how much of the colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    curve: &'static [(f32, f32)],
    pub live: f32,
    /// How much of the brightness comes through as it was.
    pub clear: f32,
}

impl Glass {
    /// How light it is over something this light, both 0 to 255.
    pub fn tone(&self, light: f32) -> f32 {
        let next = self.curve.iter().position(|point| point.0 >= light).unwrap_or(self.curve.len() - 1).max(1);
        let ((from, low), (to, high)) = (self.curve[next - 1], self.curve[next]);
        low + (high - low) * ((light - from) / (to - from)).clamp(0.0, 1.0)
    }
}

pub const GLASS_BY_NIGHT: Glass = Glass {
    curve: &[
        (0.0, 13.0),
        (30.0, 22.0),
        (64.0, 37.0),
        (100.0, 53.0),
        (150.0, 76.0),
        (200.0, 100.0),
        (235.0, 119.0),
        (255.0, 131.0),
    ],
    live: 0.86,
    clear: 0.34,
};
pub const GLASS_BY_DAY: Glass = Glass {
    curve: &[
        (0.0, 115.0),
        (12.0, 120.0),
        (24.0, 125.0),
        (36.0, 130.0),
        (48.0, 136.0),
        (64.0, 143.0),
        (80.0, 150.0),
        (100.0, 158.0),
        (125.0, 169.0),
        (150.0, 179.0),
        (175.0, 190.0),
        (200.0, 200.0),
        (220.0, 207.0),
        (235.0, 214.0),
        (245.0, 217.0),
        (255.0, 222.0),
    ],
    live: 0.84,
    clear: 0.12,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_evens_out_what_lies_behind_it() {
        for glass in [GLASS_BY_DAY, GLASS_BY_NIGHT] {
            let tones: Vec<f32> = (0..=255).map(|light| glass.tone(light as f32)).collect();
            assert!(tones.windows(2).all(|pair| pair[1] >= pair[0]), "lighter stays lighter");
            assert!(tones[255] - tones[0] < 130.0, "and closer together");
        }
        assert!(GLASS_BY_DAY.tone(0.0) > 100.0 && GLASS_BY_NIGHT.tone(255.0) < 140.0);
    }
}

//! Each design has a fixed surface and matching field inks in both window themes.
use super::{geometry, shadow, space};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub surface: &'static str,
    pub text: u32,
    pub placeholder: u32,
    pub caret: u32,
    pub selection: u32,
    pub secondary: u32,
}
pub const ECHO: Palette = Palette {
    surface: "#101115",
    text: 0xf7f9ff,
    placeholder: 0xa7a8b1,
    caret: 0x9abfff,
    selection: 0x7794ff66,
    secondary: 0xa7a8b1,
};
pub const KEYCAP: Palette = Palette {
    surface: "#eae9e6",
    text: 0x363532,
    placeholder: 0x706e68,
    caret: 0x244bdd,
    selection: 0x3664ff40,
    secondary: 0x595854,
};
pub const MERLIN98: Palette = Palette {
    surface: "#008080",
    text: 0x000000,
    placeholder: 0x6a6a6a,
    caret: 0x000000,
    selection: 0x00008038,
    secondary: 0xffffff,
};
pub const SIGNAL: Palette = Palette {
    surface: "#0c110f",
    text: 0xe7f2e8,
    placeholder: 0x99a59c,
    caret: 0xc1fb88,
    selection: 0xa5f17044,
    secondary: 0x99a59c,
};

/// Preserve the original Merlin input's center line independent of artwork and suggestions.
pub fn field_center(height: f32) -> f32 {
    let top = (height * 0.36).round().max(space::XL + geometry::START_FALCON - geometry::START_FALCON_TUCK);
    top + space::SM + geometry::NEW_TAB_INPUT / 2.
}

pub const GO_SIZE: f32 = 34.;
pub const GO_HOVER: u32 = 0xffffff24;
pub const COMPACT_WIDTH: f32 = 390.;
pub const MERLIN98_WIDTH: f32 = 618.;
pub mod echo {
    use super::shadow;
    pub const WIDTH: f32 = 510.;
    pub const HEIGHT: f32 = 58.;
    pub const MARK_GAP: f32 = 34.;
    pub const MARK_MIN: f32 = 84.;
    pub const MARK_MAX: f32 = 116.;
    pub const RADIUS: f32 = 18.;
    pub const INSET: f32 = 20.;
    pub const TRAILING: f32 = 13.;
    pub const GAP: f32 = 14.;
    pub const PROMPT: f32 = 22.;
    pub const STROKE: f32 = 1.9;
    pub const EDGE: f32 = 1.;
    pub const LINE: f32 = 23.;
    pub const SHADOW: shadow::Shadow = shadow::Shadow { offset_y: 14., radius: 18., opacity: 0.13 };
    pub const FEATHERS: [u32; 6] = [0xacd5ff, 0x83b5ff, 0x608dff, 0x426dff, 0x2c4ef2, 0x2234aa];
    pub const PLUME: [u32; 2] = [0xf5fdff, 0x91b3ff];
    pub const FIELD: u32 = 0x202126;
    pub const BORDER: u32 = 0x38393f;
    pub const FOCUSED: u32 = 0x50525c;
    pub const RETURN: u32 = 0xe6ecff;
    pub const GO: u32 = 0xffffff10;
}
pub mod signal {
    pub const COLUMNS: f32 = 70.;
    pub const ROWS: f32 = 17.;
    pub const DOT_DIAMETER: f32 = 0.792;
    pub const WIDTH: f32 = 560.;
    pub const DISPLAY_WIDTH: f32 = 380.;
    pub const HEIGHT: f32 = 54.;
    pub const SIZE: f32 = 19.;
    pub const INSET: f32 = 43.;
    pub const LIFT: f32 = 10.;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_center_matches_the_original_new_tab_card() {
        // The previous card began at 36% of the page, with room for its
        // falcon on short pages. The 52pt field had 8pt of top padding.
        for (height, center) in [(240., 137.), (600., 250.), (831., 333.), (1024., 403.)] {
            assert_eq!(field_center(height), center);
        }
    }
}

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
/// Space for a compact search field and its controls alongside the sidebar.
pub const MIN_PAGE_WIDTH: f32 = 300.;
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
    pub const RESULT_WIDTH: f32 = 460.;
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

/// Measured from the four new-tab studies. The window theme does not
/// recolor the dropdown independently of its editor.
pub mod results {
    use crate::{Rgba, tokens::shadow::Shadow};
    pub const STEP: f32 = 41.;
    pub const INSET: f32 = 9.;
    pub const GUTTER: f32 = 13.;
    pub const GAP: f32 = 15.;
    pub const RADIUS: f32 = 10.;
    pub const LOUPE: f32 = 19.;
    pub const TEXT: u32 = 0xe0e1e7;
    pub const SECONDARY: u32 = 0xa0a4af;
    pub const SYMBOL: u32 = 0xa4a8b4;
    pub const ACTIVE: u32 = 0xf7fbff;
    pub const ACCENT: u32 = 0xb6d4ff;
    pub const RULE: u32 = 0xffffff15;
    pub const HIGHLIGHT: [u32; 2] = [0x324362, 0x2b3345];

    pub const TRAY_GAP: f32 = 18.;
    pub const TRAY_RADIUS: f32 = 17.;
    pub const TRAY_SHADOW: Shadow = Shadow { offset_y: 9., radius: 14., opacity: 0.13 };
    pub const TRAY: [u32; 2] = [0xfaf9f5, 0xf8f7f2];
    pub const TRAY_EDGE: u32 = 0xd9d6ce;
    pub const KEY_STEP: f32 = 45.;
    pub const KEY_TEXT: u32 = 0x423f3a;
    pub const KEY_DETAIL: u32 = 0x736f67;
    pub const KEY_INK: u32 = 0x6a675f;
    pub const KEY_BLUE: u32 = 0x2148d9;
    pub const KEY_FACE: [u32; 2] = [0xf4f2ec, 0xfffefa];
    pub const KEY_ACTIVE: [u32; 2] = [0x446fff, 0x244bec];
    pub const KEY_SHADOW: Shadow = Shadow { offset_y: 3., radius: 1., opacity: 1. };
    pub const KEY_BASE: Rgba = Rgba::hex(0xc6c2b9);
    pub const KEY_BASE_BLUE: Rgba = Rgba::hex(0x0927a7);
    pub const KEY_WIDTH: f32 = 26.;
    pub const KEY_RADIUS: f32 = 6.;
    pub const KEY_SIZE: f32 = 15.5;
    pub const KEY_GAP: f32 = 14.;

    pub const RETRO_STEP: f32 = 38.;
    pub const RETRO_COMPACT: f32 = 35.;
    pub const RETRO_DETAIL: u32 = 0x535353;

    pub const LED_TEXT: u32 = 0xd3ddd4;
    pub const LED_DETAIL: u32 = 0x93a498;
    pub const LED_DOT: u32 = 0x546056;
    pub const LED_LINE: u32 = 0x597257;
    pub const LED_PITCH: f32 = 6.;
    pub const LED_SIZE: f32 = 2.8;
}

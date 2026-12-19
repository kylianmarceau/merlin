//! Native new tabs. Each design keeps its identity across the two resolved
//! window modes, from the toolbar surface down to the selected result.
use super::{geometry, shadow, space};
use crate::{Mode, Rgba};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub surface: &'static str,
    pub text: u32,
    pub placeholder: u32,
    pub caret: u32,
    pub selection: u32,
    pub secondary: u32,
}

/// The desktop, native text field and private-window note. The raised
/// dialog and its inset controls use the same mode in `merlin98`.
pub fn retro(mode: Mode) -> Palette {
    match mode {
        Mode::Light => Palette {
            surface: "#008080",
            text: 0x000000,
            placeholder: 0x6a6a6a,
            caret: 0x000000,
            selection: 0x00008038,
            secondary: 0xffffff,
        },
        Mode::Dark => Palette {
            surface: "#063c40",
            text: 0xf1f4fa,
            placeholder: 0xaab8cb,
            caret: 0xf1f4fa,
            selection: 0x589aff70,
            secondary: 0xd4efea,
        },
    }
}

/// Preserve the original Merlin input's center line independent of artwork and suggestions.
pub fn field_center(height: f32) -> f32 {
    let top = (height * 0.36).round().max(space::XL + geometry::START_FALCON - geometry::START_FALCON_TUCK);
    top + space::SM + geometry::NEW_TAB_INPUT / 2.
}

pub const GO_SIZE: f32 = 34.;
pub fn go_hover(mode: Mode) -> u32 {
    if mode.is_dark() { 0xffffff24 } else { 0x14244715 }
}
pub const COMPACT_WIDTH: f32 = 390.;
/// Space for a compact search field and its controls alongside the sidebar.
pub const MIN_PAGE_WIDTH: f32 = 300.;
pub const MERLIN98_WIDTH: f32 = 618.;
pub mod echo {
    use super::{Mode, Palette, Rgba, shadow};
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

    #[derive(Debug)]
    pub struct Colors {
        pub page: Palette,
        pub feathers: [u32; 6],
        pub plume: [u32; 2],
        pub field: u32,
        pub border: u32,
        pub focused: u32,
        pub arrow: u32,
        pub button: u32,
        pub shadow: Rgba,
        pub rule: u32,
        pub text: Rgba,
        pub detail: Rgba,
        pub symbol: Rgba,
        pub active: Rgba,
        pub accent: Rgba,
        pub highlight: [u32; 2],
    }

    const LIGHT: Colors = Colors {
        page: Palette {
            surface: "#f4f6fb",
            text: 0x182338,
            placeholder: 0x656e80,
            caret: 0x315cce,
            selection: 0x467afa40,
            secondary: 0x596378,
        },
        feathers: [0x3458e9, 0x4071f7, 0x538cff, 0x74a7ff, 0x90bdff, 0xadcfff],
        plume: [0x1e349c, 0x356df2],
        field: 0xffffff,
        border: 0xd5dbe7,
        focused: 0xb2c3e6,
        arrow: 0x315cce,
        button: 0x315cce10,
        shadow: Rgba::hex(0x415384),
        rule: 0x283e671c,
        text: Rgba::hex(0x2a3448),
        detail: Rgba::hex(0x626e83),
        symbol: Rgba::hex(0x748098),
        active: Rgba::hex(0x132d60),
        accent: Rgba::hex(0x2852a9),
        highlight: [0xdbe8ff, 0xeef3ff],
    };

    const DARK: Colors = Colors {
        page: Palette {
            surface: "#101115",
            text: 0xf7f9ff,
            placeholder: 0xa7a8b1,
            caret: 0x9abfff,
            selection: 0x7794ff66,
            secondary: 0xa7a8b1,
        },
        feathers: [0xacd5ff, 0x83b5ff, 0x608dff, 0x426dff, 0x2c4ef2, 0x2234aa],
        plume: [0xf5fdff, 0x91b3ff],
        field: 0x202126,
        border: 0x38393f,
        focused: 0x50525c,
        arrow: 0xe6ecff,
        button: 0xffffff10,
        shadow: Rgba::BLACK,
        rule: 0xffffff15,
        text: Rgba::hex(0xe0e1e7),
        detail: Rgba::hex(0xa0a4af),
        symbol: Rgba::hex(0xa4a8b4),
        active: Rgba::hex(0xf7fbff),
        accent: Rgba::hex(0xb6d4ff),
        highlight: [0x324362, 0x2b3345],
    };

    pub const fn colors(mode: Mode) -> &'static Colors {
        match mode {
            Mode::Light => &LIGHT,
            Mode::Dark => &DARK,
        }
    }
}

pub mod keycap {
    use super::{Mode, Palette, Rgba};

    #[derive(Debug)]
    pub struct Colors {
        pub page: Palette,
        pub tray: [u32; 2],
        pub rim: Rgba,
        pub edge: Rgba,
        pub text: Rgba,
        pub detail: Rgba,
        pub active: Rgba,
        pub digit: Rgba,
        pub face: [u32; 2],
        pub base: Rgba,
    }

    const LIGHT: Colors = Colors {
        page: Palette {
            surface: "#eae9e6",
            text: 0x363532,
            placeholder: 0x706e68,
            caret: 0x244bdd,
            selection: 0x3664ff40,
            secondary: 0x595854,
        },
        tray: [0xfaf9f5, 0xf8f7f2],
        rim: Rgba::WHITE,
        edge: Rgba::hex(0xd9d6ce),
        text: Rgba::hex(0x423f3a),
        detail: Rgba::hex(0x706c64),
        active: Rgba::hex(0x2148d9),
        digit: Rgba::hex(0x6a675f),
        face: [0xf4f2ec, 0xfffefa],
        base: Rgba::hex(0xc6c2b9),
    };

    const DARK: Colors = Colors {
        page: Palette {
            surface: "#17181b",
            text: 0xf4f4f5,
            placeholder: 0xbcbec5,
            caret: 0x98b5ff,
            selection: 0x638dff59,
            secondary: 0xb5b7bf,
        },
        tray: [0x292b30, 0x25272c],
        rim: Rgba::hex(0x45474e),
        edge: Rgba::hex(0x0f1013),
        text: Rgba::hex(0xececf1),
        detail: Rgba::hex(0xadafb9),
        active: Rgba::hex(0x98b5ff),
        digit: Rgba::hex(0xe9eaf0),
        face: [0x494c56, 0x393c44],
        base: Rgba::hex(0x17181c),
    };

    pub const fn colors(mode: Mode) -> &'static Colors {
        match mode {
            Mode::Light => &LIGHT,
            Mode::Dark => &DARK,
        }
    }
}

pub mod signal {
    use super::{Mode, Palette, Rgba};

    #[derive(Debug)]
    pub struct Colors {
        pub page: Palette,
        pub text: Rgba,
        pub detail: Rgba,
        pub dot: u32,
        pub line: u32,
    }

    const LIGHT: Colors = Colors {
        page: Palette {
            surface: "#f0f5eb",
            text: 0x162e20,
            placeholder: 0x526755,
            caret: 0x236b33,
            selection: 0x58ab5644,
            secondary: 0x516556,
        },
        text: Rgba::hex(0x263e2e),
        detail: Rgba::hex(0x536855),
        dot: 0x809583,
        line: 0x7d977b,
    };

    const DARK: Colors = Colors {
        page: Palette {
            surface: "#0c110f",
            text: 0xe7f2e8,
            placeholder: 0x99a59c,
            caret: 0xc1fb88,
            selection: 0xa5f17044,
            secondary: 0x99a59c,
        },
        text: Rgba::hex(0xd3ddd4),
        detail: Rgba::hex(0x93a498),
        dot: 0x546056,
        line: 0x597257,
    };

    pub const fn colors(mode: Mode) -> &'static Colors {
        match mode {
            Mode::Light => &LIGHT,
            Mode::Dark => &DARK,
        }
    }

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
    use crate::color::{c, contrast_ratio};
    use crate::tokens::merlin98;

    #[test]
    fn every_design_changes_with_the_window_and_keeps_its_field_readable() {
        let pages = |mode| [echo::colors(mode).page, keycap::colors(mode).page, retro(mode), signal::colors(mode).page];
        for (light, dark) in pages(Mode::Light).into_iter().zip(pages(Mode::Dark)) {
            assert!(c(light.surface).luminance() > c(dark.surface).luminance());
            assert_ne!(light.selection, dark.selection);
            assert_ne!(light.caret, dark.caret);
        }
        for mode in [Mode::Light, Mode::Dark] {
            let [echo, keys, desktop, signal] = pages(mode);
            // Sample the lower-contrast end of each baked key face.
            let key_face = if mode.is_dark() { 0x42454e } else { 0xf4f2ec };
            for (page, field) in [
                (echo, Rgba::hex(echo::colors(mode).field)),
                (keys, Rgba::hex(key_face)),
                (desktop, merlin98::colors(mode).field),
                (signal, c(signal.surface)),
            ] {
                assert!(contrast_ratio(Rgba::hex(page.text), field) >= 4.5, "{page:?}");
                assert!(contrast_ratio(Rgba::hex(page.placeholder), field) >= 4.5, "{page:?}");
                assert!(contrast_ratio(Rgba::hex(page.caret), field) >= 3., "{page:?}");
                assert!(contrast_ratio(Rgba::hex(page.secondary), c(page.surface)) >= 4.5, "{page:?}");
            }
        }
    }

    #[test]
    fn suggestions_stay_readable_on_both_ends_of_each_gradient() {
        for mode in [Mode::Light, Mode::Dark] {
            let echo = echo::colors(mode);
            let keys = keycap::colors(mode);
            let signal = signal::colors(mode);
            let check = |background, colors: &[Rgba]| {
                for &ink in colors {
                    assert!(contrast_ratio(ink, background) >= 4.5, "{ink:?} on {background:?}");
                }
            };
            check(Rgba::hex(echo.field), &[echo.text, echo.detail]);
            check(c(signal.page.surface), &[signal.text, signal.detail, Rgba::hex(signal.page.caret)]);
            for end in 0..2 {
                check(Rgba::hex(echo.highlight[end]), &[echo.active, echo.accent]);
                check(Rgba::hex(keys.tray[end]), &[keys.text, keys.detail, keys.active]);
                check(Rgba::hex(keys.face[end]), &[keys.digit]);
            }
        }
    }

    #[test]
    fn search_center_matches_the_original_new_tab_card() {
        // The previous card began at 36% of the page, with room for its
        // falcon on short pages. The 52pt field had 8pt of top padding.
        for (height, center) in [(240., 137.), (600., 250.), (831., 333.), (1024., 403.)] {
            assert_eq!(field_center(height), center);
        }
    }
}

/// Suggestion layout and the blue action key shared by both Keycap finishes.
pub mod results {
    use crate::{Rgba, tokens::shadow::Shadow};
    pub const STEP: f32 = 41.;
    pub const INSET: f32 = 9.;
    pub const GUTTER: f32 = 13.;
    pub const GAP: f32 = 15.;
    pub const RADIUS: f32 = 10.;
    pub const LOUPE: f32 = 19.;

    pub const TRAY_GAP: f32 = 18.;
    pub const TRAY_RADIUS: f32 = 17.;
    pub const TRAY_SHADOW: Shadow = Shadow { offset_y: 9., radius: 14., opacity: 0.13 };
    pub const KEY_STEP: f32 = 45.;
    pub const KEY_ACTIVE: [u32; 2] = [0x446fff, 0x244bec];
    pub const KEY_SHADOW: Shadow = Shadow { offset_y: 3., radius: 1., opacity: 1. };
    pub const KEY_BASE_BLUE: Rgba = Rgba::hex(0x0927a7);
    pub const KEY_WIDTH: f32 = 26.;
    pub const KEY_RADIUS: f32 = 6.;
    pub const KEY_SIZE: f32 = 15.5;
    pub const KEY_GAP: f32 = 14.;

    pub const RETRO_STEP: f32 = 38.;
    pub const RETRO_COMPACT: f32 = 35.;

    pub const LED_PITCH: f32 = 6.;
    pub const LED_SIZE: f32 = 2.8;
}

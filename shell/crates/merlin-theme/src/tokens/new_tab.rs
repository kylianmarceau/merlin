//! Native new tabs. Each design keeps its identity across the two resolved
//! window modes, from the toolbar surface down to the selected result, and
//! wears the Space's colour: the tables here are what each was drawn in, and
//! `colors` gives them in a Space's hue at the same brightness.
use super::{geometry, shadow, space};
use crate::space_tint::SpaceTint;
use crate::{Mode, Rgba};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub surface: Rgba,
    pub text: u32,
    pub placeholder: u32,
    pub caret: u32,
    pub selection: u32,
    pub secondary: u32,
}

/// How much of the Space's colour, at least, a page's backdrop lets through.
const WASH: f32 = 0.014;
const WASH_DARK: f32 = 0.024;

/// `0xRRGGBB` in the Space's hue.
fn worn(tint: SpaceTint, rgb: u32) -> u32 {
    packed(tint.wear(Rgba::hex(rgb)))
}

fn packed(ink: Rgba) -> u32 {
    u32::from_be_bytes([0, ink.r, ink.g, ink.b])
}

/// `0xRRGGBBAA` in the Space's hue.
fn worn_clear(tint: SpaceTint, rgba: u32) -> u32 {
    worn(tint, rgba >> 8) << 8 | rgba & 0xff
}

/// An accent: a light one, on a dark page, stays as colourful as it was.
fn accent(tint: SpaceTint, mode: Mode, ink: Rgba) -> Rgba {
    if mode.is_dark() { tint.shine(ink) } else { tint.wear(ink) }
}

impl Palette {
    fn wearing(self, tint: SpaceTint, mode: Mode) -> Self {
        Self {
            surface: tint.wash(self.surface, if mode.is_dark() { WASH_DARK } else { WASH }),
            text: worn(tint, self.text),
            placeholder: worn(tint, self.placeholder),
            caret: packed(accent(tint, mode, Rgba::hex(self.caret))),
            selection: worn_clear(tint, self.selection),
            secondary: worn(tint, self.secondary),
        }
    }
}

/// The light around the field as a tab opens, in the Space's colour.
pub const GLOW: shadow::Shadow = shadow::Shadow { offset_y: 0., radius: 44., opacity: 0.62 };
pub const GLOW_DARK: shadow::Shadow = shadow::Shadow { opacity: 0.8, ..GLOW };
const GLOW_INK: Rgba = Rgba::hex(0x538cff);

/// That light `strength` of the way up, 0 to 1, and its colour.
pub fn glow(mode: Mode, tint: SpaceTint, strength: f32) -> (shadow::Shadow, Rgba) {
    let full = if mode.is_dark() { GLOW_DARK } else { GLOW };
    (shadow::Shadow { opacity: full.opacity * strength, ..full }, tint.wear(GLOW_INK))
}

/// The desktop, native text field and private-window note. The raised
/// dialog and its inset controls use the same mode in `merlin98`.
pub fn retro(mode: Mode, tint: SpaceTint) -> Palette {
    retro_drawn(mode).wearing(tint, mode)
}

fn retro_drawn(mode: Mode) -> Palette {
    match mode {
        Mode::Light => Palette {
            surface: Rgba::hex(0x008080),
            text: 0x000000,
            placeholder: 0x6a6a6a,
            caret: 0x000000,
            selection: 0x00008038,
            secondary: 0xffffff,
        },
        Mode::Dark => Palette {
            surface: Rgba::hex(0x063c40),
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
    use super::{Mode, Palette, Rgba, SpaceTint, WASH_DARK, accent, packed, shadow, worn, worn_clear};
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

    #[derive(Clone, Copy, Debug)]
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
            surface: Rgba::hex(0xf4f6fb),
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
            surface: Rgba::hex(0x101115),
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

    pub fn colors(mode: Mode, tint: SpaceTint) -> Colors {
        let own = if mode.is_dark() { DARK } else { LIGHT };
        let all = |inks: [u32; 2]| inks.map(|ink| worn(tint, ink));
        Colors {
            page: own.page.wearing(tint, mode),
            feathers: own.feathers.map(|ink| worn(tint, ink)),
            plume: all(own.plume),
            // White on a light page; on a dark one it is lit by the same colour.
            field: if mode.is_dark() { packed(tint.wash(Rgba::hex(own.field), WASH_DARK)) } else { own.field },
            border: worn(tint, own.border),
            focused: worn(tint, own.focused),
            arrow: worn(tint, own.arrow),
            button: worn_clear(tint, own.button),
            shadow: tint.wear(own.shadow),
            rule: worn_clear(tint, own.rule),
            text: tint.wear(own.text),
            detail: tint.wear(own.detail),
            symbol: tint.wear(own.symbol),
            active: tint.wear(own.active),
            accent: accent(tint, mode, own.accent),
            highlight: all(own.highlight),
        }
    }
}

pub mod keycap {
    use super::{Mode, Palette, Rgba, SpaceTint, accent, worn};

    #[derive(Clone, Copy, Debug)]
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
        /// The key that opens the chosen result, as the Go key.
        pub action: [u32; 2],
        pub action_base: Rgba,
    }

    const ACTION: [u32; 2] = [0x446fff, 0x244bec];
    const ACTION_BASE: Rgba = Rgba::hex(0x0927a7);

    const LIGHT: Colors = Colors {
        page: Palette {
            surface: Rgba::hex(0xeae9e6),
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
        action: ACTION,
        action_base: ACTION_BASE,
    };

    const DARK: Colors = Colors {
        page: Palette {
            surface: Rgba::hex(0x17181b),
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
        action: ACTION,
        action_base: ACTION_BASE,
    };

    pub fn colors(mode: Mode, tint: SpaceTint) -> Colors {
        let own = if mode.is_dark() { DARK } else { LIGHT };
        let all = |inks: [u32; 2]| inks.map(|ink| worn(tint, ink));
        Colors {
            page: own.page.wearing(tint, mode),
            tray: all(own.tray),
            rim: tint.wear(own.rim),
            edge: tint.wear(own.edge),
            text: tint.wear(own.text),
            detail: tint.wear(own.detail),
            active: accent(tint, mode, own.active),
            digit: tint.wear(own.digit),
            face: all(own.face),
            base: tint.wear(own.base),
            action: all(own.action),
            action_base: tint.wear(own.action_base),
        }
    }
}

pub mod signal {
    use super::{Mode, Palette, Rgba, SpaceTint, worn};

    #[derive(Clone, Copy, Debug)]
    pub struct Colors {
        pub page: Palette,
        pub text: Rgba,
        pub detail: Rgba,
        pub dot: u32,
        pub line: u32,
    }

    const LIGHT: Colors = Colors {
        page: Palette {
            surface: Rgba::hex(0xf0f5eb),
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
            surface: Rgba::hex(0x0c110f),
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

    pub fn colors(mode: Mode, tint: SpaceTint) -> Colors {
        let own = if mode.is_dark() { DARK } else { LIGHT };
        Colors {
            page: own.page.wearing(tint, mode),
            text: tint.wear(own.text),
            detail: tint.wear(own.detail),
            dot: worn(tint, own.dot),
            line: worn(tint, own.line),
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
    use crate::color::contrast_ratio;
    use crate::tokens::merlin98;

    /// The nine Space colours, the wildest mixes, and none.
    fn tints() -> Vec<SpaceTint> {
        let nine = [0x8E8E93, 0xD37B8B, 0xC1575C, 0xD87249, 0xE3AC38, 0x3EB489, 0x4691C3, 0x7873AF, 0xC07A98];
        let wild = [0xFF0000, 0xFFFF00, 0x00FF00, 0x00FFFF, 0x0000FF, 0xFF00FF, 0x000000, 0xFFFFFF];
        nine.into_iter().chain(wild).map(|space| SpaceTint::of(Rgba::hex(space))).chain([SpaceTint::GREY]).collect()
    }

    #[test]
    fn every_design_changes_with_the_window_and_keeps_its_field_readable() {
        for tint in tints() {
            let pages = |mode| {
                [
                    echo::colors(mode, tint).page,
                    keycap::colors(mode, tint).page,
                    retro(mode, tint),
                    signal::colors(mode, tint).page,
                ]
            };
            for (light, dark) in pages(Mode::Light).into_iter().zip(pages(Mode::Dark)) {
                assert!(light.surface.luminance() > dark.surface.luminance());
                assert_ne!(light.selection, dark.selection);
                assert_ne!(light.caret, dark.caret);
            }
            for mode in [Mode::Light, Mode::Dark] {
                let [echo, keys, desktop, signal] = pages(mode);
                // Sample the lower-contrast end of each baked key face.
                let key_face = tint.wear(Rgba::hex(if mode.is_dark() { 0x42454e } else { 0xf4f2ec }));
                for (page, field) in [
                    (echo, Rgba::hex(echo::colors(mode, tint).field)),
                    (keys, key_face),
                    (desktop, merlin98::colors(mode, tint).field),
                    (signal, signal.surface),
                ] {
                    assert!(contrast_ratio(Rgba::hex(page.text), field) >= 4.5, "{tint:?} {page:?}");
                    assert!(contrast_ratio(Rgba::hex(page.placeholder), field) >= 4.5, "{tint:?} {page:?}");
                    assert!(contrast_ratio(Rgba::hex(page.caret), field) >= 3., "{tint:?} {page:?}");
                    assert!(contrast_ratio(Rgba::hex(page.secondary), page.surface) >= 4.5, "{tint:?} {page:?}");
                }
            }
        }
    }

    #[test]
    fn suggestions_stay_readable_on_both_ends_of_each_gradient() {
        for tint in tints() {
            for mode in [Mode::Light, Mode::Dark] {
                let echo = echo::colors(mode, tint);
                let keys = keycap::colors(mode, tint);
                let signal = signal::colors(mode, tint);
                let check = |background, colors: &[Rgba]| {
                    for &ink in colors {
                        assert!(contrast_ratio(ink, background) >= 4.5, "{tint:?}: {ink:?} on {background:?}");
                    }
                };
                check(Rgba::hex(echo.field), &[echo.text, echo.detail]);
                check(signal.page.surface, &[signal.text, signal.detail, Rgba::hex(signal.page.caret)]);
                for end in 0..2 {
                    check(Rgba::hex(echo.highlight[end]), &[echo.active, echo.accent]);
                    check(Rgba::hex(keys.tray[end]), &[keys.text, keys.detail, keys.active]);
                    check(Rgba::hex(keys.face[end]), &[keys.digit]);
                }
            }
        }
    }

    #[test]
    fn each_space_has_a_page_of_its_own() {
        let spaces = tints();
        for mode in [Mode::Light, Mode::Dark] {
            let pages = |tint| {
                [
                    echo::colors(mode, tint).page,
                    keycap::colors(mode, tint).page,
                    retro(mode, tint),
                    signal::colors(mode, tint).page,
                ]
            };
            for (n, &one) in spaces[..9].iter().enumerate() {
                for &other in &spaces[n + 1..9] {
                    for (a, b) in pages(one).into_iter().zip(pages(other)) {
                        assert_ne!(a.surface, b.surface);
                        // Merlin 98's caret is plain black or white.
                        assert!(a.caret != b.caret || [0, 0xffffff].contains(&a.caret) || mode.is_dark());
                    }
                }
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

/// Suggestion layout.
pub mod results {
    use crate::tokens::shadow::Shadow;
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
    pub const KEY_SHADOW: Shadow = Shadow { offset_y: 3., radius: 1., opacity: 1. };
    pub const KEY_WIDTH: f32 = 26.;
    pub const KEY_RADIUS: f32 = 6.;
    pub const KEY_SIZE: f32 = 15.5;
    pub const KEY_GAP: f32 = 14.;

    pub const RETRO_STEP: f32 = 38.;
    pub const RETRO_COMPACT: f32 = 35.;

    pub const LED_PITCH: f32 = 6.;
    pub const LED_SIZE: f32 = 2.8;
}

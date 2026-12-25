//! A window's resolved look (`theme.tsx`): its appearance turned into
//! colour roles, with motion reduced when Merlin or macOS asks for it.

use merlin_protocol::Appearance;
use merlin_protocol::vocabulary::{AppearanceAccent as Accent, AppearanceMode};

use crate::chrome::{GlassLook, classic_look};
use crate::color::Rgba;
use crate::palette::{Mode, Palette, Role, palette};

/// What a window draws with.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub colors: Palette,
    pub mode: Mode,
    pub accent: Accent,
    pub reduce_motion: bool,
    /// Settings › Appearance › Interface style.
    pub glass: GlassLook,
}

impl Theme {
    /// "system" follows macOS (`system_dark`). Motion is reduced when either
    /// Merlin's setting or macOS's asks for it.
    pub fn resolve(appearance: &Appearance, system_dark: bool, system_reduce_motion: bool, glass: GlassLook) -> Self {
        let mode = match appearance.mode {
            AppearanceMode::System if system_dark => Mode::Dark,
            AppearanceMode::System | AppearanceMode::Light => Mode::Light,
            AppearanceMode::Dark => Mode::Dark,
        };
        Self {
            colors: palette(mode, appearance.accent).clone(),
            mode,
            accent: appearance.accent,
            reduce_motion: appearance.reduce_motion || system_reduce_motion,
            glass,
        }
    }

    pub const fn dark(&self) -> bool {
        self.mode.is_dark()
    }

    /// The theme with some roles patched, such as a toolbar in the site's colour.
    pub fn with_roles(&self, roles: &[(Role, Rgba)]) -> Self {
        let mut theme = self.clone();
        for (role, color) in roles {
            theme.colors.set(*role, *color);
        }
        theme
    }

    /// Settings' own palette over the theme (`settingsPalette`, applied
    /// with `PaletteScope`), in the theme's mode.
    pub fn settings(&self) -> Self {
        macro_rules! roles {
            ($m:ident) => {{
                use crate::tokens::settings_palette::$m as p;
                [
                    (Role::SurfaceSheet, p::SURFACE_SHEET),
                    (Role::SurfaceSheetNav, p::SURFACE_SHEET_NAV),
                    (Role::SurfaceCard, p::SURFACE_CARD),
                    (Role::TextPrimary, p::TEXT_PRIMARY),
                    (Role::TabText, p::TAB_TEXT),
                    (Role::TextSecondary, p::TEXT_SECONDARY),
                    (Role::TextTertiary, p::TEXT_TERTIARY),
                    (Role::GroupLabel, p::GROUP_LABEL),
                    (Role::IconPrimary, p::ICON_PRIMARY),
                    (Role::IconSecondary, p::ICON_SECONDARY),
                    (Role::IconDisabled, p::ICON_DISABLED),
                    (Role::FillControl, p::FILL_CONTROL),
                    (Role::FillSelectedStrong, p::FILL_SELECTED_STRONG),
                    (Role::FillTrack, p::FILL_TRACK),
                    (Role::FillThumb, p::FILL_THUMB),
                    (Role::FillField, p::FILL_FIELD),
                    (Role::FillFieldFocus, p::FILL_FIELD_FOCUS),
                    (Role::FillSelected, p::FILL_SELECTED),
                    (Role::BorderSubtle, p::BORDER_SUBTLE),
                    (Role::SurfaceBorder, p::SURFACE_BORDER),
                    (Role::BorderDefault, p::BORDER_DEFAULT),
                    (Role::RoundFill, p::ROUND_FILL),
                    (Role::FocusRing, p::FOCUS_RING),
                    (Role::Accent, p::ACCENT),
                ]
            }};
        }
        if self.dark() {
            let mut roles = roles!(dark).to_vec();
            roles.push((Role::FillHover, crate::tokens::settings_palette::dark::FILL_HOVER));
            self.with_roles(&roles)
        } else {
            self.with_roles(&roles!(light))
        }
    }

    /// The theme with another accent: a space's highlights go with its colour.
    pub fn with_accent(&self, accent: Accent) -> Self {
        Self { colors: palette(self.mode, accent).clone(), accent, ..self.clone() }
    }

    /// The theme with another glass look, such as Settings' preview of Glass.
    pub fn with_glass(&self, glass: GlassLook) -> Self {
        Self { glass, ..self.clone() }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::resolve(
            &Appearance { mode: AppearanceMode::System, accent: Accent::Ocean, reduce_motion: false },
            false,
            false,
            classic_look(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_follows_macos_and_either_side_can_reduce_motion() {
        let appearance = Appearance { mode: AppearanceMode::System, accent: Accent::Fern, reduce_motion: false };
        let dark = Theme::resolve(&appearance, true, false, classic_look());
        assert!(dark.dark());
        assert!(!Theme::resolve(&appearance, false, false, classic_look()).dark());
        assert!(Theme::resolve(&appearance, false, true, classic_look()).reduce_motion);
        let forced = Appearance { mode: AppearanceMode::Light, reduce_motion: true, ..appearance };
        let light = Theme::resolve(&forced, true, false, classic_look());
        assert!(!light.dark() && light.reduce_motion);
        let patched = light.with_roles(&[(Role::TextPrimary, Rgba::WHITE)]);
        assert_eq!(patched.colors.text_primary, Rgba::WHITE);
        assert_eq!(patched.colors.accent, light.colors.accent);
    }
}

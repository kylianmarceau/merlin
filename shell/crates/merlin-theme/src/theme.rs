//! A window's resolved look (`theme.tsx`): its appearance turned into
//! colour roles, with motion reduced when Merlin or macOS asks for it.

use merlin_protocol::vocabulary::{AppearanceAccent as Accent, AppearanceMode};
use merlin_protocol::Appearance;

use crate::chrome::{classic_look, GlassLook};
use crate::color::Rgba;
use crate::palette::{palette, Mode, Palette, Role};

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

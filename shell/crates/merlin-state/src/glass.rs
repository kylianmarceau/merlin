//! The glass look every window draws with (`state/glass.ts`), from
//! Settings › Appearance › Interface style. Liquid Glass needs macOS 26; on
//! 14 and 15 panels are always Classic (`on` false), but the stored style
//! still decides `translucent`: the window keeps the sidebar vibrancy those
//! versions have.

use crate::prefs::{InterfaceStyle, ShellPrefs};

/// `GlassChoice`.
#[derive(Clone, Debug, PartialEq)]
pub struct GlassChoice {
    pub on: bool,
    pub translucent: bool,
    pub tint: f64,
    pub transparency: f64,
    pub blur: f64,
    pub workspace_color: Option<String>,
}

/// The look for a window; `space_color` is its space's own colour, if any.
pub fn glass_look(prefs: &ShellPrefs, liquid_glass: bool, space_color: Option<&str>) -> GlassChoice {
    let glass = prefs.interface_style == InterfaceStyle::Glass;
    let workspace = prefs.workspace_theme.as_ref().and_then(|t| t.stops.first().cloned());
    GlassChoice {
        on: liquid_glass && glass,
        translucent: glass,
        tint: if prefs.glass_tint_with_theme { prefs.glass_tint_amount } else { 0.0 },
        transparency: prefs.glass_transparency,
        blur: prefs.glass_blur,
        workspace_color: space_color.map(Into::into).or(workspace),
    }
}

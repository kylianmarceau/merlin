//! The theme every window draws with: Merlin's appearance from the latest
//! snapshot and the glass from Settings › Appearance, resolved against
//! macOS's dark mode and its accessibility display options, and redrawn
//! when any of them changes.

use gpui::{App, Global, WindowAppearance};
use merlin_macos::root::Appearance as RootAppearance;
use merlin_macos::system::{self, DisplayOptions};
use merlin_protocol::Appearance;
use merlin_protocol::vocabulary::AppearanceMode;
use merlin_state::ShellPrefs;
use merlin_theme::Theme;
use merlin_theme::chrome::GlassLook;
use merlin_theme::color::Rgba;

use crate::prefs::Prefs;

#[derive(Default)]
struct Look {
    appearance: Option<Appearance>,
    options: DisplayOptions,
}

impl Global for Look {}

/// Reads macOS's settings and follows their changes. Call once, when GPUI
/// starts.
pub fn install(cx: &mut App) {
    cx.set_global(Look { appearance: None, options: system::display_options() });
    system::on_display_options_changed(|options| {
        crate::gpui_app::later(move |cx| {
            cx.global_mut::<Look>().options = options;
            refresh(cx);
        });
    });
    cx.observe_global::<Prefs>(refresh).detach();
    refresh(cx);
}

/// Accessibility settings override the material without changing the saved style.
fn glass_for(prefs: &ShellPrefs, options: DisplayOptions) -> GlassLook {
    let choice = merlin_state::glass::glass_look(prefs, system::liquid_glass(), None);
    let allowed = !options.increase_contrast && !options.reduce_transparency;
    GlassLook {
        on: allowed && choice.on,
        translucent: allowed && choice.translucent,
        tint: choice.tint,
        workspace_color: choice.workspace_color.as_deref().and_then(Rgba::parse),
    }
}

/// Merlin's appearance, from a snapshot.
pub fn set_appearance(appearance: Appearance, cx: &mut App) {
    let look = cx.global_mut::<Look>();
    if look.appearance == Some(appearance) {
        return;
    }
    look.appearance = Some(appearance);
    refresh(cx);
}

/// macOS switched between light and dark.
pub fn system_appearance_changed(cx: &mut App) {
    // The default app icon can be light or dark with the screen.
    crate::app_icon::restore();
    refresh(cx);
}

/// The theme for `appearance` under these system settings.
fn resolve(appearance: Option<Appearance>, system_dark: bool, options: DisplayOptions, glass: GlassLook) -> Theme {
    let fallback = Theme::default();
    let appearance =
        appearance.unwrap_or(Appearance { mode: AppearanceMode::System, accent: fallback.accent, reduce_motion: false });
    Theme::resolve(&appearance, system_dark, options.reduce_motion, glass)
}

fn refresh(cx: &mut App) {
    let Some(look) = cx.try_global::<Look>() else { return };
    let system_dark = matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
    let glass = glass_for(&crate::prefs::get(cx), look.options);
    let theme = resolve(look.appearance, system_dark, look.options, glass);
    let root = match look.appearance.map(|a| a.mode) {
        Some(AppearanceMode::Light) => RootAppearance::Light,
        Some(AppearanceMode::Dark) => RootAppearance::Dark,
        _ => RootAppearance::System,
    };
    crate::host::set_root_appearance(root);
    if *merlin_ui::style::theme(cx) != theme {
        merlin_ui::style::set_theme(theme, cx);
    }
}

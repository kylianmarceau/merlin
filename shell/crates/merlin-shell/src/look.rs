//! The theme every window draws with: Merlin's appearance from the latest
//! snapshot, resolved against macOS's dark mode and its accessibility
//! display options, and redrawn when any of them changes.

use gpui::{App, Global, WindowAppearance};
use merlin_macos::root::Appearance as RootAppearance;
use merlin_macos::system::{self, DisplayOptions};
use merlin_protocol::Appearance;
use merlin_protocol::vocabulary::AppearanceMode;
use merlin_theme::Theme;
use merlin_theme::chrome::classic_look;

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
    refresh(cx);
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
    refresh(cx);
}

/// The theme for `appearance` under these system settings.
fn resolve(appearance: Option<Appearance>, system_dark: bool, options: DisplayOptions) -> Theme {
    let fallback = Theme::default();
    let appearance =
        appearance.unwrap_or(Appearance { mode: AppearanceMode::System, accent: fallback.accent, reduce_motion: false });
    // Glass follows Settings › Appearance once settings reach the shell;
    // until then windows are Classic, which is also what Reduce
    // Transparency asks for.
    Theme::resolve(&appearance, system_dark, options.reduce_motion, classic_look())
}

fn refresh(cx: &mut App) {
    let Some(look) = cx.try_global::<Look>() else { return };
    let system_dark = matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
    let theme = resolve(look.appearance, system_dark, look.options);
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


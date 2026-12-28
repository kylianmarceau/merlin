//! The app icon chosen in Settings › Appearance (`AppIcons.swift`): shown
//! in the Dock at launch and when it changes. The bundle is never changed,
//! so its signature stays intact.
//!
//! Adapted in part from Ardia's AppIcons.
//! Copyright 2026 Mantra Patel. Licensed under Apache-2.0 (see NOTICE).

use merlin_macos::{defaults, services};
use merlin_state::app_icons::{KEY, file_name, restyles_icons, shown, validated};

/// The saved choice.
pub fn current() -> &'static str {
    validated(defaults::read(KEY).as_deref())
}

/// The bundled picture of icon `id`.
pub fn picture(id: &str) -> Option<String> {
    services::resource_path(&file_name(id), "png")
}

/// Shows the saved icon; at launch.
pub fn restore() {
    apply(current());
}

/// Chooses icon `id`, saved even for the default so the Dock plug-in can
/// tell "default" from "couldn't read Merlin's preferences".
pub fn set(id: &str) {
    let id = validated(Some(id));
    defaults::write(KEY, Some(id));
    apply(id);
    services::announce_app_icon(id);
}

/// Even the default is drawn from its picture: given none, the Dock shows
/// the icon macOS cached for the bundle, which can be an older Merlin's.
fn apply(id: &str) {
    let style = services::icon_style();
    let style = style.as_deref();
    let path = if restyles_icons(style) { None } else { picture(shown(id, style, services::dark_mode())) };
    services::set_dock_icon(path.as_deref());
}

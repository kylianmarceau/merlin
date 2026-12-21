//! The app icon chosen in Settings › Appearance (`AppIcons.swift`): shown
//! in the Dock at launch and when it changes. The bundle is never changed,
//! so its signature stays intact.
//!
//! Adapted in part from Ardia's AppIcons.
//! Copyright 2026 Mantra Patel. Licensed under Apache-2.0 (see NOTICE).

use std::sync::Once;

use merlin_macos::{defaults, services};
use merlin_state::app_icons::{KEY, file_name, restyles_icons, validated};

/// The saved choice.
pub fn current() -> &'static str {
    validated(defaults::read(KEY).as_deref())
}

/// The bundled picture of icon `id`.
pub fn picture(id: &str) -> Option<String> {
    services::resource_path(&file_name(id), "png")
}

static RESTORE: Once = Once::new();

/// Keep the synchronous path available for comparing first-window latency.
pub fn at_launch() {
    if std::env::var("MERLIN_DEFER_DOCK_ICON").as_deref() != Ok("1") {
        RESTORE.call_once(restore);
    }
}

/// The Dock update can wait for the first window. Queue it on the main
/// thread outside the frame callback, just once even on multiwindow restore.
pub fn after_appearance(cx: &mut gpui::App) {
    RESTORE.call_once(|| {
        cx.spawn(async |_| restore()).detach();
    });
}

fn restore() {
    crate::trace::mark("dock-icon-start");
    apply(current());
    crate::trace::mark("dock-icon-set");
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
    let path = if restyles_icons(services::icon_style().as_deref()) { None } else { picture(id) };
    services::set_dock_icon(path.as_deref());
}

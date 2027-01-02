//! The platform pieces the interface asks for, from `merlin-macos`.

use gpui::App;
use merlin_macos::menus;
use merlin_macos::symbols::{SymbolWeight, render_symbol};
use merlin_macos::system::{Haptic, haptic};
use merlin_state::PreferenceStore;
use merlin_ui::icon::{IconWeight, SymbolPixels, SymbolRequest};
use merlin_ui::menu::{MenuDone, MenuItem};

/// Draws an SF Symbol for `merlin-ui`'s icons.
pub fn draw_symbol(request: &SymbolRequest<'_>) -> Option<SymbolPixels> {
    let weight = match request.weight {
        IconWeight::Regular => SymbolWeight::Regular,
        IconWeight::Medium => SymbolWeight::Medium,
        IconWeight::Semibold => SymbolWeight::Semibold,
        IconWeight::Bold => SymbolWeight::Bold,
    };
    let [r, g, b, a] = request.color.unit();
    let bitmap = render_symbol(
        request.name,
        f64::from(request.points),
        weight,
        [f64::from(r), f64::from(g), f64::from(b), f64::from(a)],
        f64::from(request.scale),
    )?;
    Some(SymbolPixels { width: bitmap.width, height: bitmap.height, bgra: bitmap.bgra })
}

/// The trackpad's tick, for `merlin-ui`'s controls.
pub fn tick_trackpad() {
    haptic(Haptic::Alignment);
}

/// The shell's preferences, in user defaults.
#[derive(Clone, Copy, Debug, Default)]
pub struct UserDefaults;

impl PreferenceStore for UserDefaults {
    fn read(&self, key: &str) -> Option<String> {
        merlin_macos::defaults::read(key)
    }

    fn write(&self, key: &str, value: Option<&str>) {
        merlin_macos::defaults::write(key, value);
    }
}

fn native_item(item: MenuItem) -> menus::MenuItem {
    match item {
        MenuItem::Action { id, title, enabled, checked, destructive, symbol } => menus::MenuItem::Action {
            id: id.to_string(),
            title: title.to_string(),
            enabled,
            checked,
            destructive,
            symbol: symbol.map(|s| s.to_string()),
        },
        MenuItem::Submenu { title, children, enabled, symbol } => menus::MenuItem::Submenu {
            title: title.to_string(),
            children: children.into_iter().map(native_item).collect(),
            enabled,
            symbol: symbol.map(|s| s.to_string()),
        },
        MenuItem::Separator => menus::MenuItem::Separator,
    }
}

/// Shows a native menu for `merlin-ui`. AppKit's menu tracking runs its
/// own loop, so the menu opens from a task on the main queue, outside
/// GPUI's event handling; the choice arrives on the turn after it closes,
/// once AppKit has sent the chosen item's action.
pub fn show_menu(items: Vec<MenuItem>, done: MenuDone, cx: &mut App) {
    let items: Vec<_> = items.into_iter().map(native_item).collect();
    cx.foreground_executor()
        .spawn(async move {
            menus::pop_up(&items);
            crate::gpui_app::later(move |cx| done(menus::take_choice().map(Into::into), cx));
        })
        .detach();
}

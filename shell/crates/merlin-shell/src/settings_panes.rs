//! Settings' larger sections: General, Appearance and the config file.
//! Each is ported in its own step; until then the section is empty.

use gpui::{AnyElement, App, Entity, Window};
use merlin_ui::field::TextField;

use crate::settings::Pane;

pub fn general(_pane: &Pane, _window: &mut Window, _cx: &mut App) -> Vec<AnyElement> {
    Vec::new()
}

pub fn appearance(_pane: &Pane, _window: &mut Window, _cx: &mut App) -> Vec<AnyElement> {
    Vec::new()
}

pub fn config(_pane: &Pane, _field: &Entity<TextField>, _window: &mut Window, _cx: &mut App) -> Vec<AnyElement> {
    Vec::new()
}

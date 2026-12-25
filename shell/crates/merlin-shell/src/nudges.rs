//! A shortcut moves its button too, so what it did shows: ⌘[ and ⌘] send
//! the arrows off as a click does, ⌘R turns Reload and ⌘T spins the plus.

use std::time::Instant;

use gpui::{App, Context};
pub use merlin_ui::nudges::{Nudged, Nudges};

use crate::model::WindowModel;

impl WindowModel {
    /// The button moves now: it was clicked, or its shortcut is Merlin's own.
    pub fn nudge(&mut self, button: Nudged, cx: &mut Context<Self>) {
        self.nudges.go(button);
        cx.notify();
    }

    /// Its shortcut was pressed. The button moves if the tab does.
    pub fn nudge_awaited(&mut self, button: Nudged) {
        let Some(tab) = self.active_tab().filter(|tab| !tab.loading).cloned() else { return };
        let can = match button {
            Nudged::Back => tab.can_go_back,
            Nudged::Forward => tab.can_go_forward,
            Nudged::Reload | Nudged::NewTab => true,
        };
        if can {
            self.nudges.wait(button, &tab, Instant::now());
        }
    }

    /// How often `button` has gone, as the window draws.
    pub fn nudged(&mut self, button: Nudged, _: &App) -> u64 {
        let tab = self.active_tab().cloned();
        self.nudges.follow(tab.as_deref(), Instant::now());
        self.nudges.count(button)
    }
}

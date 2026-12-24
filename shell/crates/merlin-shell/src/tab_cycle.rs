//! Control-Tab uses a window's existing tab list. Only a committed
//! selection activates a tab, so rapid presses advance even if
//! the last activated tab's snapshot is still in the event queue.

use gpui::Context;
use merlin_protocol::vocabulary::PaletteKey;
use merlin_protocol::{Answer, Call, TabSwitcher};
use merlin_state::tab_cycle::TabCycle;
use merlin_state::tab_drag::record_activation;
use merlin_theme::motion::duration;

use crate::model::WindowModel;
use crate::prefs;

impl WindowModel {
    /// Control-T also means transpose in an editor. Focus can enter a page
    /// field before its Insert-mode notification reaches GPUI. Check the
    /// live mode only when starting the letter shortcut, never while cycling.
    pub fn can_start_control_t(&self) -> bool {
        matches!(self.engine().call(&Call::ModalCanStartControlT {}), Ok(Answer::CanStartControlT(true)))
    }

    /// An old search or command field shouldn't cover the destination.
    /// Wait for a committed choice so that Escape preserves the field.
    pub fn dismiss_for_tab_change(&mut self, cx: &mut Context<Self>) {
        if self.snapshot().and_then(|s| s.modal.palette.as_ref()).is_some_and(|p| p.visible) {
            self.run(Call::ModalPaletteKey { key: PaletteKey::Cancel }, cx);
        }
        if self.state().panel.is_some() {
            self.close_panel(cx);
        }
    }

    fn switch_to(&mut self, id: String, cx: &mut Context<Self>) {
        self.dismiss_for_tab_change(cx);
        if self.activate_tab(id.clone(), cx) {
            record_activation(&mut self.store_mut().state.recent_tabs, &id);
        }
        cx.notify();
    }

    /// The local keyboard preview, or the engine's own switcher if
    /// Chromium started one (e.g. from a menu).
    pub fn tab_switcher(&self) -> Option<&TabSwitcher> {
        self.switcher(TabCycle::preview)
    }

    /// The switcher as drawn: a quick press switches before it comes up.
    pub fn shown_switcher(&self) -> Option<&TabSwitcher> {
        self.switcher(TabCycle::shown)
    }

    fn switcher(&self, local: fn(&TabCycle) -> Option<&TabSwitcher>) -> Option<&TabSwitcher> {
        let state = self.state();
        let snapshot = self.snapshot()?;
        if merlin_state::surfaces::overlays(snapshot, state.panel, state.popover, state.revealed_prompt_id.as_deref())
            .prompt
            .is_some()
        {
            return None;
        }
        state.tab_cycle.as_ref().and_then(local).or_else(|| snapshot.switcher())
    }

    pub fn tab_cycle_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let state = &mut self.store_mut().state;
        if state.tab_cycle.is_none() {
            let Some(snapshot) = &state.engine_snapshot else { return };
            state.tab_cycle =
                TabCycle::begin(snapshot, &state.recent_tabs, prefs::recent_tabs_first(cx), prefs::get(cx).ctrl_tab_mode);
        }
        let Some(cycle) = &mut state.tab_cycle else { return };
        let activate = cycle.step(forward);
        let waiting = cycle.preview().is_some() && cycle.shown().is_none();
        self.switcher_hold = waiting.then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(duration::SWITCHER_HOLD).await;
                let _ = this.update(cx, |this, cx| {
                    if let Some(cycle) = &mut this.store_mut().state.tab_cycle {
                        cycle.show();
                        cx.notify();
                    }
                });
            })
        });
        self.close_hover_card(cx);
        if let Some(id) = activate {
            self.switch_to(id, cx);
        } else {
            cx.notify();
        }
    }

    pub fn tab_cycle_tab_up(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.store_mut().state.tab_cycle.as_mut().and_then(TabCycle::tab_up) {
            self.switch_to(id, cx);
        }
    }

    pub fn tab_cycle_end(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.store_mut().state.tab_cycle.take().and_then(TabCycle::end) {
            self.switch_to(id, cx);
        }
    }

    pub fn tab_cycle_commit(&mut self, cx: &mut Context<Self>) {
        if let Some(cards) = self.tab_switcher() {
            self.tab_cycle_choose(cards.selected as usize, cx);
        }
    }

    pub fn tab_cycle_choose(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(id) = self.tab_switcher().and_then(|cards| cards.tabs.get(index)).cloned() else { return };
        if self.store_mut().state.tab_cycle.take().is_some() {
            self.switch_to(id, cx);
        } else {
            self.run(Call::SwitcherChoose { index: index as i64 }, cx);
        }
    }

    pub fn tab_cycle_cancel(&mut self, cx: &mut Context<Self>) {
        if self.store_mut().state.tab_cycle.take().is_some() {
            cx.notify();
        } else if self.tab_switcher().is_some() {
            self.run(Call::SwitcherCancel {}, cx);
        }
    }
}

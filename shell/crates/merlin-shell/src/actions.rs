//! What a window's views can ask for (`state/actions.ts`), as
//! [`WindowModel`] methods. Views never hold the engine; failures become
//! notices.

#![allow(dead_code, reason = "the window's views call the rest as phase 3 ports them")]

use gpui::{Context, WeakEntity};
use merlin_protocol::{Answer, Call};
use merlin_state::format::page_label;
use merlin_state::store::{Panel, PopoverName};
use merlin_ui::menu::{MenuItem, show_menu};

use crate::model::WindowModel;
use crate::prefs;

/// How soon after an outside press closes a popover its own button is
/// ignored, in ms.
const REOPEN_GUARD_MS: u64 = 400;

/// Which way history goes from the current page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Back,
    Forward,
}

impl WindowModel {
    fn active_id(&self) -> Option<String> {
        self.active_tab().map(|tab| tab.id.clone())
    }

    // Tabs.

    pub fn new_tab(&mut self, url: Option<String>, cx: &mut Context<Self>) -> bool {
        self.run(Call::TabsCreate { url, opener: None, peek: None }, cx)
    }

    /// The New Tab buttons: a pop-up over the page when Settings asks for
    /// one, otherwise a blank tab.
    pub fn open_new_tab(&mut self, cx: &mut Context<Self>) {
        let has_tabs = self.snapshot().is_some_and(|s| !s.tabs.is_empty());
        if prefs::get(cx).new_tab_popup && has_tabs {
            self.update_state(cx, |state| {
                state.panel = Some(Panel::NewTab);
                state.popover = None;
                state.address_focus += 1;
            });
        } else {
            self.new_tab(None, cx);
        }
    }

    pub fn activate_tab(&mut self, tab_id: String, cx: &mut Context<Self>) -> bool {
        self.run(Call::TabsActivate { tab_id }, cx)
    }

    pub fn close_tab(&mut self, tab_id: String, cx: &mut Context<Self>) -> bool {
        self.run(Call::TabsClose { tab_id }, cx)
    }

    pub fn mute_tab(&mut self, tab_id: String, muted: bool, cx: &mut Context<Self>) -> bool {
        self.run(Call::TabsMute { tab_id, muted }, cx)
    }

    /// Folds a group's tabs away, or shows them again.
    pub fn pin_tab(&mut self, tab_id: String, pinned: bool, cx: &mut Context<Self>) -> bool {
        self.run(Call::TabsPin { tab_id, pinned }, cx)
    }

    /// The star: saves the tab's page into the Bookmarks Bar folder, or
    /// removes it when it is already bookmarked.
    pub fn bookmark_tab(&mut self, tab_id: String, cx: &mut Context<Self>) -> bool {
        self.run(Call::TabsBookmark { tab_id, bookmarked: None }, cx)
    }

    pub fn split_tab(&mut self, tab_id: String, cx: &mut Context<Self>) -> bool {
        self.run(Call::TabsSplit { tab_id, side: merlin_protocol::vocabulary::SplitSide::Right, beside: None }, cx)
    }

    pub fn toggle_group(&mut self, group_id: String, cx: &mut Context<Self>) -> bool {
        let Some(collapsed) =
            self.snapshot().and_then(|s| s.groups.as_ref()?.iter().find(|g| g.id == group_id).map(|g| g.collapsed))
        else {
            return false;
        };
        self.run(Call::GroupsUpdate { group_id, title: None, color: None, collapsed: Some(!collapsed) }, cx)
    }

    // The active page.

    pub fn back(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(tab_id) = self.active_id() else { return false };
        if crate::webkit::run_page_command(&tab_id, "back", cx) {
            return true;
        }
        self.run(Call::NavigationBack { tab_id }, cx)
    }

    pub fn forward(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(tab_id) = self.active_id() else { return false };
        if crate::webkit::run_page_command(&tab_id, "forward", cx) {
            return true;
        }
        self.run(Call::NavigationForward { tab_id }, cx)
    }

    pub fn reload_tab(&mut self, tab_id: String, cx: &mut Context<Self>) -> bool {
        if crate::webkit::run_page_command(&tab_id, "reload", cx) {
            return true;
        }
        self.run(Call::NavigationReload { tab_id }, cx)
    }

    pub fn reload_or_stop(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(tab) = self.active_tab().cloned() else { return false };
        let tab_id = tab.id.clone();
        if crate::webkit::run_page_command(&tab_id, if tab.loading { "stop" } else { "reload" }, cx) {
            return true;
        }
        self.run(if tab.loading { Call::NavigationStop { tab_id } } else { Call::NavigationReload { tab_id } }, cx)
    }

    /// Back or Forward held, or right-clicked: the pages that way, nearest
    /// first, as a native menu, as in Safari and Dia. Choosing one goes
    /// there. A WebKit tab's history is WebKit's own; it has no list here.
    pub fn history_menu(&mut self, direction: Direction, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab().cloned() else { return };
        if tab.engine.is_some() {
            return;
        }
        let history = match self.engine().call(&Call::NavigationHistory { tab_id: tab.id.clone() }) {
            Ok(Answer::NavigationHistory(history)) => history,
            Ok(_) => return,
            Err(error) => return self.fail(error.0, cx),
        };
        let mut entries: Vec<_> = history
            .entries
            .iter()
            .filter(|e| if direction == Direction::Back { e.index < history.current } else { e.index > history.current })
            .collect();
        if direction == Direction::Back {
            entries.reverse();
        }
        if entries.is_empty() {
            return;
        }
        let items = entries
            .iter()
            .take(20)
            .map(|e| MenuItem::action((e.index as i64).to_string(), page_label(Some(&e.title), Some(&e.url))))
            .collect();
        let this: WeakEntity<Self> = cx.weak_entity();
        let tab_id = tab.id.clone();
        show_menu(
            items,
            move |choice, cx| {
                let Some(index) = choice.and_then(|c| c.parse::<i64>().ok()) else { return };
                let _ = this.update(cx, |model, cx| model.run(Call::NavigationGo { tab_id, index }, cx));
            },
            cx,
        );
    }

    /// A command line command (`:sidebar`, `:space next`).
    pub fn command(&mut self, text: impl Into<String>, cx: &mut Context<Self>) -> bool {
        self.run(Call::ModalCommand { text: text.into() }, cx)
    }

    // The hidden tabs peeking in from the window's edge.

    /// The pointer reached the edge, or came back to the peeking tabs.
    pub fn peek(&mut self, cx: &mut Context<Self>) {
        self.peek_close = None;
        let hidden = self.snapshot().is_some_and(|s| s.modal.sidebar_hidden == Some(true) && s.fullscreen != Some(true));
        if hidden && !self.state().peeking {
            self.update_state(cx, |state| state.peeking = true);
        }
    }

    /// The pointer left the peeking tabs: they slide away shortly, unless
    /// the address is being typed in.
    pub fn unpeek(&mut self, cx: &mut Context<Self>) {
        if self.peek_close.is_some() || !self.state().peeking {
            return;
        }
        self.peek_close = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(merlin_theme::motion::duration::PEEK_CLOSE).await;
            let _ = this.update(cx, |model, cx| {
                model.peek_close = None;
                if model.state().omnibox.is_none() && model.state().peeking {
                    model.update_state(cx, |state| state.peeking = false);
                }
            });
        }));
    }

    pub fn end_peek(&mut self, cx: &mut Context<Self>) {
        self.peek_close = None;
        if self.state().peeking {
            self.update_state(cx, |state| state.peeking = false);
        }
    }

    // Panels and popovers.

    pub fn open_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        self.update_state(cx, |state| {
            state.panel = Some(panel);
            state.popover = None;
            state.return_to_page = false;
        });
    }

    fn showing_popover(&self) -> Option<PopoverName> {
        self.state().popover.or_else(|| self.snapshot().and_then(|s| s.extension_popup.as_ref()).map(|_| PopoverName::Extensions))
    }

    pub fn toggle_popover(&mut self, popover: PopoverName, cx: &mut Context<Self>) {
        if self.showing_popover() == Some(popover) {
            return self.close_popover(cx);
        }
        // The press that closed this popover from outside also lands on its
        // button; it must not open it again.
        if self.last_closed.is_some_and(|(name, at)| name == popover && crate::recovery::now_ms() - at < REOPEN_GUARD_MS) {
            return;
        }
        self.update_state(cx, |state| state.popover = Some(popover));
    }

    pub fn close_popover(&mut self, cx: &mut Context<Self>) {
        if let Some(showing) = self.showing_popover() {
            self.last_closed = Some((showing, crate::recovery::now_ms()));
        }
        if self.snapshot().is_some_and(|s| s.extension_popup.is_some()) {
            self.run(Call::ExtensionsClosePopup {}, cx);
        }
        self.update_state(cx, |state| state.popover = None);
    }

    /// Escape in a text field outside an open popover closes the popover
    /// first. True when it closed one.
    pub fn escape_popover(&mut self, cx: &mut Context<Self>) -> bool {
        if self.showing_popover().is_none() {
            return false;
        }
        self.close_popover(cx);
        true
    }
}

/// Cap synchronous PNG reads. A successful lookup redraws the visible
/// rows, which put the next batch in line. Scrolling past hundreds of
/// tabs therefore never creates a backlog of off-screen work.
const ICONS_PER_FRAME: usize = 6;

#[derive(Default)]
pub(crate) struct VisibleIcons(Vec<(String, String)>);

impl VisibleIcons {
    /// True only when this window needs to schedule its first callback.
    fn request(&mut self, tab: &str, key: &str) -> bool {
        if self.0.len() >= ICONS_PER_FRAME || self.0.iter().any(|(_, k)| k == key) {
            return false;
        }
        self.0.push((tab.into(), key.into()));
        self.0.len() == 1
    }
}

pub(crate) fn tab_icon(
    model: &gpui::Entity<WindowModel>,
    tab: &std::sync::Arc<merlin_protocol::Tab>,
    cx: &gpui::App,
) -> merlin_ui::favicon::Favicon {
    let state = model.read(cx).state();
    let key = tab.favicon.as_deref().unwrap_or_default();
    let url = state.favicons.get(key);
    let icon = merlin_ui::favicon::Favicon::new(tab.clone(), url.cloned(), state.icon_tones.get(key).copied());
    if url.is_some() || !merlin_state::favicon::loads_from_chromium(key) {
        return icon;
    }
    let (model, tab, key) = (model.downgrade(), tab.id.clone(), key.to_owned());
    icon.on_visible(move |window, cx| {
        if model.update(cx, |m, _| m.visible_icons.request(&tab, &key)).unwrap_or(false) {
            let model = model.clone();
            window.on_next_frame(move |_, cx| {
                let _ = model.update(cx, |model, cx| {
                    for (id, key) in std::mem::take(&mut model.visible_icons.0) {
                        model.load_favicon(&id, &key, cx);
                    }
                });
            });
        }
    })
}

impl WindowModel {
    /// Asks Chromium for a tab's icon once, and learns whether it is all
    /// one dark or light colour.
    pub fn load_favicon(&mut self, tab_id: &str, key: &str, cx: &mut Context<Self>) {
        let state = self.state();
        if !merlin_state::favicon::loads_from_chromium(key)
            || state.favicons.contains_key(key)
            || !self.favicon_loads.insert(key.to_owned())
        {
            return;
        }
        let answer = self.engine().call(&Call::FaviconsGet { tab_id: tab_id.to_owned() });
        self.favicon_loads.remove(key);
        let Ok(Answer::Favicon(Some(icon))) = answer else { return };
        if icon.key != key {
            // The tab navigated between snapshot and lookup.
            return;
        }
        self.remember_favicon(&icon.key, &icon.url, cx);
        let (key, url) = (icon.key, icon.url);
        let tone = cx.background_executor().spawn({
            let url = url.clone();
            async move { merlin_ui::favicon::image_tone(&url) }
        });
        cx.spawn(async move |this, cx| {
            let Some(tone) = tone.await else { return };
            let _ = this.update(cx, |this, cx| {
                let state = this.state();
                if state.favicons.get(&key) == Some(&url) && state.icon_tones.get(&key) != Some(&tone) {
                    this.update_state(cx, |state| {
                        state.icon_tones.insert(key, tone);
                    });
                }
            });
        })
        .detach();
    }
}

impl WindowModel {
    /// A pinned tab goes back to the page it was pinned on.
    pub fn return_to_pinned_page(&mut self, tab_id: String, cx: &mut Context<Self>) -> bool {
        let Some(home) = self.state().pinned_homes.get(&tab_id).cloned() else { return false };
        if crate::webkit::navigate(self, &tab_id, Some(&home.url), cx) {
            return true;
        }
        self.run(Call::NavigationOpen { tab_id, text: home.url }, cx)
    }
}

#[cfg(test)]
mod icon_tests {
    use super::{ICONS_PER_FRAME, VisibleIcons};

    #[test]
    fn only_a_bounded_batch_of_unique_icons_wakes_the_window_once() {
        let mut batch = VisibleIcons::default();
        assert!(batch.request("1", "same"));
        assert!(!batch.request("2", "same"));
        for i in 0..500 {
            assert!(!batch.request("3", &i.to_string()));
        }
        assert_eq!(batch.0.len(), ICONS_PER_FRAME);
        assert_eq!(batch.0[1].1, "0");
        batch.0.clear();
        assert!(batch.request("3", "next"));
    }
}

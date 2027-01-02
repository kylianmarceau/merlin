//! What a window's views can ask for (`state/actions.ts`), as
//! [`WindowModel`] methods. Views never hold the engine; failures become
//! notices.

#![allow(dead_code, reason = "the window's views call the rest as phase 3 ports them")]

use gpui::{Context, WeakEntity};
use merlin_protocol::{Answer, Call};
use merlin_state::edge_tabs::{self, Edge};
use merlin_state::format::page_label;
use merlin_state::store::{Panel, PopoverName};
use merlin_ui::menu::{MenuItem, show_menu};

use crate::model::WindowModel;
use crate::prefs;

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
        self.run(Call::TabsCreate { url, opener: None, peek: None, background: None }, cx)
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
        if crate::webkit::run_tool(&tab_id, if muted { "mute" } else { "unmute" }, cx) {
            return true;
        }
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

    /// The pointer is on the peeking tabs, or came back to them.
    pub fn peek(&mut self, cx: &mut Context<Self>) {
        self.peek_close = None;
        let hidden = self.snapshot().is_some_and(|s| s.modal.sidebar_hidden == Some(true) && s.fullscreen != Some(true));
        if hidden && !self.state().peeking {
            self.update_state(cx, |state| state.peeking = true);
        }
    }

    /// The pointer is on the folded sidebar: its names come out if it stays.
    pub fn peek_soon(&mut self, cx: &mut Context<Self>) {
        if self.state().peeking {
            return self.peek(cx);
        }
        self.peek_open = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(merlin_theme::motion::duration::RAIL_OPEN).await;
            let _ = this.update(cx, |model, cx| {
                model.peek_open = None;
                model.peek(cx);
            });
        }));
    }

    /// The pointer reached the edge, or went just past it: the tabs come
    /// out, and leave again if it goes on without them.
    pub fn peek_from_edge(&mut self, cx: &mut Context<Self>) {
        if !self.edge_waits {
            self.peek(cx);
            self.unpeek(cx);
        }
    }

    /// The tabs were just hidden: a pointer that is on their edge already
    /// didn't come for them.
    pub(crate) fn tabs_went(&mut self) {
        let Some(host) = self.host else { return };
        let top = self.snapshot().is_some_and(|s| s.modal.tab_layout == Some(merlin_protocol::TabLayout::Top));
        let edge = if top { Edge::Top } else { Edge::Left };
        let Some(pointer) = merlin_macos::window_state::pointer(host) else { return };
        self.edge_waits = edge_tabs::on_edge(edge, pointer, self.state().window_size, f64::from(self.edge_band(top)));
    }

    /// How deep the edge that brings the tabs out is: thinner where the
    /// screen stops the pointer.
    pub fn edge_band(&self, top: bool) -> f32 {
        let (left, above) = self.state().screen_edges;
        let stops = if top { above } else { left };
        if stops { merlin_theme::tokens::geometry::EDGE_STRIP } else { merlin_theme::tokens::geometry::EDGE_STRIP_WIDE }
    }

    /// The pointer left the peeking tabs: they slide away shortly, once it
    /// isn't near them either and nothing opened from them is in use.
    pub fn unpeek(&mut self, cx: &mut Context<Self>) {
        self.peek_open = None;
        if self.peek_close.is_some() || !self.state().peeking {
            return;
        }
        self.peek_close = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(merlin_theme::motion::duration::PEEK_CLOSE).await;
                let left = this.update(cx, |model, cx| {
                    if model.state().peeking && (model.peek_in_use() || model.pointer_near_peek(cx)) {
                        return false;
                    }
                    model.peek_close = None;
                    if model.state().peeking {
                        // A tab's card leaves with its tab.
                        model.close_hover_card(cx);
                        model.update_state(cx, |state| state.peeking = false);
                    }
                    true
                });
                if left.unwrap_or(true) {
                    return;
                }
            }
        }));
    }

    /// Something opened from the peeking tabs, or a drag in them, isn't
    /// finished: they stay for it wherever the pointer goes.
    fn peek_in_use(&self) -> bool {
        let state = self.state();
        merlin_macos::menus::is_open()
            || self.resizing_sidebar
            || self.showing_popover().is_some()
            || self.cards.held()
            || state.omnibox.is_some()
            || state.open_folder.is_some()
            || state.group_dialog.is_some()
            || state.tab_drag.is_some()
            || self.strip_drags.drag.is_some()
            || self.row_drags.lifted.is_some()
            || self.tile_drags.moving.is_some()
    }

    fn pointer_near_peek(&self, cx: &gpui::App) -> bool {
        // The window can close while its tabs wait to slide away.
        let Some(pointer) = self.host.and_then(merlin_macos::window_state::pointer) else { return false };
        let window = self.state().window_size;
        let top = self.snapshot().is_some_and(|s| s.modal.tab_layout == Some(merlin_protocol::TabLayout::Top));
        let (edge, size) = if top {
            (Edge::Top, f64::from(merlin_theme::tokens::geometry::STRIP))
        } else {
            (Edge::Left, f64::from(crate::resize_edge::visible_width(window.0 as f32, crate::prefs::sidebar_width(cx))))
        };
        edge_tabs::holds(edge, pointer, window, size)
    }

    // Panels and popovers.

    pub fn open_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        self.update_state(cx, |state| {
            state.panel = Some(panel);
            state.popover = None;
            state.return_to_page = false;
        });
    }

    pub(crate) fn showing_popover(&self) -> Option<PopoverName> {
        self.state().popover.or_else(|| self.snapshot().and_then(|s| s.extension_popup.as_ref()).map(|_| PopoverName::Extensions))
    }

    pub fn toggle_popover(&mut self, popover: PopoverName, cx: &mut Context<Self>) {
        if self.showing_popover() == Some(popover) {
            return self.close_popover(cx);
        }
        self.update_state(cx, |state| state.popover = Some(popover));
    }

    pub fn close_popover(&mut self, cx: &mut Context<Self>) {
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

/// One batch per window. Its completion redraws the visible rows, which
/// request the next batch. Scrolling past hundreds of tabs never queues
/// a backlog of decodes for rows that have already scrolled away.
const ICONS_PER_FRAME: usize = 6;

#[derive(Default)]
pub(crate) struct VisibleIcons {
    requests: Vec<(String, String)>,
    decoding: bool,
}

impl VisibleIcons {
    /// True only when this window needs to schedule its first callback.
    fn request(&mut self, tab: &str, key: &str) -> bool {
        if self.decoding || self.requests.len() >= ICONS_PER_FRAME || self.requests.iter().any(|(_, k)| k == key) {
            return false;
        }
        self.requests.push((tab.into(), key.into()));
        self.requests.len() == 1
    }
}

pub(crate) fn tab_icon(
    model: &gpui::Entity<WindowModel>,
    tab: &std::sync::Arc<merlin_protocol::Tab>,
    cx: &gpui::App,
) -> merlin_ui::favicon::Favicon {
    let window_model = model.read(cx);
    let state = window_model.state();
    let key = tab.favicon.as_deref().unwrap_or_default();
    let cached = state.favicons.get(key);
    let icon = merlin_ui::favicon::Favicon::new(tab.clone(), cached);
    if cached.is_some() || window_model.visible_icons.decoding || !merlin_state::favicon::loads_from_chromium(key) {
        return icon;
    }
    let (model, tab, key) = (model.downgrade(), tab.id.clone(), key.to_owned());
    icon.on_visible(move |window, cx| {
        if model.update(cx, |m, _| m.visible_icons.request(&tab, &key)).unwrap_or(false) {
            let model = model.clone();
            window.on_next_frame(move |_, cx| {
                let _ = model.update(cx, WindowModel::load_visible_icons);
            });
        }
    })
}

impl WindowModel {
    fn load_visible_icons(&mut self, cx: &mut Context<Self>) {
        let icons: Vec<_> = std::mem::take(&mut self.visible_icons.requests)
            .into_iter()
            .filter_map(|(tab_id, key)| {
                if self.state().favicons.contains_key(&key) {
                    return None;
                }
                let Ok(Answer::Favicon(Some(icon))) = self.engine().call(&Call::FaviconsGet { tab_id }) else {
                    return None;
                };
                // Ignore a tab that navigated between the snapshot and lookup.
                (icon.key == key).then_some(icon)
            })
            .collect();
        if icons.is_empty() {
            return;
        }
        self.visible_icons.decoding = true;
        let decoded = cx.background_executor().spawn(async move {
            icons.into_iter().map(|icon| (icon.key, merlin_ui::favicon::PreparedIcon::from_url(&icon.url))).collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let icons = decoded.await;
            let _ = this.update(cx, |this, cx| {
                this.visible_icons.decoding = false;
                this.install_tab_icons(icons, cx);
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
        assert_eq!(batch.requests.len(), ICONS_PER_FRAME);
        assert_eq!(batch.requests[1].1, "0");
        batch.requests.clear();
        batch.decoding = true;
        assert!(!batch.request("3", "next"));
        assert!(batch.requests.is_empty());
        batch.decoding = false;
        assert!(batch.request("3", "next"));
    }
}

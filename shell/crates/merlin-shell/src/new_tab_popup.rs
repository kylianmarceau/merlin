//! A new tab as a pop-up (Settings › Appearance, `start/NewTabPopup.tsx`).
//! Command-T shows it straight over the current page: Chromium opens no
//! tab until there is somewhere to go. Before typing it offers the window's
//! other pages; while typing, Chromium's suggestions. With Settings ›
//! Appearance › ⌘L opening the command bar in the centre, the same pop-up
//! ("Address") starts with the page's address, selected, and goes
//! wherever is chosen in the current tab.

use std::sync::Arc;

use gpui::{AnyElement, App, Context, Entity, Focusable, Window, div, prelude::*};
use merlin_protocol::Tab;
use merlin_state::format::is_start_url;
use merlin_state::store::Panel;
use merlin_state::surfaces::overlays;
use merlin_theme::Role;
use merlin_theme::tokens::{geometry, space};
use merlin_ui::favicon::Favicon;
use merlin_ui::field::{FieldEvent, FieldKey};
use merlin_ui::overlay::{CenteredPopup, PopupRow, popup_field, popup_footer, popup_hint};
use merlin_ui::rows::selection_scroll;
use merlin_ui::style::{Radius, TextVariant, Tokens, Weight, pt, text, theme};

use crate::model::WindowModel;
use crate::search_field::SearchField;

pub struct NewTabPopup {
    pub search: SearchField,
    /// Open as "Address" (⌘L) rather than "New tab", and the address-focus
    /// count it was opened or last refocused for.
    open: Option<(bool, u64)>,
    /// The highlighted page before anything is typed.
    picked: Option<usize>,
}

impl std::fmt::Debug for NewTabPopup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewTabPopup").field("open", &self.open).field("picked", &self.picked).finish_non_exhaustive()
    }
}

/// The window's other pages it offers before anything is typed.
fn pages(model: &WindowModel) -> Vec<Arc<Tab>> {
    let Some(snapshot) = model.snapshot() else { return Vec::new() };
    snapshot
        .tabs
        .iter()
        .filter(|t| Some(&t.id) != snapshot.active_tab_id.as_ref() && !is_start_url(Some(&t.url)))
        .take(6)
        .cloned()
        .collect()
}

impl NewTabPopup {
    pub fn new(cx: &mut App) -> Self {
        Self { search: SearchField::new("Search or enter an address", cx), open: None, picked: None }
    }

    fn location(&self) -> bool {
        self.open.is_some_and(|(location, _)| location)
    }

    /// Suggestions show once something new is typed (for "Address", other
    /// than the page's own address).
    fn typing(&self) -> bool {
        self.search.typing() && (!self.location() || self.search.edited())
    }

    pub fn render<T>(&mut self, model: &Entity<WindowModel>, window: &mut Window, cx: &mut Context<T>) -> Option<AnyElement> {
        let (shown, focus, current) = {
            let model = model.read(cx);
            let state = model.state();
            let shown = model.snapshot().and_then(|snapshot| {
                let o = overlays(snapshot, state.panel, state.popover, state.revealed_prompt_id.as_deref());
                match o.panel {
                    Some(Panel::NewTab) if !o.palette => Some(false),
                    Some(Panel::Location) if !o.palette => Some(true),
                    _ => None,
                }
            });
            let current = model.active_tab().filter(|t| !is_start_url(Some(&t.url))).map(|t| t.url.clone());
            (shown, state.address_focus, current)
        };
        let Some(location) = shown else {
            if self.open.take().is_some() {
                self.search.reset(model, cx);
            }
            return None;
        };
        // Command-T again while it is open asks its field for the focus.
        if self.open != Some((location, focus)) {
            if self.open.map(|(l, _)| l) != Some(location) {
                let initial = if location { current.unwrap_or_default() } else { String::new() };
                self.search.start_with(initial, model, cx);
                // Return on an unchanged address keeps the current tab.
                self.picked = (!location).then_some(0);
            }
            self.open = Some((location, focus));
            let handle = self.search.field.focus_handle(cx);
            window.focus(&handle, cx);
        }
        let theme = theme(cx);
        let typing = self.typing();
        let (rows, selected) = if typing {
            let opener = model.clone();
            self.search.rows(
                "new-tab-row",
                model,
                move |index, _, cx| {
                    opener.update(cx, |model, cx| {
                        model.open_suggestion(index, !location, cx);
                        model.close_panel(cx);
                    });
                },
                window,
                cx,
            )
        } else {
            let pages = pages(model.read(cx));
            self.picked = self.picked.map(|index| index.min(pages.len().saturating_sub(1)));
            let rows = pages
                .iter()
                .enumerate()
                .map(|(index, tab)| {
                    let (url, tone) = {
                        let state = model.read(cx).state();
                        let key = tab.favicon.as_deref().unwrap_or_default();
                        (state.favicons.get(key).cloned(), state.icon_tones.get(key).copied())
                    };
                    let (model, id) = (model.clone(), tab.id.clone());
                    let title = if tab.title.is_empty() { tab.url.clone() } else { tab.title.clone() };
                    PopupRow::new(
                        gpui::ElementId::Name(format!("new-tab-page-{}", tab.id).into()),
                        title,
                        self.picked == Some(index),
                        move |_, _, cx| {
                            model.update(cx, |model, cx| {
                                model.stop_suggesting(cx);
                                model.close_panel(cx);
                                model.activate_tab(id.clone(), cx);
                            });
                        },
                    )
                    .detail("Switch to tab")
                    .leading(Favicon::new(tab.clone(), url, tone))
                    .into_any_element()
                })
                .collect();
            (rows, self.picked)
        };
        let list = selection_scroll("new-tab-selection", selected, window, cx);
        let move_hint = (!rows.is_empty()).then(|| popup_hint("↑↓", "Move".into(), &theme).into_any_element());
        let badge =
            div().px(pt(space::XS + space::HAIR)).py(pt(space::HAIR)).radius(Radius::Sm).fill(Role::FillControl, &theme).child(
                text(if location { "This tab" } else { "New tab" }, TextVariant::Caption, Some(Role::TextSecondary), &theme)
                    .weight(Weight::Semibold),
            );
        let close = model.clone();
        let height = f32::from(window.viewport_size().height);
        Some(
            CenteredPopup::new("new-tab-popup", if location { "Address" } else { "New tab" }, height, move |_, cx| {
                close.update(cx, |model, cx| {
                    model.stop_suggesting(cx);
                    model.close_panel(cx);
                });
            })
            .child(popup_field(&self.search.field, "magnifyingglass", Some(badge.into_any_element()), &theme, window, cx))
            .when(!rows.is_empty(), |popup| {
                popup.child(
                    div()
                        .id("new-tab-list")
                        .track_scroll(&list)
                        .min_h_0()
                        .max_h(pt(geometry::POPUP_LIST))
                        .overflow_y_scroll()
                        .p(pt(space::SM))
                        .flex()
                        .flex_col()
                        .gap(pt(space::HAIR))
                        .children(rows),
                )
            })
            .child(popup_footer("Open", move_hint.into_iter().collect(), &theme))
            .into_any_element(),
        )
    }

    pub fn on_event(&mut self, model: &Entity<WindowModel>, event: &FieldEvent, cx: &mut App) {
        let close = |model: &Entity<WindowModel>, cx: &mut App| {
            model.update(cx, |model, cx| {
                model.stop_suggesting(cx);
                model.close_panel(cx);
            });
        };
        let location = self.location();
        match event {
            FieldEvent::Key(key @ (FieldKey::Down | FieldKey::Up)) => {
                let step: isize = if *key == FieldKey::Down { 1 } else { -1 };
                if self.typing() {
                    model.update(cx, |model, cx| model.move_suggestion(step, cx));
                } else {
                    let count = pages(model.read(cx)).len();
                    if count > 0 {
                        let before = self.picked.map_or(if step > 0 { -1 } else { 0 }, |i| i as isize);
                        self.picked = Some((before + step).rem_euclid(count as isize) as usize);
                        model.update(cx, |_, cx| cx.notify());
                    }
                }
            }
            FieldEvent::Submit | FieldEvent::Key(FieldKey::CommandReturn) => {
                let new_tab = !location || matches!(event, FieldEvent::Key(FieldKey::CommandReturn));
                if !self.typing() {
                    if let Some(id) = self.picked.and_then(|i| pages(model.read(cx)).get(i).map(|tab| tab.id.clone())) {
                        close(model, cx);
                        model.update(cx, |model, cx| {
                            model.activate_tab(id, cx);
                        });
                    } else if location {
                        if new_tab {
                            self.search.submit(model, true, cx);
                        }
                        close(model, cx);
                    }
                } else {
                    // The request reads the current suggestions, so it goes before they are cleared.
                    self.search.submit(model, new_tab, cx);
                    model.update(cx, |model, cx| model.close_panel(cx));
                }
            }
            FieldEvent::Cancel => close(model, cx),
            FieldEvent::Changed => {
                self.search.on_event(model, event, cx);
                self.picked = (!location).then_some(0);
            }
            _ => {}
        }
    }
}

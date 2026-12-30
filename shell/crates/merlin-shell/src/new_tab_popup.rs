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
use merlin_state::omnibox::Omnibox;
use merlin_state::store::Panel;
use merlin_state::surfaces::overlays;
use merlin_theme::Role;
use merlin_theme::chrome::panel_theme;
use merlin_theme::tokens::space;
use merlin_ui::field::{FieldEvent, FieldKey};
use merlin_ui::highlight::use_highlight;
use merlin_ui::overlay::{CenteredPopup, PopupRow, popup_field, popup_footer, popup_hint, popup_list, popup_progress};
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
    /// What it shows, kept to draw while it leaves: by then its suggestions
    /// have stopped and the tabs may have changed.
    shown: Option<Shown>,
}

/// What the pop-up lists.
struct Shown {
    location: bool,
    typing: bool,
    omnibox: Option<Omnibox>,
    pages: Vec<Arc<Tab>>,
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
        Self { search: SearchField::new("Search or enter an address", true, cx), open: None, picked: None, shown: None }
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
        let progress = popup_progress("new-tab-popup", shown.is_some(), window, cx);
        if let Some(location) = shown {
            self.follow(location, focus, current, model, window, cx);
        } else if self.open.take().is_some() {
            model.update(cx, |model, cx| model.stop_suggesting(cx));
        }
        let Some(progress) = progress else {
            if self.shown.take().is_some() {
                self.search.clear(cx);
            }
            return None;
        };
        let content = self.shown.take()?;
        let popup = self.draw(&content, shown.is_some(), progress, model, window, cx);
        self.shown = Some(content);
        Some(popup)
    }

    /// Takes in what an open pop-up is to show this frame.
    fn follow(
        &mut self,
        location: bool,
        focus: u64,
        current: Option<String>,
        model: &Entity<WindowModel>,
        window: &mut Window,
        cx: &mut App,
    ) {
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
        let typing = self.typing();
        let model = model.read(cx);
        let pages = if typing { Vec::new() } else { pages(model) };
        if !typing {
            self.picked = self.picked.map(|index| index.min(pages.len().saturating_sub(1)));
        }
        let omnibox = typing.then(|| model.state().omnibox.clone()).flatten();
        self.shown = Some(Shown { location, typing, omnibox, pages, picked: self.picked });
    }

    /// The pop-up with `content`: `open`, or on its way out as it last looked.
    fn draw(
        &self,
        content: &Shown,
        open: bool,
        progress: f64,
        model: &Entity<WindowModel>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let theme = panel_theme(&theme(cx));
        let Shown { location, typing, .. } = *content;
        // Which row it scrolls to isn't known until the rows are.
        let highlight = use_highlight("new-tab-highlight", None, window, cx);
        let (rows, selected) = if typing {
            let opener = model.clone();
            self.search.rows(
                "new-tab-row",
                content.omnibox.as_ref(),
                &highlight,
                move |index, command, _, cx| {
                    opener.update(cx, |model, cx| {
                        model.open_suggestion(index, !location || command, command, cx);
                        model.close_panel(cx);
                    });
                },
                window,
                cx,
            )
        } else {
            let rows = content
                .pages
                .iter()
                .enumerate()
                .map(|(index, tab)| {
                    let favicon = crate::actions::tab_icon(model, tab, cx);
                    let (model, id) = (model.clone(), tab.id.clone());
                    let title = if tab.title.is_empty() { tab.url.clone() } else { tab.title.clone() };
                    PopupRow::new(
                        gpui::ElementId::Name(format!("new-tab-page-{}", tab.id).into()),
                        title,
                        content.picked == Some(index),
                        move |_, _, cx| {
                            model.update(cx, |model, cx| {
                                model.stop_suggesting(cx);
                                model.close_panel(cx);
                                model.activate_tab(id.clone(), cx);
                            });
                        },
                    )
                    .highlight(&highlight)
                    .detail("Switch to tab")
                    .leading(favicon)
                    .into_any_element()
                })
                .collect();
            (rows, content.picked)
        };
        let list = selection_scroll("new-tab-selection", selected, window, cx);
        let highlight = highlight.scrolled_by(&list);
        let move_hint = (!rows.is_empty()).then(|| popup_hint("↑↓", "Move".into(), &theme).into_any_element());
        let badge =
            div().px(pt(space::XS + space::HAIR)).py(pt(space::HAIR)).radius(Radius::Sm).fill(Role::FillControl, &theme).child(
                text(if location { "This tab" } else { "New tab" }, TextVariant::Caption, Some(Role::TextSecondary), &theme)
                    .weight(Weight::Semibold),
            );
        let close = model.clone();
        let height = f32::from(window.viewport_size().height);
        // Chromium's first answer to what was typed is on its way.
        let awaiting = typing && rows.is_empty();
        CenteredPopup::new("new-tab-popup", if location { "Address" } else { "New tab" }, height, move |_, cx| {
            close.update(cx, |model, cx| {
                model.stop_suggesting(cx);
                model.close_panel(cx);
            });
        })
        .moving(open, progress)
        .child(popup_field(&self.search.field, open, "magnifyingglass", Some(badge.into_any_element()), &theme, window, cx))
        .child(popup_list("new-tab-list", &list, &highlight, space::HAIR, awaiting, rows, window, cx))
        .child(popup_footer("Open", move_hint.into_iter().collect(), &theme))
        .into_any_element()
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
                let command = matches!(event, FieldEvent::Key(FieldKey::CommandReturn));
                let new_tab = !location || command;
                if !self.typing() {
                    if let Some(id) = self.picked.and_then(|i| pages(model.read(cx)).get(i).map(|tab| tab.id.clone())) {
                        close(model, cx);
                        model.update(cx, |model, cx| {
                            model.activate_tab(id, cx);
                        });
                    } else if location {
                        if new_tab {
                            self.search.submit(model, true, true, cx);
                        }
                        close(model, cx);
                    }
                } else {
                    // The request reads the current suggestions, so it goes before they are cleared.
                    self.search.submit(model, new_tab, command, cx);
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

//! The active page, or the start page (`window/PageArea.tsx`). A crashed
//! page says so and offers to load it again; with no tabs, the window says
//! that and offers a new one. Link hints draw over the page.

use std::sync::Arc;

use gpui::{AnyElement, App, Entity, IntoElement, ParentElement, Styled, Window, div, prelude::FluentBuilder};
use merlin_protocol::{SplitLayout, Tab, TabEngine};
use merlin_state::format::is_start_url;
use merlin_state::geometry::Rect;
use merlin_state::store::AnchorName;
use merlin_state::tab_drag::pane_rects;
use merlin_theme::Role;
use merlin_theme::tokens::geometry;
use merlin_ui::button::{Button, ButtonVariant, frame_probe};
use merlin_ui::feedback::empty_state;
use merlin_ui::popover::Frame;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, pt, text, theme};

use crate::model::WindowModel;

/// The page area: `page` is the holder Chromium draws the active page in.
/// The pages a window can show in its page slot.
pub struct Pages {
    /// Chromium's page, both sides of a split in one.
    pub chromium: Option<AnyElement>,
    /// Each side's WebKit page (one side without a split), `None` for a
    /// side Chromium shows.
    pub webkit: Vec<Option<AnyElement>>,
    /// The split's layout and the first side's share.
    pub split: Option<(SplitLayout, f64)>,
}

impl Pages {
    /// WebKit's pages over a split's sides, as `pane_rects` places them:
    /// the gap between, each side's share of the rest.
    fn split_overlay(&mut self) -> Option<AnyElement> {
        let (layout, ratio) = self.split?;
        if self.webkit.iter().all(Option::is_none) {
            return None;
        }
        let sides = std::mem::take(&mut self.webkit).into_iter().enumerate().map(|(index, page)| {
            let share = if index == 0 { ratio } else { 1.0 - ratio }.clamp(0.1, 0.9);
            div().flex().flex_col().flex_basis(pt(0.0)).flex_grow(share as f32).children(page)
        });
        let overlay = div().absolute().inset_0().flex().gap(pt(geometry::SPLIT_GAP));
        let overlay = if layout == SplitLayout::Stacked { overlay.flex_col() } else { overlay.flex_row() };
        Some(overlay.children(sides).into_any_element())
    }
}

pub fn page_area(model: &Entity<WindowModel>, page: Pages, window: &mut Window, cx: &mut App) -> AnyElement {
    let Some(active) = model.read(cx).active_tab().cloned() else {
        let pressed = model.clone();
        let action = Button::new("no-tabs-new-tab", "New Tab")
            .variant(ButtonVariant::Primary)
            .icon("plus")
            .on_click(move |_, _, cx| pressed.update(cx, |model, cx| model.open_new_tab(cx)));
        return div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .child(empty_state(
                "square.dashed",
                "No tabs open",
                Some("Open a tab, or use the command menu.".into()),
                Some(action.into_any_element()),
                window,
                cx,
            ))
            .into_any_element();
    };
    // Where the page is: dragged tabs dropped on it leave for a window of their own.
    let probe = model.clone();
    let frame = frame_probe(std::rc::Rc::new(move |frame: Frame, _: &mut Window, cx: &mut App| {
        let rect = Rect { x: frame.x.into(), y: frame.y.into(), width: frame.width.into(), height: frame.height.into() };
        probe.update(cx, |model, cx| {
            model.set_anchor(AnchorName::Page, rect, cx);
            // Where each page on screen is, for the drop zones.
            let panes = model.snapshot().map_or_else(Vec::new, |s| {
                pane_rects(&rect, s.split.as_ref(), s.active_tab_id.as_deref(), f64::from(geometry::SPLIT_GAP))
            });
            if model.state().panes != panes {
                model.update_state(cx, |state| state.panes = panes);
            }
        });
    }));
    div().relative().flex_1().flex().flex_col().child(pane(model, &active, page, window, cx)).child(frame).into_any_element()
}

/// One page: the start page for a new tab, otherwise the tab's web page
/// with link hints over it. Until a search from the start page has drawn
/// something, a sheet in the start page's colour covers it, so no white
/// page flashes.
fn pane(model: &Entity<WindowModel>, tab: &Arc<Tab>, pages: Pages, window: &mut Window, cx: &mut App) -> AnyElement {
    if tab.crashed == Some(true) {
        return crashed_page(model, tab, window, cx);
    }
    // Chromium's page behind it, and its link hints, aren't shown.
    if pages.split.is_none() && tab.engine == Some(TabEngine::Webkit) {
        return div().relative().flex_1().flex().flex_col().children(pages.webkit.into_iter().flatten()).into_any_element();
    }
    let mut pages = pages;
    let over_split = pages.split_overlay();
    let webkit_active = tab.engine == Some(TabEngine::Webkit);
    let page = pages.chromium;
    let theme = theme(cx);
    let start = tab.start.unwrap_or_else(|| is_start_url(Some(&tab.url)));
    let modal = model.read(cx).snapshot().map(|s| s.modal.clone());
    let prefix = modal.as_ref().and_then(|m| m.hint_prefix.clone()).unwrap_or_default();
    let hints: Vec<_> =
        modal.and_then(|m| m.hints).unwrap_or_default().into_iter().filter(|hint| hint.label.starts_with(&prefix)).collect();
    div()
        .relative()
        .flex_1()
        .flex()
        .flex_col()
        // Preserve the native holder's geometry even when it is empty.
        // sync_page() still detaches the previous WebContents on Start.
        .children(page)
        .when(start && !webkit_active, |area| {
            // The start page itself arrives with phase 3.4.
            area.child(div().absolute().inset_0().fill(Role::StartBackground, &theme))
        })
        .when(!start && !webkit_active && !hints.is_empty(), |area| {
            area.child(div().absolute().inset_0().children(hints.into_iter().map(|hint| {
                div()
                    .absolute()
                    .left(pt(hint.x as f32))
                    .top(pt(hint.y as f32))
                    .pad_x(Space::Xs)
                    .radius(Radius::Xs)
                    .fill(Role::HintFill, &theme)
                    .edge(Role::HintBorder, &theme)
                    .child(text(hint.label, TextVariant::Label, Some(Role::HintText), &theme))
            })))
        })
        .children(over_split)
        .into_any_element()
}

/// A page whose renderer has gone: say so and offer to load it again.
fn crashed_page(model: &Entity<WindowModel>, tab: &Arc<Tab>, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let detail = if tab.title.is_empty() {
        "Reload to open it again.".to_owned()
    } else {
        format!("{} closed unexpectedly. Reload to open it again.", tab.title)
    };
    let (pressed, tab_id) = (model.clone(), tab.id.clone());
    let action = Button::new("crashed-reload", "Reload").variant(ButtonVariant::Primary).icon("arrow.clockwise").on_click(
        move |_, _, cx| {
            pressed.update(cx, |model, cx| {
                model.reload_tab(tab_id.clone(), cx);
            });
        },
    );
    div()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .fill(Role::WindowBackground, &theme)
        .child(empty_state(
            "exclamationmark.triangle",
            "This page stopped working",
            Some(detail.into()),
            Some(action.into_any_element()),
            window,
            cx,
        ))
        .into_any_element()
}

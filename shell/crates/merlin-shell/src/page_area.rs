//! The active page, or the start page (`window/PageArea.tsx`). A crashed
//! page says so and offers to load it again; with no tabs, the window says
//! that and offers a new one. Link hints draw over the page.

use std::sync::Arc;

use gpui::{
    AnyElement, App, Corners, Entity, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, prelude::FluentBuilder,
};
use merlin_protocol::{SplitLayout, Tab, TabEngine};
use merlin_state::format::is_start_url;
use merlin_state::geometry::Rect;
use merlin_state::split_motion::{self, Inset};
use merlin_state::store::AnchorName;
use merlin_state::tab_drag::pane_rects;
use merlin_theme::tokens::geometry;
use merlin_theme::{Role, Theme};
use merlin_ui::button::{Button, ButtonVariant, frame_probe};
use merlin_ui::feedback::empty_state;
use merlin_ui::popover::Frame;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, pt, text, theme};

use crate::model::WindowModel;

/// One side of a split, or the only page.
pub struct Side {
    pub tab: Option<Arc<Tab>>,
    /// Where its page shows: Chromium's holder, or WebKit's view.
    pub page: Option<AnyElement>,
    pub active: bool,
}

/// The pages a window shows in its page area.
pub struct Pages {
    pub sides: Vec<Side>,
    pub split: Option<SplitPlace>,
}

/// How the pages fit the card they are in: its rounded corners, and what
/// the sidebar has taken off its near side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CardFit {
    /// How much of the pages' near side doesn't show.
    pub clip: f32,
    pub top: f32,
    pub bottom: f32,
}

impl CardFit {
    /// The corners a side has in the card, out of `split`'s layout and
    /// number of sides: only the card's own corners are round.
    pub fn corners(self, split: Option<(SplitLayout, usize)>, index: usize) -> Corners<f32> {
        let (first, last) = (index == 0, split.is_none_or(|(_, sides)| index + 1 == sides));
        let stacked = split.is_some_and(|(layout, _)| layout == SplitLayout::Stacked);
        let round = |on: bool, corner: f32| if on { corner } else { 0.0 };
        Corners {
            top_left: round(first, self.top),
            top_right: round(if stacked { first } else { last }, self.top),
            bottom_right: round(last, self.bottom),
            bottom_left: round(if stacked { last } else { first }, self.bottom),
        }
    }
}

/// How a split's two sides lie, and how far they have come.
pub struct SplitPlace {
    pub layout: SplitLayout,
    /// The first side's share.
    pub ratio: f64,
    /// The side that was there before, or stays after.
    pub stay: usize,
    /// 0 with that side alone, 1 with both in place.
    pub open: f64,
}

/// A side's place in the page area, as insets that follow its size.
fn placed(area: gpui::Div, layout: SplitLayout, side: &split_motion::Side) -> gpui::Div {
    let share = |inset: Inset| gpui::relative(inset.share as f32);
    let points = |inset: Inset| pt(inset.points as f32);
    let area = area.absolute();
    if layout == SplitLayout::Stacked {
        area.left_0().right_0().top(share(side.start)).mt(points(side.start)).bottom(share(side.end)).mb(points(side.end))
    } else {
        area.top_0().bottom_0().left(share(side.start)).ml(points(side.start)).right(share(side.end)).mr(points(side.end))
    }
}

/// The page area. `backing` shows between a split's sides; `over` lies over
/// the active tab's page.
pub fn page_area(
    model: &Entity<WindowModel>,
    pages: Pages,
    fit: CardFit,
    backing: Option<AnyElement>,
    over: Vec<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if model.read(cx).active_tab().is_none() {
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
    }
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
    let theme = theme(cx);
    let area = div().relative().flex_1().flex().flex_col();
    let mut over = Some(over);
    let mut shown = Vec::with_capacity(pages.sides.len());
    let split = pages.split.as_ref().map(|split| (split.layout, pages.sides.len()));
    for (index, side) in pages.sides.into_iter().enumerate() {
        let over = if side.active { over.take() } else { None };
        // A sheet of colour that fills the side where it shows.
        let corners = fit.corners(split, index).map(|corner| pt(*corner));
        let clip = if index == 0 || split.is_some_and(|(layout, _)| layout == SplitLayout::Stacked) { fit.clip } else { 0.0 };
        let sheet = move |role: Role, theme: &Theme| {
            let mut sheet = div().absolute().inset_0().left(pt(clip)).fill(role, theme);
            sheet.style().corner_radii = gpui::CornersRefinement {
                top_left: Some(corners.top_left.into()),
                top_right: Some(corners.top_right.into()),
                bottom_right: Some(corners.bottom_right.into()),
                bottom_left: Some(corners.bottom_left.into()),
            };
            sheet
        };
        shown.push(pane(model, index, side, sheet, window, cx).children(over.into_iter().flatten()));
    }
    let area = match pages.split {
        Some(split) => {
            let places = split_motion::sides(split.ratio, f64::from(geometry::SPLIT_GAP), split.stay, split.open);
            area.overflow_hidden().fill(Role::SidebarFallback, &theme).children(backing).children(
                shown
                    .into_iter()
                    .zip(places)
                    .map(|(side, place)| placed(div(), split.layout, &place).flex().flex_col().child(side)),
            )
        }
        None => area.children(shown),
    };
    area.child(frame).into_any_element()
}

/// One page: the start page for a new tab, otherwise the tab's web page
/// with link hints over it. Until a search from the start page has drawn
/// something, a sheet in the start page's colour covers it, so no white
/// page flashes.
fn pane(
    model: &Entity<WindowModel>,
    index: usize,
    side: Side,
    sheet: impl Fn(Role, &Theme) -> gpui::Div,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<gpui::Div> {
    let theme = theme(cx);
    let area = div().id(("page-side", index)).relative().flex_1().flex().flex_col();
    let Some(tab) = side.tab else {
        // Closed with its split, on its way out.
        return area.child(sheet(Role::ContentBackground, &theme));
    };
    if tab.crashed == Some(true) {
        return area.child(sheet(Role::WindowBackground, &theme)).child(crashed_page(model, &tab, window, cx));
    }
    // Chromium's page behind it, and its link hints, aren't shown.
    if tab.engine == Some(TabEngine::Webkit) {
        return area.children(side.page);
    }
    let start = tab.start.unwrap_or_else(|| is_start_url(Some(&tab.url)));
    let modal = model.read(cx).snapshot().filter(|_| side.active && !start).map(|s| s.modal.clone());
    let prefix = modal.as_ref().and_then(|m| m.hint_prefix.clone()).unwrap_or_default();
    let hints: Vec<_> =
        modal.and_then(|m| m.hints).unwrap_or_default().into_iter().filter(|hint| hint.label.starts_with(&prefix)).collect();
    area
        // Preserve the native holder's geometry even when it is empty.
        // sync_page() still detaches the previous WebContents on Start.
        .children(side.page)
        .when(start, |area| {
            // The start page itself arrives with phase 3.4.
            area.child(sheet(Role::StartBackground, &theme))
        })
        .when(!hints.is_empty(), |area| {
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
}

/// A page whose renderer has gone: say so and offer to load it again.
fn crashed_page(model: &Entity<WindowModel>, tab: &Arc<Tab>, window: &mut Window, cx: &mut App) -> AnyElement {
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

//! A tab dragged out of the tabs (`tabs/TabDropOverlay.tsx`), as in Ardia.
//! It follows the pointer as a small card that says what letting go will
//! do. Over the page, each pane it can go beside slides in a drop zone from
//! each edge; they grow a moment later, and the one the tab reaches lights
//! up and leans towards it. Let go there and the tab shows on that side in
//! a split view; anywhere else on the page, or outside the window, it opens
//! in a window of its own. Where the zones are is `merlin_state::tab_drag`'s.

use std::time::Instant;

use gpui::{AnyElement, App, ElementId, Entity, IntoElement, ParentElement, SharedString, Styled, Window, div};
use merlin_macos::system::{Haptic, haptic};
use merlin_state::format::tab_title;
use merlin_state::geometry::Rect;
use merlin_state::tab_drag::{
    DropOutcome, SplitSide, ZoneStage, drop_candidates, drop_outcome, split_partner, zone_hit, zone_rect,
};
use merlin_theme::Role;
use merlin_theme::motion::{duration, presence, spring};
use merlin_theme::tokens::{geometry, radius, space};
use merlin_ui::favicon::Favicon;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::motion::{use_eased, use_presence, use_spring};
use merlin_ui::style::{Radius, TextVariant, Tokens, Weight, color, pt, text, theme};
use merlin_ui::surface::{Elevation, Panel};

use crate::model::WindowModel;

/// When the zones began to show, so they grow a moment later.
struct Shown(Option<Instant>);

/// The zones and the card, over everything in the window.
pub fn drop_overlay(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let reduce = theme(cx).reduce_motion;
    let state = model.read(cx).state();
    let snapshot = state.snapshot.clone()?;
    let lifted = state.tab_drag.clone().filter(|d| d.out);
    let (width, height) = state.window_size;
    let page = state.anchors.get(&merlin_state::store::AnchorName::Page).copied();
    let popup = snapshot.is_popup();
    let inside = lifted.as_ref().is_some_and(|d| d.x >= 0.0 && d.y >= 0.0 && d.x <= width && d.y <= height);
    let ids: Vec<String> = snapshot.tabs.iter().map(|t| t.id.clone()).collect();
    let candidates = match &lifted {
        Some(drag) if !popup => {
            let partner = split_partner(&drag.tab_id, &ids, &state.recent_tabs);
            drop_candidates(&state.panes, &drag.tab_id, partner.as_deref())
        }
        _ => Vec::new(),
    };
    let shown = inside && !candidates.is_empty();
    // The zones slide in small, then grow; only grown zones take the tab.
    let since = window.use_keyed_state("drop-zones-shown", cx, |_, _| Shown(None));
    let grown = since.update(cx, |since, _| {
        if !shown {
            since.0 = None;
            return false;
        }
        since.0.get_or_insert_with(Instant::now).elapsed() >= duration::DROP_ZONE
    });
    if shown && !grown {
        window.request_animation_frame();
    }
    let over_page = lifted.as_ref().is_some_and(|d| page.is_some_and(|p| p.contains(d.x, d.y)));
    let hit = match &lifted {
        Some(drag) if shown && grown && over_page => zone_hit(&candidates, drag.x, drag.y, drag.target.as_ref()),
        _ => None,
    };
    if lifted.is_some() && lifted.as_ref().and_then(|d| d.target.clone()) != hit {
        let ticked = model.update(cx, |model, cx| {
            let mut tick = None;
            model.update_state(cx, |state| tick = state.set_tab_drop_target(hit.clone()));
            tick
        });
        if ticked.is_some() {
            haptic(Haptic::Alignment);
        }
    }
    let kept = merlin_ui::motion::use_latest("drop-zones-kept", shown.then(|| candidates.clone()), window, cx);
    let zones = use_presence("drop-zones", shown, presence::DROP_ZONE, reduce, window, cx);
    let latest = merlin_ui::motion::use_latest("drop-card-kept", lifted.clone(), window, cx);
    let card = use_presence("drop-card", lifted.is_some() && inside, presence::FADE, reduce, window, cx);
    if zones.is_none() && card.is_none() {
        return None;
    }
    let target = lifted.as_ref().and_then(|d| d.target.clone());
    let pointer_x = lifted.as_ref().map_or(0.0, |d| d.x);
    let mut layer = div().absolute().inset_0();
    if let (Some(progress), Some(kept)) = (zones, kept) {
        for (tab_id, pane) in kept {
            for side in [SplitSide::Left, SplitSide::Right] {
                let stage = if target.as_ref().is_some_and(|t| t.tab_id == tab_id && t.side == side) {
                    ZoneStage::Active
                } else if grown {
                    ZoneStage::Grown
                } else {
                    ZoneStage::Rest
                };
                layer = layer.child(drop_zone(&tab_id, &pane, side, stage, pointer_x, progress, window, cx));
            }
        }
    }
    if let (Some(progress), Some(drag)) = (card, latest)
        && let Some(tab) = snapshot.tabs.iter().find(|t| t.id == drag.tab_id).cloned()
    {
        let outcome =
            drop_outcome(drag.x, drag.y, (width, height), page.as_ref(), drag.target.as_ref(), !popup && snapshot.tabs.len() > 1);
        layer = layer.child(drag_card(model, &tab, drag.x as f32, drag.y as f32, progress, outcome, window, cx));
    }
    Some(layer.into_any_element())
}

/// The dragged tab beside the pointer, with what letting go does.
#[allow(clippy::too_many_arguments, reason = "the card's facts, each read once")]
fn drag_card(
    model: &Entity<WindowModel>,
    tab: &std::sync::Arc<merlin_protocol::Tab>,
    x: f32,
    y: f32,
    progress: f64,
    outcome: Option<DropOutcome>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let (url, tone) = {
        let state = model.read(cx).state();
        let key = tab.favicon.as_deref().unwrap_or_default();
        (state.favicons.get(key).cloned(), state.icon_tones.get(key).copied())
    };
    let sign = outcome.map(|outcome| match outcome {
        DropOutcome::Split(_) => ("rectangle.split.2x1", Role::DropZoneActiveText),
        DropOutcome::Window => ("arrow.up.forward.app", Role::IconSecondary),
    });
    div()
        .absolute()
        .left(pt(x + space::MD))
        .top(pt(y + space::MD))
        .opacity(progress as f32)
        .child(
            Panel::new()
                .elevation(Elevation::Menu)
                .radius(Radius::Control)
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(space::SM))
                .max_w(pt(geometry::TAB_DRAG_CARD_MAX))
                .px(pt(space::MD))
                .h(pt(geometry::CONTROL + space::XS))
                .child(Favicon::new(tab.clone(), url, tone))
                .child(
                    text(tab_title(tab, "New Tab"), TextVariant::Body, None, &theme)
                        .weight(Weight::Medium)
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap(),
                )
                .children(sign.map(|(symbol, tone)| icon(symbol, tone, IconSize::Small, IconWeight::Medium, &theme, window, cx))),
        )
        .into_any_element()
}

/// One side's drop zone on a pane: a frosted card with a dashed edge, a
/// half symbol and what it does. It slides in from its edge of the pane,
/// springs between its sizes and takes the accent while the tab is on it.
#[allow(clippy::too_many_arguments, reason = "a zone's facts, each read once")]
fn drop_zone(
    tab_id: &str,
    pane: &Rect,
    side: SplitSide,
    stage: ZoneStage,
    pointer_x: f64,
    progress: f64,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let reduce = theme.reduce_motion;
    let key = ElementId::from(SharedString::from(format!("drop-zone-{tab_id}-{side:?}")));
    let rect = zone_rect(pane, side, stage, pointer_x);
    let mut spring_to =
        |part: &'static str, to: f64| use_spring((key.clone(), part), spring::slide(), to, reduce, window, cx) as f32;
    let (x, y, w, h) = (spring_to("x", rect.x), spring_to("y", rect.y), spring_to("w", rect.width), spring_to("h", rect.height));
    let active = stage == ZoneStage::Active;
    let glow = use_eased((key.clone(), "glow"), active, reduce, window, cx);
    // Off the pane's edge before it slides in.
    let away = match side {
        SplitSide::Left => -(rect.x - pane.x + rect.width),
        SplitSide::Right => pane.x + pane.width - rect.x,
    } as f32;
    let tone = if active { Role::DropZoneActiveText } else { Role::DropZoneText };
    let (label, symbol) = match side {
        SplitSide::Left => ("Add left split", "rectangle.lefthalf.filled"),
        SplitSide::Right => ("Add right split", "rectangle.righthalf.filled"),
    };
    let inset = geometry::DROP_ZONE_INSET;
    div()
        .absolute()
        .left(pt(x + away * (1.0 - progress as f32)))
        .top(pt(y))
        .w(pt(w))
        .h(pt(h))
        .opacity(progress as f32)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(
            div()
                .absolute()
                .inset_0()
                .radius(Radius::Panel)
                .fill(Role::DropZoneFill, &theme)
                .border(pt(geometry::DROP_ZONE_EDGE))
                .border_color(color(theme.colors.get(Role::DropZoneBorder))),
        )
        .child(div().absolute().inset_0().radius(Radius::Panel).fill(Role::DropZoneActive, &theme).opacity(glow as f32))
        .child(
            div()
                .absolute()
                .inset(pt(inset))
                .rounded(pt(radius::PANEL - inset))
                .border_dashed()
                .border(pt(if active { geometry::DROP_ZONE_DASH_ACTIVE } else { geometry::DROP_ZONE_DASH }))
                .border_color(color(theme.colors.get(if active { Role::DropZoneActiveText } else { Role::DropZoneDash }))),
        )
        .child(icon(symbol, tone, IconSize::Large, IconWeight::Medium, &theme, window, cx))
        .child(
            text(label, TextVariant::Body, Some(tone), &theme)
                .weight(Weight::Semibold)
                .text_center()
                .mt(pt(space::MD))
                .px(pt(space::MD)),
        )
        .into_any_element()
}

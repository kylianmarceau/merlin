//! A two-finger swipe back or forward, drawn by the shell in place of
//! Chromium's overlay (`page/SwipeArrow.tsx`): a round arrow comes in from
//! the page's edge as the swipe goes, and once letting go would go back
//! (or forward) its arrow comes up to full strength on Glass, or it fills
//! with the accent on Classic. Let go there, it pops and fades as the page
//! changes; short of it, it springs back out.

use gpui::{AnyElement, App, Entity, Window, div, prelude::*};
use merlin_theme::Role;
use merlin_theme::chrome::{GlassRole, SWIPE_CONFIRMED};
use merlin_theme::tokens::geometry;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::motion::use_swipe_arrow;
use merlin_ui::style::{Radius, color, pt, theme};
use merlin_ui::surface::{Elevation, Panel};

use crate::model::WindowModel;

/// How strong the arrow is on glass until letting go would act on it.
const WAITING: f32 = 0.5;

pub fn swipe_arrow(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let swipe = model.read(cx).state().history_swipe;
    let theme = theme(cx);
    let (x, scale, shown) = use_swipe_arrow(
        "swipe-arrow",
        swipe.map(|s| (s.progress, s.ready, s.ended)),
        f64::from(geometry::SWIPE_REACH),
        theme.reduce_motion,
        window,
        cx,
    );
    let swipe = swipe?;
    if shown <= 0.0 {
        return None;
    }
    let back = swipe.back;
    let ready = swipe.ready;
    let glass = theme.glass.on;
    let arrow = icon(
        if back { "arrow.left" } else { "arrow.right" },
        if ready && !glass { Role::TextOnAccent } else { Role::IconPrimary },
        IconSize::Regular,
        if glass { IconWeight::Bold } else { IconWeight::Semibold },
        &theme,
        window,
        cx,
    );
    let chip = Panel::new()
        .glass(GlassRole::Control)
        .fill(if ready { Role::Accent } else { Role::SurfacePopoverSolid })
        .radius(Radius::Pill)
        .elevation(Elevation::Menu)
        .border(if ready { None } else { Some(Role::SurfaceBorder) })
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        // On light glass the plate whitens too, as the arrow alone changes little there.
        .when(glass && ready && !theme.dark(), |chip| {
            chip.child(div().absolute().inset_0().rounded_full().bg(color(SWIPE_CONFIRMED)))
        })
        .child(div().relative().opacity(if glass && !ready { WAITING } else { 1.0 }).child(arrow));
    let offset = if back { x } else { -x } as f32;
    let side = geometry::SWIPE_CHIP;
    // Clipped to the page, so the arrow comes out from behind its edge and never over the sidebar.
    Some(
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .rounded(pt(Radius::Card.value()))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .map(|column| if back { column.left(pt(-side)) } else { column.right(pt(-side)) })
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(
                        div()
                            .relative()
                            .left(pt(offset))
                            .size(pt(side))
                            .opacity(shown as f32)
                            .when(scale != 1.0, |c| c.scale(scale as f32))
                            .child(chip),
                    ),
            )
            .into_any_element(),
    )
}

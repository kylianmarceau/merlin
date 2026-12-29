//! A page's new size, for a moment, at its top right: how large it is now,
//! a step either way, and the way back to its usual size.

use std::time::Instant;

use gpui::{AnyElement, App, Entity, Window, div, prelude::*};
use merlin_state::store::PopoverName;
use merlin_theme::Role;
use merlin_theme::chrome::{GlassRole, panel_theme};
use merlin_theme::motion::{curve, duration, presence};
use merlin_theme::tokens::geometry;
use merlin_ui::button::{Button, ButtonSize, RoundButton};
use merlin_ui::leaving::Ghost;
use merlin_ui::motion::{use_deadline, use_presence, use_tween};
use merlin_ui::roll::{Face, rolling};
use merlin_ui::style::{Radius, Space, TextVariant, ThemeScope, Weight, pt, spoken, theme};
use merlin_ui::surface::{Elevation, Panel};
use merlin_ui::zoom::Watched;

use crate::model::WindowModel;

/// Chromium's smallest and largest page.
const SMALLEST: f64 = 25.0;
const LARGEST: f64 = 500.0;

/// The pill over the active page; under the find bar while `finding`.
pub fn zoom_pill(model: &Entity<WindowModel>, finding: bool, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let reduce = theme(cx).reduce_motion;
    let watched = window.use_keyed_state("zoom-watched", cx, |_, _| Watched::default());
    let read = model.read(cx);
    // The page controls say it themselves.
    let covered = read.state().panel.is_some() || read.state().popover == Some(PopoverName::Extensions);
    let zoom = read.active_tab().and_then(|tab| Some((tab.id.clone(), tab.url.clone(), tab.zoom?)));
    let usual = zoom.as_ref().is_none_or(|(_, _, zoom)| zoom.default);
    let (changes, shows, hovered) = watched.update(cx, |watched, _| {
        match &zoom {
            Some((tab, url, zoom)) => watched.see(tab, url, zoom.percent.round(), Instant::now()),
            None => watched.shows = false,
        }
        (watched.changes, watched.shows, watched.hovered)
    });
    let over = use_deadline(("zoom-stay", changes), shows && !hovered, true, duration::ZOOM_STAY, window, cx);
    if over {
        watched.update(cx, |watched, _| watched.shows = false);
    }
    let open = shows && !over && !covered;
    let down = if finding { geometry::CONTROL_LARGE + 2.0 * Space::Sm.value() } else { 0.0 };
    let down = use_tween("zoom-down", f64::from(down), duration::SLOW, curve::GLIDE, reduce, window, cx) as f32;
    let there = use_presence("zoom-there", open, presence::ZOOM, reduce, window, cx)?;
    let (seen, _, scale) = presence::ZOOM.style(there, false);
    let percent = watched.read(cx).percent;
    let theme = panel_theme(&theme(cx));
    let step = |command: &'static str| {
        let model = model.clone();
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            model.update(cx, |model, cx| model.zoom_page(command, cx));
        }
    };
    let said = format!("{percent}%");
    let face = Face { variant: TextVariant::Label, tone: Role::TextPrimary, weight: Weight::Semibold, size: None };
    let size = rolling("zoom-size", said.clone(), face, &theme, window, cx);
    let size = div().w(pt(geometry::ZOOM_SIZE)).flex().justify_center().child(size);
    let pill = Panel::new().glass(GlassRole::Command).radius(Radius::Pill).elevation(Elevation::Popover).child(ThemeScope::new(
        theme.clone(),
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(Space::Hair.value()))
            .h(pt(geometry::CONTROL_LARGE + Space::Sm.value()))
            .px(pt(Space::Sm.value()))
            .child(
                RoundButton::new("zoom-out", "Zoom out", "minus")
                    .soft(true)
                    .disabled(percent <= SMALLEST)
                    .on_click(step("zoom-out")),
            )
            .child(spoken(size, "zoom-said", said))
            .child(
                RoundButton::new("zoom-in", "Zoom in", "plus").soft(true).disabled(percent >= LARGEST).on_click(step("zoom-in")),
            )
            .child(
                div().pl(pt(Space::Xs.value())).child(
                    Button::new("zoom-reset", "Reset").size(ButtonSize::Small).disabled(usual).on_click(step("zoom-reset")),
                ),
            ),
    ));
    Some(
        div()
            .absolute()
            .top(pt(Space::Md.value() + down))
            .right(pt(Space::Lg.value()))
            .child(Ghost::new(
                !open,
                div()
                    .id("zoom-pill")
                    .role(gpui::Role::Status)
                    .aria_label("Page size")
                    .occlude()
                    .on_hover(move |over, _, cx| {
                        watched.update(cx, |watched, cx| {
                            watched.hovered = *over;
                            cx.notify();
                        })
                    })
                    .opacity(seen as f32)
                    .scale(scale as f32)
                    .child(pill),
            ))
            .into_any_element(),
    )
}

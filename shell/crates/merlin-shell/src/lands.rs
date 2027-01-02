//! Links opened behind the page (Command-click, a middle click) fly from
//! where the pointer was pressed to the tab each opened. Opened with the
//! keyboard, or in front, they simply open.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Instant;

use gpui::{AnyElement, App, Context, Entity, IntoElement, SharedString, Window, canvas, div, prelude::*};
use merlin_protocol::Snapshot;
use merlin_state::format::tab_title;
use merlin_theme::motion::passing::lands as motion;
use merlin_theme::tokens::{space, telling as token};
use merlin_ui::lands::{Arrival, chip, chip_at, chip_width};
use merlin_ui::popover::Frame;
use merlin_ui::strip_motion::Pace;
use merlin_ui::style::theme;

use crate::model::WindowModel;

/// The middle of a tab's icon, and the part of the tabs that can be seen.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spot {
    at: (f32, f32),
    view: Frame,
}

/// A tab on its way from the link that opened it.
#[derive(Debug)]
pub(crate) struct Landing {
    tab: String,
    from: (f32, f32),
    left: Instant,
    spot: Rc<Cell<Option<Spot>>>,
}

impl WindowModel {
    /// Sees the tabs that have opened behind the page since `before`.
    pub(crate) fn watch_landings(&mut self, before: Option<&Snapshot>, cx: &mut Context<Self>) {
        let (Some(before), Some(after), Some(here)) = (before, &self.state().engine_snapshot, self.snapshot()) else { return };
        if after.tabs.len() <= before.tabs.len() || before.session != after.session {
            return;
        }
        // Where no tabs are drawn there is no icon to fly to, and nothing does.
        let pressed = self.host.and_then(merlin_macos::window_state::pressed).filter(|(_, ago)| *ago < motion::FROM_PRESS);
        let Some((at, _)) = pressed else { return };
        let known: HashSet<&str> = before.tabs.iter().map(|tab| tab.id.as_str()).collect();
        let new = here.tabs.iter().filter(|tab| !known.contains(tab.id.as_str()));
        let behind = new.filter(|tab| !tab.pinned && here.active_tab_id.as_ref() != Some(&tab.id));
        let room = motion::MOST.saturating_sub(self.landings.len());
        let (from, left) = ((at.0 as f32, at.1 as f32), Instant::now());
        let landings: Vec<Landing> =
            behind.take(room).map(|tab| Landing { tab: tab.id.clone(), from, left, spot: Rc::default() }).collect();
        if !theme(cx).reduce_motion {
            self.landings.extend(landings);
        }
    }

    /// How the tabs make room: slower while a link is on its way to one.
    pub(crate) fn tabs_pace(&self, usual: Pace) -> Pace {
        let flies = self.landings.iter().any(|landing| landing.left.elapsed() < motion::LIFTS + motion::FLIES);
        if flies { motion::OPENS } else { usual }
    }

    /// How a tab with a link on its way to it looks, and what finds its icon.
    pub(crate) fn arrival(&self, tab: &str) -> (Arrival, Option<impl IntoElement + use<>>) {
        let found = self.landings.iter().find(|landing| landing.tab == tab);
        let found = found.and_then(|landing| Some((Arrival::after(landing.left.elapsed())?, landing.spot.clone())));
        let Some((arrival, spot)) = found else { return (Arrival::REST, None) };
        let probe = canvas(
            move |bounds, window, _| {
                let middle = bounds.center();
                let view = Frame::of(window.content_mask().bounds);
                spot.set(Some(Spot { at: (f32::from(middle.x), f32::from(middle.y)), view }));
            },
            |_, (), _, _| {},
        );
        (arrival, Some(probe.absolute().inset_0()))
    }
}

/// The links in the air, over everything in the window.
pub(crate) fn landings(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    if model.read(cx).landings.is_empty() {
        return None;
    }
    model.update(cx, |model, _| model.landings.retain(|landing| Arrival::after(landing.left.elapsed()).is_some()));
    window.request_animation_frame();
    let theme = theme(cx);
    let extent = f32::from(window.viewport_size().width);
    let mut chips = Vec::new();
    for landing in &model.read(cx).landings {
        let tab = model.read(cx).snapshot().and_then(|here| here.tabs.iter().find(|tab| tab.id == landing.tab));
        let (Some(tab), Some(Spot { at, view })) = (tab, landing.spot.get()) else { continue };
        let words: SharedString = tab.link_text.clone().unwrap_or_else(|| tab_title(tab, "New Tab")).into();
        let width = chip_width(&words, window);
        // By the window's edge it starts where all of it fits.
        let (least, most) = (space::SM + token::CHIP / 2.0, extent - space::SM - width + token::CHIP / 2.0);
        let from = (landing.from.0.min(most).max(least), landing.from.1);
        // A tab scrolled out of sight is past the edge nearest to it.
        let half = token::CHIP / 2.0;
        let within = |at: f32, start: f32, length: f32| at.min(start + length - half).max(start + half);
        let to = (within(at.0, view.x, view.width), within(at.1, view.y, view.height));
        let Some(mut shown) = chip_at(landing.left.elapsed(), from, to, width) else { continue };
        if to != at {
            shown.shown *= 1.0 - shown.along;
        }
        let icon = crate::actions::tab_icon(model, tab, cx);
        chips.push(chip(&shown, icon, words, &theme));
    }
    (!chips.is_empty()).then(|| div().absolute().inset_0().children(chips).into_any_element())
}

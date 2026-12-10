//! Dragging a strip tab (`TabStrip.tsx`'s pan), as in Ardia. Along the
//! strip a tab, or a split as one, follows the pointer while the others
//! close up around the place it would take, a tick at each; let go, it
//! holds that place until Chromium reports the new order. Pulled down onto
//! the page it shows the drop zones (`drop_overlay`), and goes beside a
//! pane in a split view, or out of the window to a window of its own.
//! Where it goes is `merlin_state`'s (`strip_layout`, `drags`) to say.

use std::sync::Arc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Context, DispatchPhase, Entity, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement,
    Styled, Window, canvas, div,
};
use merlin_macos::system::{Haptic, haptic};
use merlin_protocol::{Call, Tab};
use merlin_state::drags::{DragEnd, Tick};
use merlin_state::strip_layout::{StripDrag, StripLayout, StripMetrics, drop_before, drop_place};
use merlin_theme::motion::duration;
use merlin_theme::tokens::{geometry, space};

use crate::model::WindowModel;

/// A tab pressed, not yet dragged far enough to lift.
#[derive(Clone, Debug)]
struct Press {
    key: String,
    tab_id: String,
    x: f32,
    y: f32,
}

/// The strip's drags, kept by the window.
#[derive(Default)]
pub(crate) struct StripDrags {
    press: Option<Press>,
    pub drag: Option<StripDrag>,
    /// Let go, and the order then: it ends when the order changes, or after a while.
    released: Option<(Instant, String)>,
    /// The place it would drop at, for a tick at each new one.
    place: Option<usize>,
    /// The strip as last drawn, and its tabs.
    layout: Option<(StripLayout, StripMetrics, Vec<Arc<Tab>>)>,
}

fn tick(kind: Option<Tick>) {
    match kind {
        Some(Tick::Alignment) => haptic(Haptic::Alignment),
        Some(Tick::Level) => haptic(Haptic::Level),
        None => {}
    }
}

/// The order a drop waits for: the tabs, and which split each is in.
fn order_of(tabs: &[Arc<Tab>]) -> String {
    tabs.iter().map(|t| format!("{}:{} ", t.id, t.split.as_deref().unwrap_or_default())).collect()
}

impl WindowModel {
    /// The strip as drawn, for working out where a dragged tab goes; ends
    /// a drop's wait once the order has caught up or waited long enough.
    pub(crate) fn strip_drawn(&mut self, layout: StripLayout, metrics: StripMetrics, place: Option<usize>) {
        let Some(tabs) = self.snapshot().map(|s| s.tabs.clone()) else { return };
        if let Some((at, order)) = &self.strip_drags.released
            && (*order != order_of(&tabs) || at.elapsed() >= duration::DROP_SETTLE)
        {
            self.strip_drags.released = None;
            self.strip_drags.drag = None;
        }
        // A tick at each new place, as in Ardia.
        let following = self.strip_drags.drag.as_ref().is_some_and(StripDrag::following);
        if following && place.is_some() && self.strip_drags.place.is_some() && place != self.strip_drags.place {
            haptic(Haptic::Alignment);
        }
        self.strip_drags.place = if following { place } else { None };
        self.strip_drags.layout = Some((layout, metrics, tabs));
    }

    /// Whether a drop is waiting on the browser, so the strip redraws to see it end.
    pub(crate) fn strip_waiting(&self) -> bool {
        self.strip_drags.released.is_some()
    }

    /// A strip tab pressed at (x, y) in the window: `key` is its item's.
    pub(crate) fn press_strip_tab(&mut self, key: String, tab_id: String, x: f32, y: f32) {
        self.strip_drags.press = Some(Press { key, tab_id, x, y });
    }

    fn drag_strip_tab(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let Some(press) = self.strip_drags.press.clone() else { return };
        let dx = x - press.x;
        if self.strip_drags.drag.as_ref().is_none_or(|d| d.released) {
            if dx.hypot(y - press.y) <= space::XS {
                return;
            }
            self.close_hover_card(cx);
            self.strip_drags.released = None;
        }
        let below = y > geometry::STRIP + geometry::TEAR_OFF;
        let mut moved = (false, None);
        self.update_state(cx, |state| moved = state.tab_drag_move(&press.tab_id, f64::from(x), f64::from(y), below));
        let (out, left) = moved;
        tick(left);
        self.strip_drags.drag =
            Some(StripDrag { key: press.key, tab_id: press.tab_id, dx: if out { 0.0 } else { dx }, out, released: false });
        cx.notify();
    }

    fn drop_strip_tab(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        if self.strip_drags.drag.as_ref().is_some_and(|d| !d.released) {
            self.drag_strip_tab(x, y, cx);
        }
        let Some(press) = self.strip_drags.press.take() else { return };
        let Some(drag) = self.strip_drags.drag.clone().filter(|d| !d.released) else { return };
        let mut end = DragEnd::Stayed;
        self.update_state(cx, |state| end = state.tab_drag_end());
        cx.notify();
        let order = self.snapshot().map(|s| order_of(&s.tabs)).unwrap_or_default();
        match end {
            // Gone to a split or a window: it stays out of the tabs until the browser says where it went.
            DragEnd::Moved(call) => {
                self.strip_drags.drag = Some(StripDrag { released: true, ..drag });
                self.strip_drags.released = Some((Instant::now(), order));
                self.run(call, cx);
            }
            DragEnd::Stayed => self.strip_drags.drag = None,
            DragEnd::Reorder => {
                let Some((layout, metrics, tabs)) = self.strip_drags.layout.clone() else {
                    self.strip_drags.drag = None;
                    return;
                };
                let Some(item) = layout.pinned.iter().chain(&layout.open).find(|i| i.key == press.key).cloned() else {
                    self.strip_drags.drag = None;
                    return;
                };
                let lane = if item.pinned { &layout.pinned } else { &layout.open };
                let gap = if item.pinned { metrics.pin_gap } else { metrics.gap };
                let to = drop_place(lane, &layout.slots, &press.key, drag.dx, gap);
                let from = lane.iter().position(|i| i.key == press.key);
                let Some(to) = to.filter(|to| Some(*to) != from) else {
                    self.strip_drags.drag = None;
                    return;
                };
                self.strip_drags.drag = Some(StripDrag { out: false, released: true, ..drag });
                self.strip_drags.released = Some((Instant::now(), order));
                let before_id = drop_before(&tabs, lane, &press.key, to);
                self.run(Call::TabsMove { tab_id: item.tabs[0].id.clone(), before_id }, cx);
            }
        }
    }
}

/// Follows the pointer through the window while a strip tab is pressed.
pub fn strip_follow(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> AnyElement {
    let (pressed, waiting) = {
        let model = model.read(cx);
        (model.strip_drags.press.is_some(), model.strip_waiting())
    };
    if waiting {
        window.request_animation_frame();
    }
    let watch = model.clone();
    let follow = canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            if !pressed {
                return;
            }
            let moving = watch.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    let (x, y) = (f32::from(event.position.x), f32::from(event.position.y));
                    moving.update(cx, |model, cx| model.drag_strip_tab(x, y, cx));
                }
            });
            let letting_go = watch.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    let (x, y) = (f32::from(event.position.x), f32::from(event.position.y));
                    letting_go.update(cx, |model, cx| model.drop_strip_tab(x, y, cx));
                }
            });
        },
    )
    .absolute()
    .size_0();
    div().child(follow).into_any_element()
}

//! The sidebar's right edge, dragged to resize it (`ResizeEdge` in
//! `tabs/Sidebar.tsx`): it follows the pointer, snaps to the default width
//! near it and rubber-bands past the limits, ticking once at each; let go,
//! it springs back within them at the pointer's speed and the width is
//! saved. A double click puts back the default width. The rules are
//! `merlin_state::sidebar_edge`'s.

use std::time::Instant;

use gpui::{
    AnyElement, App, CursorStyle, DispatchPhase, Entity, InteractiveElement, IntoElement, MouseButton, MouseMoveEvent,
    MouseUpEvent, ParentElement, StatefulInteractiveElement, Styled, Window, canvas, div,
};
use merlin_macos::system::{Haptic, haptic};
use merlin_state::prefs::{SIDEBAR_WIDTH, SimpleKey};
use merlin_state::sidebar_edge::{EdgePlace, EdgeTick, edge_place, edge_tick, settled_width};
use merlin_theme::motion::{RUBBER_REACH, SNAP_DISTANCE, SpringAnimation, rubber_band, spring};
use merlin_theme::tokens::geometry;
use merlin_ui::style::{pt, theme};

use crate::model::WindowModel;
use crate::prefs;

/// The stretch of movement the speed at let-go is measured over, in seconds.
const SPEED_WINDOW: f64 = 0.1;
/// The spring back rests within half a point, at half a point a second.
const REST: f64 = 0.5;

#[derive(Default)]
struct Edge {
    /// The pointer's x and the width when the drag began.
    drag: Option<(f32, f64)>,
    place: EdgePlace,
    /// Recent widths shown, for the speed at let-go.
    samples: Vec<(Instant, f64)>,
    /// The width springing back within the limits.
    back: Option<(SpringAnimation, Instant)>,
}

impl Edge {
    /// Where the edge shows with the pointer at `x`, ticking at a new place.
    fn follow(&mut self, x: f32) -> Option<f64> {
        let (from, start) = self.drag?;
        let raw = start + f64::from(x - from);
        let place = edge_place(raw, SNAP_DISTANCE);
        match edge_tick(self.place, place) {
            Some(EdgeTick::Level) => haptic(Haptic::Level),
            Some(EdgeTick::Alignment) => haptic(Haptic::Alignment),
            None => {}
        }
        self.place = place;
        let (min, max, default) = SIDEBAR_WIDTH;
        // Below the minimum, yield only the two side insets. Four
        // favourite tiles and the bottom row's buttons must still fit.
        let reach = if raw < min { 2.0 * f64::from(geometry::SIDEBAR_INSET) } else { RUBBER_REACH };
        let shown = if place == EdgePlace::Default { default } else { rubber_band(raw, min, max, reach) };
        let now = Instant::now();
        self.samples.push((now, shown));
        self.samples.retain(|(t, _)| now.duration_since(*t).as_secs_f64() <= SPEED_WINDOW);
        Some(shown)
    }

    /// Points a second the edge was moving at.
    fn speed(&self) -> f64 {
        let (Some((first, from)), Some((last, to))) = (self.samples.first(), self.samples.last()) else { return 0.0 };
        let span = last.duration_since(*first).as_secs_f64();
        if span <= 0.0 { 0.0 } else { (to - from) / span }
    }
}

/// Leave room for navigation in a narrow window. A restored preference
/// remains intact until the user actually drags this window's edge.
pub(crate) fn visible_width(window: f32, preferred: f64) -> f32 {
    let available = (window - merlin_theme::tokens::new_tab::MIN_PAGE_WIDTH).max(SIDEBAR_WIDTH.0 as f32);
    (preferred as f32).min(available)
}

/// The edge, over the sidebar's right side below its header at `top`.
pub fn resize_edge(model: &Entity<WindowModel>, top: f32, width: f32, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("sidebar-resize-edge", cx, |_, _| Edge::default());
    let reduce = theme(cx).reduce_motion;
    // A spring back under way: show where it is, and save where it rests.
    let settled = state.update(cx, |edge, _| {
        let (animation, last) = edge.back.as_mut()?;
        let now = Instant::now();
        let value = animation.step(now.saturating_duration_since(*last));
        *last = now;
        Some((value, animation.done))
    });
    if let Some((width, done)) = settled {
        if done {
            state.update(cx, |edge, _| edge.back = None);
            prefs::set(cx, SimpleKey::sidebar_width, |prefs| prefs.sidebar_width = width);
        } else {
            prefs::preview_width(cx, width);
            window.request_animation_frame();
        }
    }
    // A quick click can end before the next paint. Keep the release
    // listener installed and read the live drag when each event arrives.
    let (press, reset, watch) = (state.clone(), state.clone(), state.clone());
    // A sidebar out of the window's edge stays for the length of the drag.
    let (holding, letting_go_of) = (model.clone(), model.clone());
    let follow = canvas(
        |_, _, _| (),
        move |_, _, window, cx| {
            if watch.read(cx).drag.is_some() {
                window.set_window_cursor_style(CursorStyle::ResizeLeftRight);
            }
            let moving = watch.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || !event.dragging() || moving.read(cx).drag.is_none() {
                    return;
                }
                if let Some(width) = moving.update(cx, |edge, _| edge.follow(f32::from(event.position.x)))
                    && prefs::preview_width(cx, width)
                {
                    window.refresh();
                }
            });
            let (letting_go, released) = (watch.clone(), letting_go_of.clone());
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || event.button != MouseButton::Left || letting_go.read(cx).drag.is_none() {
                    return;
                }
                released.update(cx, |model, _| model.resizing_sidebar = false);
                let shown = letting_go.update(cx, |edge, _| {
                    let x = f32::from(event.position.x);
                    // A plain click is not a request to snap to the default.
                    if edge.samples.is_empty() && edge.drag.is_some_and(|(start, _)| x == start) {
                        edge.drag = None;
                        return None;
                    }
                    let shown = edge.follow(x);
                    let speed = edge.speed();
                    edge.drag = None;
                    edge.samples.clear();
                    shown.map(|shown| (shown, speed))
                });
                let Some((shown, speed)) = shown else {
                    window.refresh();
                    return;
                };
                let rest = settled_width(shown);
                let rest = f64::from(visible_width(f32::from(window.viewport_size().width), rest));
                if reduce || shown == rest || shown > rest && rest < SIDEBAR_WIDTH.1 {
                    prefs::set(cx, SimpleKey::sidebar_width, |prefs| prefs.sidebar_width = rest);
                } else {
                    let animation = SpringAnimation::new(spring::SIDEBAR, shown, rest, speed).resting_within(REST, REST);
                    letting_go.update(cx, |edge, _| edge.back = Some((animation, Instant::now())));
                }
                window.refresh();
            });
        },
    )
    .absolute()
    .size_full();
    div()
        .id("sidebar-resize-edge")
        .role(gpui::Role::Splitter)
        .aria_label("Resize sidebar")
        .absolute()
        .top(pt(top))
        .bottom_0()
        .right(pt(-geometry::RESIZE_HANDLE / 2.0))
        .w(pt(geometry::RESIZE_HANDLE))
        .cursor(CursorStyle::ResizeLeftRight)
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            // The window's drag region under it must not move the window.
            cx.stop_propagation();
            let width = f64::from(width);
            holding.update(cx, |model, _| model.resizing_sidebar = true);
            press.update(cx, |edge, _| {
                edge.back = None;
                edge.place = EdgePlace::In;
                edge.samples.clear();
                edge.drag = Some((f32::from(event.position.x), width));
            });
            window.refresh();
        })
        .on_click(move |event, _, cx| {
            if event.click_count() == 2 {
                reset.update(cx, |edge, _| edge.back = None);
                prefs::set(cx, SimpleKey::sidebar_width, |prefs| prefs.sidebar_width = SIDEBAR_WIDTH.2);
            }
        })
        .child(follow)
        .into_any_element()
}

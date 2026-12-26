//! Dragging the items of a short list into order: pinned extensions
//! sideways, link rules up and down. Every item takes the same room. The
//! one dragged follows the pointer, the others make way, and the list
//! changes once it is let go.

use std::rc::Rc;
use std::time::Instant;

use gpui::{
    App, Bounds, DispatchPhase, ElementId, Entity, HitboxBehavior, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Window, canvas, prelude::*,
};
use merlin_theme::motion::{curve, duration};
use merlin_theme::tokens::space;

use crate::motion::use_tween;

/// Which way the list runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Along {
    Across,
    Down,
}

struct Held {
    item: usize,
    from: Point<Pixels>,
    by: f32,
    /// It has left its place, so letting it go is no click.
    moving: bool,
}

#[derive(Default)]
struct Order {
    held: Option<Held>,
    /// An item just let go, how far it was from its new place, and when.
    landed: Option<(usize, f32, Instant)>,
    /// Counts the drops: the others are where they belong at once.
    drops: usize,
    /// The last press was a drag.
    dragged: bool,
}

/// Where an item `moved` along by this much would land.
fn landing(from: usize, moved: f32, step: f32, count: usize) -> usize {
    if count == 0 || step <= 0.0 {
        return from;
    }
    let to = from as f32 + (moved / step).round();
    to.clamp(0.0, (count - 1) as f32) as usize
}

/// How many places `item` moves over for one on its way `from` a place `to` another.
fn makes_way(item: usize, from: usize, to: usize) -> f64 {
    if item > from && item <= to {
        -1.0
    } else if item < from && item >= to {
        1.0
    } else {
        0.0
    }
}

/// Told where an item was and where it goes.
type OnDrop = Rc<dyn Fn(usize, usize, &mut App)>;

/// A list whose items can be dragged.
#[derive(Clone)]
pub struct Reorder {
    id: ElementId,
    order: Entity<Order>,
    count: usize,
    step: f32,
    along: Along,
    reduce: bool,
    on_drop: OnDrop,
}

impl std::fmt::Debug for Reorder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reorder").field("id", &self.id).field("count", &self.count).finish_non_exhaustive()
    }
}

/// The state of the list `id` of `count` items, one every `step` points.
/// `on_drop` is given where an item was and where it goes.
#[allow(clippy::too_many_arguments, reason = "the list's facts, each read once")]
pub fn use_reorder(
    id: impl Into<ElementId>,
    count: usize,
    step: f32,
    along: Along,
    reduce: bool,
    on_drop: impl Fn(usize, usize, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Reorder {
    let id = id.into();
    let order = window.use_keyed_state((id.clone(), "order"), cx, |_, _| Order::default());
    // An item that went while it was held.
    if order.read(cx).held.as_ref().is_some_and(|held| held.item >= count) {
        order.update(cx, |order, _| order.held = None);
    }
    Reorder { id, order, count, step, along, reduce, on_drop: Rc::new(on_drop) }
}

impl Reorder {
    /// How far item `index` is drawn from its place, and whether it is the
    /// one being dragged.
    pub fn offset(&self, index: usize, window: &mut Window, cx: &mut App) -> (f32, bool) {
        let order = self.order.read(cx);
        let drops = order.drops;
        let held = order.held.as_ref().filter(|held| held.moving).map(|held| (held.item, held.by));
        if let Some((item, by)) = held.filter(|(item, _)| *item == index) {
            // No further than the list goes.
            let (first, last) = (-(item as f32) * self.step, (self.count - 1 - item) as f32 * self.step);
            return (by.clamp(first, last), true);
        }
        let landed = order.landed.filter(|(item, _, _)| *item == index);
        let way = held.map_or(0.0, |(item, by)| makes_way(index, item, landing(item, by, self.step, self.count)));
        let id = ElementId::Name(format!("{}-{drops}-{index}", self.id).into());
        let aside = use_tween(id, way, duration::FAST, curve::MOVE, self.reduce, window, cx) as f32 * self.step;
        let settling = landed.filter(|_| !self.reduce).map_or(0.0, |(_, rest, at)| {
            let t = at.elapsed().as_secs_f64() / duration::FAST.as_secs_f64();
            if t >= 1.0 {
                return 0.0;
            }
            window.request_animation_frame();
            rest * (1.0 - curve::MOVE.ease(t)) as f32
        });
        (aside + settling, false)
    }

    /// Over the part of item `index` it is dragged by. Clicks on what is
    /// under it still reach that; [`Self::was_drag`] tells them apart.
    pub fn grip(&self, index: usize) -> impl IntoElement + use<> {
        let (list, along) = (self.clone(), self.along);
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_: Bounds<Pixels>, hitbox, window, _| {
                let press = list.order.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left && hitbox.is_hovered(window) {
                        press.update(cx, |order, _| {
                            order.dragged = false;
                            order.held = Some(Held { item: index, from: event.position, by: 0.0, moving: false });
                        });
                    }
                });
                let follow = list.order.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture || follow.read(cx).held.as_ref().is_none_or(|held| held.item != index) {
                        return;
                    }
                    follow.update(cx, |order, cx| {
                        let Some(held) = order.held.as_mut() else { return };
                        if !event.dragging() {
                            // Let go where the window couldn't see it.
                            order.held = None;
                            cx.notify();
                            return;
                        }
                        let moved = event.position - held.from;
                        held.by = f32::from(if along == Along::Across { moved.x } else { moved.y });
                        if held.moving || held.by.abs() > space::XS {
                            held.moving = true;
                            order.dragged = true;
                            cx.notify();
                        }
                    });
                    if follow.read(cx).dragged {
                        cx.stop_propagation();
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture
                        || event.button != MouseButton::Left
                        || list.order.read(cx).held.as_ref().is_none_or(|held| held.item != index)
                    {
                        return;
                    }
                    let dropped = list.order.update(cx, |order, cx| {
                        let held = order.held.take().filter(|held| held.moving)?;
                        let to = landing(held.item, held.by, list.step, list.count);
                        let (first, last) = (-(held.item as f32) * list.step, (list.count - 1 - held.item) as f32 * list.step);
                        let rest = held.by.clamp(first, last) - (to as f32 - held.item as f32) * list.step;
                        order.landed = Some((to, rest, Instant::now()));
                        order.drops += 1;
                        cx.notify();
                        Some((held.item, to))
                    });
                    if let Some((from, to)) = dropped.filter(|(from, to)| from != to) {
                        (list.on_drop)(from, to, cx);
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }

    /// Whether the press that just ended was a drag, not a click.
    pub fn was_drag(&self, cx: &App) -> bool {
        self.order.read(cx).dragged
    }
}

/// `items` with the one at `from` moved to `to`.
pub fn moved<T: Clone>(items: &[T], from: usize, to: usize) -> Vec<T> {
    let mut items = items.to_vec();
    if from < items.len() && to < items.len() {
        let item = items.remove(from);
        items.insert(to, item);
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_lands_in_the_place_it_is_nearest() {
        assert_eq!(landing(1, 10.0, 30.0, 4), 1);
        assert_eq!(landing(1, 16.0, 30.0, 4), 2);
        assert_eq!(landing(1, -200.0, 30.0, 4), 0);
        assert_eq!(landing(1, 900.0, 30.0, 4), 3);
        assert_eq!(landing(0, 5.0, 0.0, 0), 0);
    }

    #[test]
    fn only_those_between_make_way() {
        let ways = |from, to| (0..4).map(|item| makes_way(item, from, to)).collect::<Vec<_>>();
        assert_eq!(ways(0, 2), [0.0, -1.0, -1.0, 0.0]);
        assert_eq!(ways(3, 1), [0.0, 1.0, 1.0, 0.0]);
        assert_eq!(ways(2, 2), [0.0; 4]);
    }

    #[test]
    fn a_drop_moves_one_item() {
        assert_eq!(moved(&["a", "b", "c"], 0, 2), ["b", "c", "a"]);
        assert_eq!(moved(&["a", "b", "c"], 2, 0), ["c", "a", "b"]);
        assert_eq!(moved(&["a"], 0, 3), ["a"]);
    }
}

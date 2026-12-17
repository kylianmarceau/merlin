//! Dragging a favourite tile (`FavouriteGrid.tsx`'s pan), as in Ardia. It
//! lifts and follows the pointer while the other tiles spring into the
//! places they would take. Resting on the middle of another tile for a
//! moment rings it and the tiles hold their places; let go there, the two
//! make a folder (or it joins that one's). Where it lands is
//! `merlin_state::favourite_grid`'s to say.

use std::time::Instant;

use gpui::{
    AnyElement, App, Context, DispatchPhase, Entity, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement,
    Styled, Window, canvas, div,
};
use merlin_macos::system::{Haptic, haptic};
use merlin_state::favourite_folders::{GridItem, flat_index, fold_into};
use merlin_state::favourite_grid::{GridShape, place_at};
use merlin_theme::motion::duration;
use merlin_theme::tokens::space;

use crate::model::WindowModel;
use crate::prefs;

/// The tile following the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct TileMove {
    pub id: String,
    /// The slot it was lifted from.
    pub from: usize,
    /// The slot it would take if let go now.
    pub index: usize,
    pub dx: f32,
    pub dy: f32,
}

/// The grid's drags, kept by the window.
#[derive(Default)]
pub(crate) struct TileDrags {
    press: Option<(String, f32, f32)>,
    pub moving: Option<TileMove>,
    /// The tile it rests on, and since when: it rings after a moment.
    resting: Option<(String, Instant)>,
    /// The tile it rests on long enough: let go, the two make a folder.
    pub merge: Option<String>,
    /// Where a dropped tile went, held until the engine's order catches up.
    pub held: Option<(String, usize, Instant, Vec<String>)>,
    /// The grid as last drawn: its slots and how they are laid out.
    grid: Option<(Vec<GridItem>, GridShape)>,
    /// A drag just ended on the tile: the click that follows isn't one.
    swallow_click: bool,
}

impl WindowModel {
    /// The grid as drawn, for working out where a dragged tile is.
    pub(crate) fn tile_grid(&mut self, items: Vec<GridItem>, shape: GridShape) {
        let ids: Vec<String> = items.iter().map(|i| i.id().to_owned()).collect();
        // The order caught up with a dropped tile, or it has waited long enough.
        if let Some((_, _, at, before)) = &self.tile_drags.held
            && (*before != ids || at.elapsed() >= duration::DROP_SETTLE)
        {
            self.tile_drags.held = None;
        }
        self.tile_drags.grid = Some((items, shape));
    }

    /// The slots' order as shown: the dragged tile in the slot it would take.
    pub(crate) fn tile_order(&self, ids: &[String]) -> Vec<String> {
        match (&self.tile_drags.moving, &self.tile_drags.held) {
            (Some(moving), _) => place_at(ids, &moving.id, moving.index),
            (None, Some((id, index, _, _))) => place_at(ids, id, *index),
            _ => ids.to_vec(),
        }
    }

    /// A tile pressed at (x, y) in the window.
    pub(crate) fn press_tile(&mut self, id: String, x: f32, y: f32) {
        self.tile_drags.press = Some((id, x, y));
        self.tile_drags.swallow_click = false;
    }

    /// Whether a click on a tile is the end of a drag, and not a click.
    pub(crate) fn take_tile_click(&mut self) -> bool {
        std::mem::take(&mut self.tile_drags.swallow_click)
    }

    fn drag_tile(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let Some((id, px, py)) = self.tile_drags.press.clone() else { return };
        let Some((items, shape)) = self.tile_drags.grid.clone() else { return };
        let ids: Vec<String> = items.iter().map(|i| i.id().to_owned()).collect();
        let (dx, dy) = (x - px, y - py);
        let old = match self.tile_drags.moving.clone() {
            Some(old) => old,
            None => {
                if dx.hypot(dy) <= space::XS {
                    return;
                }
                let Some(from) = ids.iter().position(|other| *other == id) else { return };
                self.close_hover_card(cx);
                TileMove { id: id.clone(), from, index: from, dx: 0.0, dy: 0.0 }
            }
        };
        let (mx, my) = shape.dragged_middle(old.from, f64::from(dx), f64::from(dy));
        // Resting on the middle of another tile: after a moment it rings, and the tiles hold their places.
        let target = shape.merge_target(&ids, mx, my, &id, self.tile_drags.merge.as_deref()).map(str::to_owned);
        if target.as_deref() != self.tile_drags.resting.as_ref().map(|(t, _)| t.as_str()) {
            self.tile_drags.resting = None;
            if self.tile_drags.merge.is_some() && self.tile_drags.merge != target {
                self.tile_drags.merge = None;
            }
            if let Some(target) = target.filter(|t| self.tile_drags.merge.as_deref() != Some(t.as_str())) {
                self.tile_drags.resting = Some((target, Instant::now()));
            }
        }
        let next = if self.tile_drags.merge.is_some() { old.from } else { shape.slot_at(mx, my, ids.len()) };
        if next != old.index {
            haptic(Haptic::Alignment);
        }
        self.tile_drags.moving = Some(TileMove { index: next, dx, dy, ..old });
        cx.notify();
    }

    /// Rings the tile rested on once the pointer has stayed a moment;
    /// returns whether it is still waiting to.
    pub(crate) fn settle_tiles(&mut self) -> bool {
        let Some((target, since)) = self.tile_drags.resting.clone() else { return false };
        if since.elapsed() < duration::CONTACT {
            return true;
        }
        self.tile_drags.resting = None;
        haptic(Haptic::Alignment);
        self.tile_drags.merge = Some(target);
        if let Some(moving) = self.tile_drags.moving.as_mut() {
            moving.index = moving.from;
        }
        false
    }

    fn drop_tile(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        if self.tile_drags.moving.is_some() {
            self.drag_tile(x, y, cx);
        }
        self.tile_drags.press = None;
        self.tile_drags.resting = None;
        let onto = self.tile_drags.merge.take();
        let Some(old) = self.tile_drags.moving.take() else { return };
        self.tile_drags.swallow_click = true;
        cx.notify();
        let Some((items, _)) = self.tile_drags.grid.clone() else { return };
        let tab_of = |id: &str| items.iter().find(|i| i.id() == id).and_then(|i| i.tabs().first().cloned());
        let Some(tab) = tab_of(&old.id) else { return };
        if let Some(onto) = onto {
            if let Some(target) = tab_of(&onto) {
                self.fold_favourite(&tab.id, &target.id, cx);
            }
            return;
        }
        if old.index == old.from {
            return;
        }
        let ids: Vec<String> = items.iter().map(|i| i.id().to_owned()).collect();
        self.tile_drags.held = Some((old.id.clone(), old.index, Instant::now(), ids));
        let Some(flat) = flat_index(&items, &old.id, old.index, &tab.id) else { return };
        if let Some(call) = self.state().move_favourite(&tab.id, flat) {
            self.run(call, cx);
        }
    }

    /// Favourite `tab_id` dropped onto `target_id`: it joins the target's
    /// folder, or the two make a new one.
    fn fold_favourite(&mut self, tab_id: &str, target_id: &str, cx: &mut Context<Self>) {
        let (Some(key), Some(target)) = (self.favourite_key(tab_id), self.favourite_key(target_id)) else { return };
        if key == target {
            return;
        }
        haptic(Haptic::Alignment);
        let (folders, session) = self.folders(cx);
        let id =
            format!("f{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis());
        prefs::set_favourite_folders(cx, fold_into(&folders, &key, &target, &id), session.as_deref());
    }
}

/// Follows the pointer through the window while a tile is pressed.
pub fn tile_follow(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> AnyElement {
    let (pressed, waiting) = model.update(cx, |model, _| (model.tile_drags.press.is_some(), model.settle_tiles()));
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
                    moving.update(cx, |model, cx| model.drag_tile(x, y, cx));
                }
            });
            let letting_go = watch.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    let (x, y) = (f32::from(event.position.x), f32::from(event.position.y));
                    letting_go.update(cx, |model, cx| model.drop_tile(x, y, cx));
                }
            });
        },
    )
    .absolute()
    .size_0();
    div().child(follow).into_any_element()
}

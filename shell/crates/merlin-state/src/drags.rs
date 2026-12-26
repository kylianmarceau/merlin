//! Tabs being dragged (`tabDragMove`, `setTabDropTarget`, `tabDragCancel`,
//! `pinDragOver`, `pinDragEnd`, `tabDragEnd` and `moveFavourite` in
//! `state/actions.ts`): out of the tabs onto the page for a split or out of
//! the window for a window of its own, up over the favourites to pin it,
//! and favourites among themselves. The shell follows the pointer; these
//! keep where the drag is and say what letting go does.

use merlin_protocol::Call;
use merlin_protocol::vocabulary::SplitSide as CallSide;

use crate::favourite_grid::{before_id_for, grid_height, over_zone, place_at};
use crate::store::{AnchorName, BrowserState};
use crate::tab_drag::{DropOutcome, DropTarget, SplitSide, TabDrag, drop_outcome};

/// A trackpad tick a drag asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    /// Something reached: the page, a drop zone, a new slot.
    Alignment,
    /// The favourites reached.
    Level,
}

/// What letting go of a dragged tab does.
#[derive(Clone, Debug, PartialEq)]
pub enum DragEnd {
    /// It is still among the tabs: theirs to reorder.
    Reorder,
    /// It leaves them: beside a pane in a split view, or for a window of its own.
    Moved(Call),
    /// Out of the tabs where nothing takes it.
    Stayed,
}

impl BrowserState {
    /// The tab `tab_id` dragged with the pointer at (x, y) in the window;
    /// `out` once it has left the tabs (outside the window always counts).
    /// Out of them the drop zone kept so far stays. Returns whether it is
    /// out, and a tick as it leaves.
    pub fn tab_drag_move(&mut self, tab_id: &str, x: f64, y: f64, out: bool) -> (bool, Option<Tick>) {
        let (width, height) = self.window_size;
        let outside = out || x < 0.0 || y < 0.0 || x > width || y > height;
        let old = self.tab_drag.as_ref().filter(|d| d.tab_id == tab_id);
        let target = old.filter(|_| outside).and_then(|d| d.target.clone());
        let tick = old.is_some_and(|d| outside && !d.out).then_some(Tick::Alignment);
        self.tab_drag = Some(TabDrag { tab_id: tab_id.to_owned(), x, y, out: outside, target });
        (outside, tick)
    }

    /// The drop zone under the dragged tab, with a tick as it reaches one.
    pub fn set_tab_drop_target(&mut self, target: Option<DropTarget>) -> Option<Tick> {
        let drag = self.tab_drag.as_mut()?;
        if drag.target == target {
            return None;
        }
        let tick = (drag.out && target.is_some()).then_some(Tick::Alignment);
        drag.target = if drag.out { target } else { None };
        tick
    }

    /// A drag that ended without being let go.
    pub fn tab_drag_cancel(&mut self) {
        self.tab_drag = None;
        self.pin_drop = None;
    }

    /// The tab dragged from the list over the favourites at (x, y): it
    /// would be pinned into the slot under the pointer. Returns whether it
    /// is over them, with a tick as it reaches them and at each new slot.
    pub fn pin_drag_over(&mut self, tab_id: &str, x: f64, y: f64) -> (bool, Option<Tick>) {
        let target = self.favourite_zone.clone().and_then(|mut zone| {
            let count = zone.slots.len() + 1;
            let grid = zone.shape(count);
            // Once the preview wraps onto a new row, keep that row in
            // reach without taking over the open tabs before a drag enters.
            if self.pin_drop.is_some() {
                zone.height = grid_height(count, zone.tile_height, zone.gap, grid.columns);
            }
            over_zone(&zone, x, y, zone.gap * 2.0).then(|| grid.slot_at(x - zone.x, y - zone.y))
        });
        let Some(index) = target else {
            self.pin_drop = None;
            return (false, None);
        };
        let old = self.pin_drop.take();
        let tick = match &old {
            Some((id, at)) if id == tab_id && *at == index => None,
            Some(_) => Some(Tick::Alignment),
            None => Some(Tick::Level),
        };
        self.pin_drop = Some((tab_id.to_owned(), index));
        (true, tick)
    }

    /// The dragged tab let go: over the favourites it is pinned into its
    /// slot, by these calls in turn; `None` when it wasn't over them.
    pub fn pin_drag_end(&mut self) -> Option<Vec<Call>> {
        let (tab_id, index) = self.pin_drop.take()?;
        self.tab_drag = None;
        let mut calls = vec![Call::TabsPin { tab_id: tab_id.clone(), pinned: true }];
        // The preview counts slots, whereas the engine orders every tab,
        // including the ones grouped into each folder.
        if let Some(next) = self.favourite_zone.as_ref().and_then(|zone| zone.slots.get(index)) {
            calls.push(Call::TabsMove { tab_id, before_id: Some(next.clone()) });
        }
        Some(calls)
    }

    /// The dragged tab let go.
    pub fn tab_drag_end(&mut self) -> DragEnd {
        let Some(drag) = self.tab_drag.take() else { return DragEnd::Reorder };
        if !drag.out {
            return DragEnd::Reorder;
        }
        let Some(snapshot) = self.snapshot.as_ref() else { return DragEnd::Stayed };
        let can_detach = !snapshot.is_popup() && snapshot.tabs.len() > 1;
        let page = self.anchors.get(&AnchorName::Page);
        match drop_outcome(drag.x, drag.y, self.window_size, page, drag.target.as_ref(), can_detach) {
            Some(DropOutcome::Split(target)) => DragEnd::Moved(Call::TabsSplit {
                tab_id: drag.tab_id,
                side: match target.side {
                    SplitSide::Left => CallSide::Left,
                    SplitSide::Right => CallSide::Right,
                },
                beside: Some(target.tab_id),
            }),
            Some(DropOutcome::Window) => DragEnd::Moved(Call::TabsDetach { tab_id: drag.tab_id }),
            None => DragEnd::Stayed,
        }
    }

    /// A favourite tile dragged to slot `index` among the tiles.
    pub fn move_favourite(&self, tab_id: &str, index: usize) -> Option<Call> {
        let tabs = &self.snapshot.as_ref()?.tabs;
        let ids: Vec<String> = tabs.iter().filter(|t| t.pinned).map(|t| t.id.clone()).collect();
        if ids.iter().position(|id| id == tab_id) == Some(index) {
            return None;
        }
        let order = place_at(&ids, tab_id, index);
        let first_open = tabs.iter().find(|t| !t.pinned).map(|t| t.id.as_str());
        Some(Call::TabsMove { tab_id: tab_id.to_owned(), before_id: before_id_for(&order, index, first_open) })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::favourite_grid::GridZone;
    use crate::geometry::Rect;
    use crate::testing;

    fn state(pinned: &[&str], open: &[&str]) -> BrowserState {
        let mut snapshot = testing::snapshot_value();
        let pin = |id: &&str| Arc::new(merlin_protocol::Tab { pinned: true, ..testing::tab(id) });
        snapshot.tabs = pinned.iter().map(pin).chain(open.iter().map(|id| Arc::new(testing::tab(id)))).collect();
        let mut state = BrowserState::default();
        state.snapshot = Some(Arc::new(snapshot));
        state.window_size = (1000.0, 700.0);
        state
    }

    #[test]
    fn a_tab_dragged_out_ticks_once_and_keeps_its_zone_until_it_comes_back() {
        let mut s = state(&[], &["a", "b"]);
        assert_eq!(s.tab_drag_move("a", 100.0, 100.0, false), (false, None));
        assert_eq!(s.tab_drag_move("a", 500.0, 100.0, true), (true, Some(Tick::Alignment)));
        let zone = DropTarget { tab_id: "b".into(), side: SplitSide::Left };
        assert_eq!(s.set_tab_drop_target(Some(zone.clone())), Some(Tick::Alignment));
        assert_eq!(s.tab_drag_move("a", 510.0, 100.0, true), (true, None));
        assert_eq!(s.tab_drag.as_ref().and_then(|d| d.target.clone()), Some(zone));
        assert_eq!(
            s.tab_drag_end(),
            DragEnd::Moved(Call::TabsSplit { tab_id: "a".into(), side: CallSide::Left, beside: Some("b".into()) })
        );
        // Back among the tabs, the list reorders it.
        s.tab_drag_move("a", 2000.0, 100.0, false);
        s.tab_drag_move("a", 100.0, 100.0, false);
        assert_eq!(s.tab_drag_end(), DragEnd::Reorder);
    }

    #[test]
    fn out_of_the_window_a_tab_gets_a_window_of_its_own_unless_it_is_the_only_one() {
        let mut s = state(&[], &["a", "b"]);
        s.tab_drag_move("a", -20.0, 100.0, false);
        assert_eq!(s.tab_drag_end(), DragEnd::Moved(Call::TabsDetach { tab_id: "a".into() }));
        let mut alone = state(&[], &["a"]);
        alone.tab_drag_move("a", -20.0, 100.0, false);
        assert_eq!(alone.tab_drag_end(), DragEnd::Stayed);
        // Out of the tabs onto the page, it leaves too.
        s.anchors.insert(AnchorName::Page, Rect { x: 200.0, y: 50.0, width: 800.0, height: 650.0 });
        s.tab_drag_move("b", 600.0, 300.0, true);
        assert_eq!(s.tab_drag_end(), DragEnd::Moved(Call::TabsDetach { tab_id: "b".into() }));
    }

    #[test]
    fn a_row_can_land_on_the_new_row_only_after_entering_the_grid() {
        let mut s = state(&["p1", "p2", "p3", "p4"], &["a"]);
        s.favourite_zone = Some(GridZone {
            x: 0.0,
            y: 0.0,
            width: 238.0,
            height: 45.0,
            gap: 6.0,
            tile_height: 45.0,
            adaptive: true,
            rows: false,
            slots: Arc::from(["p1".into(), "p2".into(), "p3".into(), "p4".into()]),
        });
        assert_eq!(s.pin_drag_over("a", 160.0, 73.0), (false, None));
        assert_eq!(s.pin_drag_over("a", 160.0, 22.0), (true, Some(Tick::Level)));
        assert_eq!(s.pin_drag_over("a", 160.0, 73.0), (true, Some(Tick::Alignment)));
        assert_eq!(s.pin_drop, Some(("a".into(), 4)));
        assert_eq!(s.pin_drag_end(), Some(vec![Call::TabsPin { tab_id: "a".into(), pinned: true }]));
    }

    #[test]
    fn a_row_dropped_after_a_folder_lands_before_the_next_visible_pin() {
        let mut s = state(&["p1", "p2", "p3"], &["a"]);
        s.favourite_zone = Some(GridZone {
            x: 0.0,
            y: 0.0,
            width: 238.0,
            height: 45.0,
            gap: 6.0,
            tile_height: 45.0,
            adaptive: true,
            rows: false,
            slots: Arc::from(["p1".into(), "p3".into()]),
        });
        assert_eq!(s.pin_drag_over("a", 119.0, 22.0), (true, Some(Tick::Level)));
        assert_eq!(s.pin_drop, Some(("a".into(), 1)));
        assert_eq!(
            s.pin_drag_end(),
            Some(vec![
                Call::TabsPin { tab_id: "a".into(), pinned: true },
                Call::TabsMove { tab_id: "a".into(), before_id: Some("p3".into()) },
            ])
        );
    }

    #[test]
    fn over_the_favourites_a_row_is_pinned_into_the_slot_under_it() {
        let mut s = state(&["p1", "p2"], &["a", "b"]);
        s.favourite_zone = Some(GridZone {
            x: 10.0,
            y: 50.0,
            width: 170.0,
            height: 50.0,
            gap: 8.0,
            tile_height: 50.0,
            adaptive: false,
            rows: false,
            slots: Arc::from(["p1".into(), "p2".into()]),
        });
        assert_eq!(s.pin_drag_over("a", 300.0, 300.0), (false, None));
        assert_eq!(s.pin_drag_over("a", 15.0, 60.0), (true, Some(Tick::Level)));
        assert_eq!(s.pin_drag_over("a", 15.0, 60.0), (true, None));
        assert_eq!(
            s.pin_drag_end(),
            Some(vec![
                Call::TabsPin { tab_id: "a".into(), pinned: true },
                Call::TabsMove { tab_id: "a".into(), before_id: Some("p1".into()) },
            ])
        );
        assert_eq!(s.pin_drag_end(), None);
        assert_eq!(s.move_favourite("p2", 0), Some(Call::TabsMove { tab_id: "p2".into(), before_id: Some("p1".into()) }));
        assert_eq!(s.move_favourite("p1", 0), None);
    }
}

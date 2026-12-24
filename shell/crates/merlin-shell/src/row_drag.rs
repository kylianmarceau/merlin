//! Dragging a row of the sidebar's list (`TabRow.tsx`'s pan and
//! `Sidebar.tsx`'s list drag), as in Ardia. Up or down it lifts into a card
//! that follows the pointer while the rows it passes slide aside, and
//! springs into its place when let go. Resting squarely on another row for a
//! moment rings that row; let go there, the two make a group (or it joins
//! that row's). Up over the favourites it would be pinned; to the right onto
//! the page it goes beside a pane in a split view or to a window of its own.
//! Where it goes is `merlin_state`'s (`tab_drag`, `drags`) to say.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use gpui::{
    AnyElement, App, Context, DispatchPhase, Entity, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent, Styled, Window,
    canvas,
};
use merlin_macos::system::{Haptic, haptic};
use merlin_protocol::Call;
use merlin_state::drags::{DragEnd, Tick};
use merlin_state::link_drop::LinkDrop;
use merlin_state::store::BrowserState;
use merlin_state::tab_drag::{ListDrag, contact_row, reorder_target, row_target};
use merlin_theme::motion::{duration, spring};
use merlin_theme::tokens::{geometry, space};
use merlin_ui::motion::SpringValue;

use crate::model::WindowModel;
use crate::prefs;

/// One row's height in the list, for turning a drag into a number of places.
pub const ROW_STEP: f32 = geometry::TAB_ROW + geometry::TAB_ROW_GAP;

/// A row pressed, not yet dragged far enough to lift.
#[derive(Clone, Debug)]
struct Press {
    tab_id: String,
    x: f32,
    y: f32,
}

/// The row following the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct Lifted {
    pub tab_id: String,
    /// How far it has moved down the list.
    pub dy: f32,
    /// Over the favourites: its tile stands in for it there.
    pub pinning: bool,
}

/// The list's drags, kept by the window.
#[derive(Default)]
pub(crate) struct RowDrags {
    press: Option<Press>,
    pub lifted: Option<Lifted>,
    /// Let go, and springing into its place over the other rows.
    landing: Option<String>,
    /// The places the dragged row would move if let go now, and the list's
    /// order when it was worked out.
    list: Option<(ListDrag, Vec<String>)>,
    /// Let go: the row holds its new place until the order catches up.
    settling: Option<Instant>,
    /// Grouping on contact: (dragged, rested on).
    pub contact: Option<(String, String)>,
    resting: Option<(String, usize, Instant)>,
    shifts: HashMap<String, SpringValue>,
    /// A tab dropped on one with no group: it joins the group that one gets.
    joining: Option<(String, String, Instant)>,
    /// A link dropped on the list, until its tab rests at the end.
    link: Option<(LinkDrop, Instant)>,
}

fn tick(kind: Option<Tick>) {
    match kind {
        Some(Tick::Alignment) => haptic(Haptic::Alignment),
        Some(Tick::Level) => haptic(Haptic::Level),
        None => {}
    }
}

impl WindowModel {
    /// The open rows' ids in order, as places in the list: rows in a folded
    /// group aren't on screen, so they don't count.
    pub(crate) fn open_ids(&self) -> Vec<String> {
        let Some(snapshot) = self.snapshot() else { return Vec::new() };
        let folded: HashSet<&str> = snapshot.groups.iter().flatten().filter(|g| g.collapsed).map(|g| g.id.as_str()).collect();
        snapshot
            .tabs
            .iter()
            .filter(|t| !t.pinned)
            .filter(|t| {
                t.group.as_deref().is_none_or(|g| !folded.contains(&g)) || snapshot.active_tab_id.as_deref() == Some(&t.id)
            })
            .map(|t| t.id.clone())
            .collect()
    }

    /// A row pressed at (x, y) in the window.
    pub(crate) fn press_row(&mut self, tab_id: String, x: f32, y: f32) {
        self.row_drags.press = Some(Press { tab_id, x, y });
    }

    /// A drag moves the rows itself: they slide aside for the one lifted,
    /// and keep those places until the list's order catches up.
    pub(crate) fn rows_held(&self) -> bool {
        self.row_drags.lifted.is_some() || self.row_drags.list.is_some() || self.row_drags.settling.is_some()
    }

    pub(crate) fn row_pressed(&self) -> bool {
        self.row_drags.press.is_some()
    }

    /// The pointer at (x, y) with a row pressed.
    fn drag_row(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let Some(press) = self.row_drags.press.clone() else { return };
        let (dx, dy) = (x - press.x, y - press.y);
        if self.row_drags.lifted.is_none() {
            if dx.hypot(dy) <= space::XS {
                return;
            }
            self.close_hover_card(cx);
        }
        let id = press.tab_id;
        let width = crate::resize_edge::visible_width(self.state().window_size.0 as f32, prefs::sidebar_width(cx));
        let out = x > width + geometry::TEAR_OFF;
        let (x, y) = (f64::from(x), f64::from(y));
        let mut ticks = Vec::new();
        let mut outside = false;
        let mut pinning = false;
        self.update_state(cx, |state| {
            let (gone, left) = state.tab_drag_move(&id, x, y, out);
            outside = gone;
            ticks.push(left);
            if !outside {
                let (over, reached) = state.pin_drag_over(&id, x, y);
                pinning = over;
                ticks.push(reached);
            }
        });
        ticks.into_iter().for_each(tick);
        self.row_drags.lifted = Some(Lifted { tab_id: id.clone(), dy: if outside { 0.0 } else { dy }, pinning });
        let still = outside || pinning;
        self.row_steps(&id, (!still).then_some(f64::from(dy / ROW_STEP)));
        cx.notify();
    }

    /// The pointer let go at (x, y).
    fn drop_row(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let Some(press) = self.row_drags.press.clone() else { return };
        if self.row_drags.lifted.is_none() {
            self.row_drags.press = None;
            return;
        }
        // Where it was let go counts as its last move.
        self.drag_row(x, y, cx);
        self.row_drags.press = None;
        let Some(lifted) = self.row_drags.lifted.take() else { return };
        let id = press.tab_id;
        let dy = y - press.y;
        // The lifted row springs on from where it was let go.
        let from = if lifted.pinning { 0.0 } else { dy };
        self.row_drags.shifts.insert(id.clone(), SpringValue::at(spring::SNAPPY, f64::from(from)));
        self.row_drags.landing = Some(id.clone());
        let mut pinned = None;
        let mut end = DragEnd::Stayed;
        self.update_state(cx, |state| {
            pinned = state.pin_drag_end();
            if pinned.is_none() {
                end = state.tab_drag_end();
            }
        });
        if let Some(calls) = pinned {
            self.cancel_list_drag();
            for call in calls {
                if !self.run(call, cx) {
                    break;
                }
            }
            return;
        }
        match end {
            DragEnd::Reorder => self.reorder_row(&id, (dy / ROW_STEP).round() as isize, cx),
            DragEnd::Moved(call) => {
                self.cancel_list_drag();
                self.run(call, cx);
            }
            DragEnd::Stayed => {
                self.cancel_list_drag();
            }
        }
        cx.notify();
    }

    /// Escape while a tab is dragged: it goes back to where it came from.
    pub(crate) fn cancel_drags(&mut self, cx: &mut Context<Self>) -> bool {
        // Each is asked, so nothing is left held.
        let ended = [self.cancel_row_drag(), self.cancel_strip_drag(), self.cancel_tile_drag()].contains(&true);
        if ended {
            self.update_state(cx, BrowserState::tab_drag_cancel);
        }
        ended
    }

    /// The lifted row springs back from where it is, and the pointer lets go of it.
    fn cancel_row_drag(&mut self) -> bool {
        let Some(lifted) = self.row_drags.lifted.take() else { return false };
        self.row_drags.press = None;
        let from = if lifted.pinning { 0.0 } else { lifted.dy };
        self.row_drags.shifts.insert(lifted.tab_id.clone(), SpringValue::at(spring::SNAPPY, f64::from(from)));
        self.row_drags.landing = Some(lifted.tab_id);
        self.cancel_list_drag();
        true
    }

    fn cancel_list_drag(&mut self) {
        self.row_drags.list = None;
        self.row_drags.resting = None;
        self.row_drags.contact = None;
    }

    /// The places the dragged row would move if let go now. Outside the
    /// list or over favourites the rows return to their resting places.
    fn row_steps(&mut self, id: &str, at: Option<f64>) {
        let ids = self.open_ids();
        let Some(from) = ids.iter().position(|other| other == id) else {
            self.cancel_list_drag();
            return;
        };
        let moved = at.unwrap_or_default().round() as isize;
        let steps = moved.clamp(-(from as isize), (ids.len() - 1 - from) as isize);
        if let Some((old, _)) = &self.row_drags.list
            && old.tab_id == id
            && old.steps != steps
        {
            haptic(Haptic::Alignment);
        }
        self.row_rests(id, at, from, &ids);
        self.row_drags.list = Some((ListDrag { tab_id: id.to_owned(), from, steps }, ids));
        self.row_drags.settling = None;
    }

    /// Where the dragged row is, in rows from its start, for grouping on
    /// contact; `None` once it leaves the list.
    fn row_rests(&mut self, id: &str, at: Option<f64>, from: usize, ids: &[String]) {
        let held = self.row_drags.contact.as_ref().filter(|(dragged, _)| dragged == id);
        let index = at.and_then(|at| {
            let resting_on = ids.get((from as isize + at.round() as isize).max(0) as usize);
            contact_row(from, at, ids.len(), held.is_some_and(|(_, target)| Some(target) == resting_on))
        });
        let Some(index) = index else {
            self.row_drags.resting = None;
            self.row_drags.contact = None;
            return;
        };
        if self.row_drags.resting.as_ref().is_some_and(|(tab, at, _)| tab == id && *at == index) {
            return;
        }
        if self.row_drags.contact.as_ref().is_some_and(|(_, target)| ids.get(index) != Some(target)) {
            self.row_drags.contact = None;
        }
        self.row_drags.resting = Some((id.to_owned(), index, Instant::now()));
    }

    fn reorder_row(&mut self, id: &str, moved: isize, cx: &mut Context<Self>) {
        self.row_drags.resting = None;
        if let Some((dragged, target)) = self.row_drags.contact.take().filter(|(dragged, _)| dragged == id) {
            self.row_drags.list = None;
            self.group_on_contact(dragged, target, cx);
            return;
        }
        let Some((_, before_id)) = reorder_target(&self.open_ids(), id, moved) else {
            self.row_drags.list = None;
            return;
        };
        self.row_drags.settling = Some(Instant::now());
        self.run(Call::TabsMove { tab_id: id.to_owned(), before_id }, cx);
    }

    /// A tab dropped onto another, as in Ardia: it joins that tab's group,
    /// or the two make a new one.
    fn group_on_contact(&mut self, tab_id: String, target: String, cx: &mut Context<Self>) {
        let group = self.snapshot().and_then(|s| s.tabs.iter().find(|t| t.id == target)?.group.clone());
        if let Some(group_id) = group {
            self.run(Call::TabsGroup { tab_id, group_id: Some(group_id), title: None }, cx);
            return;
        }
        if self.run(Call::TabsGroup { tab_id: target.clone(), group_id: None, title: None }, cx) {
            self.row_drags.joining = Some((tab_id, target, Instant::now()));
        }
    }

    /// Once the tab dropped on gets its group, the dropped tab joins it.
    pub(crate) fn finish_joining(&mut self, cx: &mut Context<Self>) {
        let Some((tab_id, target, since)) = self.row_drags.joining.clone() else { return };
        if since.elapsed() > merlin_protocol::client::REQUEST_TIMEOUT {
            self.row_drags.joining = None;
            return;
        }
        let group = self.snapshot().and_then(|s| s.tabs.iter().find(|t| t.id == target)?.group.clone());
        if let Some(group_id) = group {
            self.row_drags.joining = None;
            self.run(Call::TabsGroup { tab_id, group_id: Some(group_id), title: None }, cx);
        }
    }

    /// A link dropped on the list opens as its last tab, behind the page.
    pub(crate) fn open_dropped_link(&mut self, url: &str, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot().cloned() else { return };
        let (call, drop) = LinkDrop::open(url, &snapshot);
        haptic(Haptic::Alignment);
        if self.run(call, cx) {
            self.row_drags.link = Some((drop, Instant::now()));
            self.finish_link_drop(cx);
        }
    }

    /// Once a dropped link's tab is open, it leaves any group it was opened into.
    pub(crate) fn finish_link_drop(&mut self, cx: &mut Context<Self>) {
        let Some((drop, since)) = &self.row_drags.link else { return };
        let calls = self.snapshot().and_then(|snapshot| drop.settle(snapshot));
        if calls.is_none() && since.elapsed() <= merlin_protocol::client::REQUEST_TIMEOUT {
            return;
        }
        self.row_drags.link = None;
        for call in calls.into_iter().flatten() {
            self.run(call, cx);
        }
    }

    /// The list as it draws: a contact made by resting long enough, a drop
    /// whose order has arrived or never came. True while something moves
    /// on its own and another frame is wanted.
    fn settle_rows(&mut self, order: &[String]) -> bool {
        let drags = &mut self.row_drags;
        let caught_up = drags.list.as_ref().is_some_and(|(_, seen)| seen.as_slice() != order);
        let stale = drags.settling.is_some_and(|at| at.elapsed() >= duration::DROP_SETTLE);
        if caught_up || stale {
            drags.list = None;
            drags.settling = None;
            if caught_up {
                // The rows show the new order by layout now: the shifts go at once.
                drags.shifts.values_mut().for_each(|shift| shift.jump(0.0));
            }
        }
        if let Some((id, index, since)) = drags.resting.clone()
            && drags.contact.as_ref().is_none_or(|(dragged, _)| *dragged != id)
            && since.elapsed() >= duration::CONTACT
            && let Some(target) = order.get(index)
        {
            haptic(Haptic::Alignment);
            drags.contact = Some((id, target.to_owned()));
        }
        (drags.resting.is_some() && drags.contact.is_none()) || drags.settling.is_some()
    }
}

/// How a row of the list draws while rows are dragged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RowPlace {
    /// Down from its place in the layout.
    pub offset: f32,
    /// It follows the pointer.
    pub lifted: bool,
    /// Let go, it springs into its place, still over the others.
    pub landing: bool,
    pub pinning: bool,
    /// Grouping on contact: it rests on another (`dragged`), or another rests on it.
    pub dragged_contact: bool,
    pub target_contact: bool,
}

/// Each row's place this frame, and the listeners that follow a pressed
/// row until it is let go.
pub fn row_places(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> (HashMap<String, RowPlace>, AnyElement) {
    let reduce = merlin_ui::style::theme(cx).reduce_motion;
    let (places, moving) = model.update(cx, |model, _| {
        let drags = &model.row_drags;
        // A press still needs the mouse listeners below. No row needs a
        // spring or a place until a drag starts, or after it settles.
        if drags.lifted.is_none()
            && drags.list.is_none()
            && drags.settling.is_none()
            && drags.resting.is_none()
            && drags.contact.is_none()
            && drags.shifts.is_empty()
        {
            return (HashMap::new(), false);
        }
        let ids = model.open_ids();
        let mut moving = model.settle_rows(&ids);
        let drags = &mut model.row_drags;
        let list = drags.list.as_ref().filter(|_| drags.contact.is_none()).map(|(drag, _)| drag);
        let now = Instant::now();
        let mut places = HashMap::new();
        for (index, id) in ids.into_iter().enumerate() {
            let target = row_target(list, index, drags.settling.is_some()) as f32 * ROW_STEP;
            let following = drags.lifted.as_ref().filter(|l| l.tab_id == id);
            let dragged_contact = drags.contact.as_ref().is_some_and(|(dragged, _)| *dragged == id);
            let target_contact = drags.contact.as_ref().is_some_and(|(_, target)| *target == id);
            if target == 0.0 && following.is_none() && !dragged_contact && !target_contact && !drags.shifts.contains_key(&id) {
                continue;
            }
            let shift = drags.shifts.entry(id.clone()).or_insert_with(|| SpringValue::at(spring::SNAPPY, 0.0));
            if reduce {
                shift.jump(f64::from(target));
            } else {
                shift.aim(f64::from(target));
            }
            let value = shift.tick(now) as f32;
            moving |= shift.moving();
            places.insert(
                id.clone(),
                RowPlace {
                    offset: following.map_or(value, |l| l.dy),
                    lifted: following.is_some(),
                    landing: following.is_none() && shift.moving() && drags.landing.as_ref() == Some(&id),
                    pinning: following.is_some_and(|l| l.pinning),
                    dragged_contact,
                    target_contact,
                },
            );
        }
        if !places.values().any(|place: &RowPlace| place.landing) {
            drags.landing = None;
        }
        drags.shifts.retain(|id, shift| (shift.moving() || shift.value() != 0.0) && places.contains_key(id));
        (places, moving)
    });
    if moving {
        window.request_animation_frame();
    }
    let follow = follow_drag(model, WindowModel::row_pressed, WindowModel::drag_row, WindowModel::drop_row);
    (places, follow)
}

type DragHandler = fn(&mut WindowModel, f32, f32, &mut Context<WindowModel>);

/// A press and its release can both arrive before the next paint. Check
/// the live press at dispatch, including on the very first move. The
/// listener itself must not consume a layout slot in the list of rows.
pub(crate) fn follow_drag(
    model: &Entity<WindowModel>,
    pressed: fn(&WindowModel) -> bool,
    drag: DragHandler,
    release: DragHandler,
) -> AnyElement {
    let model = model.clone();
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let moving = model.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.dragging() && pressed(moving.read(cx)) {
                    let (x, y) = (f32::from(event.position.x), f32::from(event.position.y));
                    moving.update(cx, |model, cx| drag(model, x, y, cx));
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left && pressed(model.read(cx)) {
                    let (x, y) = (f32::from(event.position.x), f32::from(event.position.y));
                    model.update(cx, |model, cx| release(model, x, y, cx));
                }
            });
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}

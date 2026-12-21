//! Where the tabs across the top go (`tabs/stripLayout.ts`): plain
//! arithmetic over the tabs, groups and the room there is, tested without a
//! window. Every tab takes one cell; a split view's tabs are one item of two
//! cells, side by side, that shows and moves as one, as in Ardia.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

use merlin_protocol::{Snapshot, Tab, TabGroup};
use smallvec::SmallVec;

use crate::splits::tab_slices;

/// A cell's place along the strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub x: f32,
    pub width: f32,
}

/// A group's chip at `x`, and where its shown tabs end.
#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    pub group: TabGroup,
    pub x: f32,
    pub width: f32,
    pub end: f32,
}

/// One tab, or the tabs of a split view, which show and move as one.
#[derive(Clone, Debug, PartialEq)]
pub struct StripItem {
    pub key: String,
    pub tabs: SmallVec<[Arc<Tab>; 2]>,
    pub pinned: bool,
}

impl StripItem {
    /// Whether the item holds the tab `id`.
    pub fn holds(&self, id: Option<&str>) -> bool {
        id.is_some_and(|id| self.tabs.iter().any(|t| t.id == id))
    }
}

/// The strip's sizes.
#[derive(Clone, Copy, Debug)]
pub struct StripMetrics {
    /// A tab's widest and narrowest widths, the active tab's wider minimum,
    /// and the fixed width of a pinned tab.
    pub tab: f32,
    pub floor: f32,
    pub active: f32,
    pub icon: f32,
    /// Between open cells, between pinned cells, and between the dock and open tabs.
    pub gap: f32,
    pub pin_gap: f32,
    pub dock_gap: f32,
    /// The room kept after the tabs for the New Tab button.
    pub trailing: f32,
    pub chip_width: fn(&TabGroup) -> f32,
}

/// Where everything in the strip goes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StripLayout {
    /// Each shown tab's cell.
    pub slots: HashMap<String, Slot>,
    pub chips: Vec<Chip>,
    /// The shown items in order: pinned ones, then the rest.
    pub pinned: Vec<StripItem>,
    pub open: Vec<StripItem>,
    /// How many cells the open tabs show, and how many their width was
    /// shared between (to hold it after a close).
    pub count: usize,
    pub cells: usize,
    /// Where the tabs end, and the pinned ones.
    pub end: f32,
    pub pinned_end: f32,
    /// The tabs are wider than the lane, which scrolls.
    pub scrolls: bool,
    /// The lane's width: the room less the New Tab button's.
    pub lane: f32,
}

/// One measured strip, shared by drawing and drag hit testing. Keep just
/// the tab order alive for drops, not the snapshot's other window data.
#[derive(Debug)]
pub struct StripFrame {
    pub layout: StripLayout,
    pub tabs: Vec<Arc<Tab>>,
    source: Weak<Snapshot>,
    room: f32,
    hold: usize,
    metrics: &'static StripMetrics,
}

impl StripFrame {
    /// Hover, scrolling and animations redraw the same immutable snapshot.
    /// A lifted tab temporarily leaves the lane and needs its own layout.
    pub fn measure(
        previous: Option<&Arc<Self>>,
        snapshot: &Arc<Snapshot>,
        room: f32,
        metrics: &'static StripMetrics,
        hold: usize,
        without: Option<&str>,
    ) -> Arc<Self> {
        let source = if without.is_none() { Arc::downgrade(snapshot) } else { Weak::new() };
        if without.is_none()
            && let Some(previous) = previous
            && previous.source.ptr_eq(&source)
            && previous.room == room
            && previous.hold == hold
            && std::ptr::eq(previous.metrics, metrics)
        {
            return previous.clone();
        }
        let layout = layout_strip(
            &snapshot.tabs,
            snapshot.groups.as_deref().unwrap_or_default(),
            snapshot.active_tab_id.as_deref(),
            room,
            metrics,
            without,
            hold,
        );
        Arc::new(Self { layout, tabs: snapshot.tabs.clone(), source, room, hold, metrics })
    }
}

/// The tabs as items: a split view's tabs together, every other tab alone.
pub fn strip_items(tabs: &[Arc<Tab>]) -> Vec<StripItem> {
    let mut items = Vec::with_capacity(tabs.len());
    items.extend(tab_slices(tabs).map(|unit| StripItem {
        key: if unit.len() > 1 { format!("split:{}", unit[0].split.as_deref().unwrap_or_default()) } else { unit[0].id.clone() },
        pinned: unit[0].pinned,
        tabs: unit.iter().cloned().collect(),
    }));
    items
}

/// An item's place: from its first cell to the end of its last.
pub fn item_slot(item: &StripItem, slots: &HashMap<String, Slot>) -> Option<Slot> {
    let first = slots.get(&item.tabs.first()?.id)?;
    let last = slots.get(&item.tabs.last()?.id)?;
    Some(Slot { x: first.x, width: last.x + last.width - first.x })
}

/// Where each tab sits in a lane `room` wide, as in Dia: pinned tabs as
/// icons, then the rest sharing the width, each group led by its chip. A
/// collapsed group shows only its chip (and the item with the active tab).
/// Crowded, the active tab keeps a wider minimum than the others; past the
/// point where they reach their own minimum they stop shrinking and the
/// lane scrolls. `hold` shares the width between at least that many cells,
/// so after a close the tabs keep their widths (and the next × comes under
/// the pointer) until the pointer leaves. `without` leaves an item out, as
/// when it has been dragged out of the tabs, so the others close up.
pub fn layout_strip(
    tabs: &[Arc<Tab>],
    groups: &[TabGroup],
    active_id: Option<&str>,
    room: f32,
    m: &StripMetrics,
    without: Option<&str>,
    hold: usize,
) -> StripLayout {
    let mut slots = HashMap::new();
    let mut chips: Vec<Chip> = Vec::new();
    let mut open = strip_items(tabs);
    if let Some(key) = without {
        open.retain(|i| i.key != key);
    }
    let pinned: Vec<_> = open.extract_if(.., |i| i.pinned).collect();
    let mut cursor = 0.0;
    for tab in pinned.iter().flat_map(|i| &i.tabs) {
        slots.insert(tab.id.clone(), Slot { x: cursor, width: m.icon });
        cursor += m.icon + m.pin_gap;
    }
    let pinned_end = if cursor > 0.0 { cursor - m.pin_gap } else { 0.0 };
    let start = if pinned_end > 0.0 { pinned_end + m.dock_gap } else { 0.0 };
    let mut by_id = HashMap::with_capacity(groups.len());
    for group in groups {
        by_id.entry(group.id.as_str()).or_insert((group, false));
    }
    let mut count = 0;
    let mut active_cells = 0;
    let mut chip_room = 0.0;
    for item in &open {
        let active = item.holds(active_id);
        if let Some(id) = item.tabs[0].group.as_deref()
            && let Some((group, counted)) = by_id.get_mut(id)
        {
            if !*counted {
                chip_room += (m.chip_width)(group) + m.gap;
                *counted = true;
            }
            if group.collapsed && !active {
                continue;
            }
        }
        if active {
            active_cells = item.tabs.len();
        }
        count += item.tabs.len();
    }
    slots.reserve(count);
    let lane = (room - m.trailing).max(0.0);
    let available = (lane - start - chip_room).max(0.0);
    let shared = count.max(hold);
    let share = |space: f32, n: usize| if n > 0 { ((space - m.gap * (n as f32 - 1.0)) / n as f32).floor() } else { m.tab };
    let mut width = m.tab.min(share(available, shared));
    // The active tab's cells keep their wider minimum; the others share what is left.
    let active_width = m.active.max(width);
    if active_cells > 0 && width < active_width && shared > active_cells {
        width = m.tab.min(
            ((available - m.active * active_cells as f32 - m.gap * (shared as f32 - 1.0)) / (shared - active_cells) as f32)
                .floor(),
        );
    }
    let width = m.floor.max(width);
    cursor = start;
    let mut chip: Option<usize> = None;
    // Visit hidden items for their chips, retaining only the items drawn.
    // No per-item search through the visible list or second copy of it.
    open.retain(|item| {
        let group = item.tabs[0].group.as_deref().and_then(|id| by_id.get(id)).map(|&(group, _)| group);
        match group {
            Some(group) if chip.is_none_or(|c| chips[c].group.id != group.id) => {
                let w = (m.chip_width)(group);
                chips.push(Chip { group: group.clone(), x: cursor, width: w, end: cursor + w });
                chip = Some(chips.len() - 1);
                cursor += w + m.gap;
            }
            Some(_) => {}
            None => chip = None,
        }
        let active = item.holds(active_id);
        if !active && group.is_some_and(|g| g.collapsed) {
            return false;
        }
        let w = if active { active_width } else { width };
        for tab in &item.tabs {
            slots.insert(tab.id.clone(), Slot { x: cursor, width: w });
            cursor += w + m.gap;
        }
        if let Some(c) = chip {
            chips[c].end = cursor - m.gap;
        }
        true
    });
    // A window with only pinned tabs or a large collapsed group can have
    // very few open items. Avoid retaining the staging space for all tabs.
    if open.capacity() > 2 * open.len() {
        open.shrink_to_fit();
    }
    let end = if cursor > start { cursor - m.gap } else { pinned_end };
    StripLayout { slots, chips, pinned, open, count, cells: shared, end, pinned_end, scrolls: end > lane, lane }
}

/// Where a dragged item lands among the other items of its lane after
/// moving `dx`: the number of them it goes after. It moves a cell at a time,
/// and only ever between items, never into a split. `None`: it isn't there.
pub fn drop_place(lane: &[StripItem], slots: &HashMap<String, Slot>, key: &str, dx: f32, gap: f32) -> Option<usize> {
    let from = lane.iter().position(|i| i.key == key)?;
    let first = slots.get(&lane[from].tabs[0].id)?;
    let before: usize = lane[..from].iter().map(|i| i.tabs.len()).sum();
    let wanted = before as f32 + dx / (first.width + gap);
    let mut others = lane.iter().filter(|i| i.key != key);
    let (mut best, mut best_distance, mut at) = (0, f32::INFINITY, 0usize);
    for place in 0..lane.len() {
        let distance = (at as f32 - wanted).abs();
        if distance < best_distance {
            best = place;
            best_distance = distance;
        }
        at += others.next().map_or(0, |i| i.tabs.len());
    }
    Some(best)
}

/// The lane's cells with the dragged item at `place` and the others
/// closing up around it.
pub fn reflow(lane: &[StripItem], slots: &HashMap<String, Slot>, key: &str, place: usize) -> HashMap<String, Slot> {
    let Some(dragged) = lane.iter().find(|i| i.key == key) else { return slots.clone() };
    let cells = lane.iter().flat_map(|i| &i.tabs);
    let others = lane.iter().filter(|i| i.key != key);
    let order = others.clone().take(place).chain(std::iter::once(dragged)).chain(others.skip(place));
    let mut next = slots.clone();
    for (tab, cell) in order.flat_map(|i| &i.tabs).zip(cells) {
        let (Some(to), Some(from)) = (next.get_mut(&tab.id), slots.get(&cell.id)) else { return slots.clone() };
        *to = *from;
    }
    next
}

/// The tab a dragged item dropped at `place` goes before (`None`: the
/// end), as Chromium's order counts it.
pub fn drop_before(tabs: &[Arc<Tab>], lane: &[StripItem], key: &str, place: usize) -> Option<String> {
    let dragged = lane.iter().find(|i| i.key == key)?;
    let mut others = lane.iter().filter(|i| i.key != key);
    if let Some(next) = others.clone().nth(place) {
        return Some(next.tabs[0].id.clone());
    }
    // Last in its lane: before whatever follows the lane.
    let mut rest = tabs.iter().filter(|t| !dragged.tabs.iter().any(|d| d.id == t.id));
    let last = others.next_back()?.tabs.last()?;
    rest.find(|t| t.id == last.id)?;
    rest.next().map(|t| t.id.clone())
}

/// A strip item being dragged (`TabStrip.tsx`'s `Drag`): `dx` along the
/// strip; `out` once it has left the tabs for the page; `released` once let
/// go, waiting for the browser's new order.
#[derive(Clone, Debug, PartialEq)]
pub struct StripDrag {
    pub key: String,
    /// The tab under the pointer: one side of a split.
    pub tab_id: String,
    pub dx: f32,
    pub out: bool,
    pub released: bool,
}

impl StripDrag {
    /// Whether the item follows the pointer, rather than resting in a place.
    pub fn following(&self) -> bool {
        !self.released && !self.out
    }

    /// The item pulled out of the tabs whole, so the others close up behind
    /// it: a tab, not a split, whose side stays in its split until it lands.
    pub fn lifted<'a>(&self, full: &'a StripLayout) -> Option<&'a StripItem> {
        let item = full.pinned.iter().chain(&full.open).find(|i| i.key == self.key)?;
        (self.out && item.tabs.len() == 1).then_some(item)
    }
}

/// Where each tab is drawn while `drag` goes on, by tab ID, with the place
/// the dragged item would drop at among its lane's others. `full` is the
/// strip with every tab, `layout` without a lifted one.
pub fn drag_slots<'a>(
    full: &StripLayout,
    layout: &'a StripLayout,
    drag: Option<&StripDrag>,
    m: &StripMetrics,
) -> (Cow<'a, HashMap<String, Slot>>, Option<usize>) {
    let mut slots = Cow::Borrowed(&layout.slots);
    let Some(drag) = drag else { return (slots, None) };
    let moving = (!drag.out).then(|| layout.pinned.iter().chain(&layout.open).find(|i| i.key == drag.key)).flatten();
    let mut place = None;
    if let Some(item) = moving {
        let lane = if item.pinned { &layout.pinned } else { &layout.open };
        place = drop_place(lane, &layout.slots, &drag.key, drag.dx, if item.pinned { m.pin_gap } else { m.gap });
        if let Some(place) = place {
            slots = Cow::Owned(reflow(lane, &layout.slots, &drag.key, place));
        }
        // Under the pointer while it follows it.
        if drag.following() {
            for tab in &item.tabs {
                if let (Some(home), Some(slot)) = (layout.slots.get(&tab.id), slots.to_mut().get_mut(&tab.id)) {
                    *slot = Slot { x: home.x + drag.dx, ..*home };
                }
            }
        }
    }
    if let Some(item) = drag.lifted(full) {
        for tab in &item.tabs {
            if let Some(home) = full.slots.get(&tab.id) {
                slots.to_mut().insert(tab.id.clone(), *home);
            }
        }
    }
    (slots, place)
}

#[cfg(test)]
mod tests {
    use merlin_protocol::vocabulary::GroupColor;

    use super::*;
    use crate::testing;

    const TITLE_MIN: f32 = 80.0;

    const fn m() -> StripMetrics {
        StripMetrics {
            tab: 173.0,
            floor: 64.0,
            active: 128.0,
            icon: 34.0,
            gap: 4.0,
            pin_gap: 2.0,
            dock_gap: 5.0,
            trailing: 28.0 + 4.0,
            chip_width: |_| 22.0,
        }
    }

    fn tab(id: &str) -> Arc<Tab> {
        Arc::new(testing::tab(id))
    }

    fn with(id: &str, change: impl FnOnce(&mut Tab)) -> Arc<Tab> {
        let mut tab = testing::tab(id);
        change(&mut tab);
        Arc::new(tab)
    }

    fn split(id: &str, split: &str) -> Arc<Tab> {
        with(id, |t| t.split = Some(split.into()))
    }

    fn pin(id: &str) -> Arc<Tab> {
        with(id, |t| t.pinned = true)
    }

    fn keys(items: &[StripItem]) -> Vec<&str> {
        items.iter().map(|i| i.key.as_str()).collect()
    }

    fn layout(tabs: &[Arc<Tab>], active: &str, room: f32) -> StripLayout {
        layout_strip(tabs, &[], Some(active), room, &m(), None, 0)
    }

    #[test]
    fn redraws_share_geometry_only_while_all_the_layout_inputs_match() {
        static METRICS: StripMetrics = m();
        let mut snapshot = testing::snapshot_value();
        snapshot.tabs = vec![tab("a"), tab("b"), tab("c")];
        snapshot.active_tab_id = Some("b".into());
        let snapshot = Arc::new(snapshot);
        let first = StripFrame::measure(None, &snapshot, 400.0, &METRICS, 0, None);
        let again = |snapshot: &Arc<Snapshot>, room, hold, without| {
            StripFrame::measure(Some(&first), snapshot, room, &METRICS, hold, without)
        };
        assert!(Arc::ptr_eq(&again(&snapshot, 400.0, 0, None), &first));
        assert_ne!(again(&snapshot, 800.0, 0, None).layout, first.layout);
        assert_ne!(again(&snapshot, 400.0, 6, None).layout, first.layout);
        let lifted = again(&snapshot, 400.0, 0, Some("c"));
        assert!(!lifted.layout.slots.contains_key("c"));
        let back = StripFrame::measure(Some(&lifted), &snapshot, 400.0, &METRICS, 0, None);
        assert_eq!(back.layout, first.layout);
        let mut switched = (*snapshot).clone();
        switched.active_tab_id = Some("c".into());
        assert_ne!(again(&Arc::new(switched), 400.0, 0, None).layout, first.layout);
        let (slots, place) = drag_slots(&first.layout, &first.layout, None, &METRICS);
        assert!(matches!(slots, Cow::Borrowed(_)));
        assert_eq!(place, None);
        assert_eq!(Arc::strong_count(&snapshot), 1);
    }

    #[test]
    fn a_split_views_tabs_are_one_item_and_other_tabs_items_of_their_own() {
        let items = strip_items(&[pin("p"), tab("a"), split("b", "s"), split("c", "s"), tab("d")]);
        assert_eq!(keys(&items), ["p", "a", "split:s", "d"]);
        assert_eq!(items[2].tabs.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["b", "c"]);
        // Two splits side by side stay apart.
        let items = strip_items(&[split("a", "s"), split("b", "s"), split("c", "t"), split("d", "t")]);
        assert_eq!(keys(&items), ["split:s", "split:t"]);
    }

    #[test]
    fn a_split_takes_two_cells_side_by_side_and_the_item_spans_both() {
        let tabs = [tab("a"), split("b", "s"), split("c", "s")];
        let l = layout(&tabs, "a", 1000.0);
        let m = m();
        assert_eq!(l.slots["b"].width, m.tab);
        assert_eq!(l.slots["c"].x, l.slots["b"].x + m.tab + m.gap);
        assert_eq!(item_slot(&l.open[1], &l.slots), Some(Slot { x: l.slots["b"].x, width: m.tab * 2.0 + m.gap }));
        // Crowded, the cells of tabs that aren't active share the room evenly.
        let crowded = layout(&tabs, "x", 270.0);
        assert_eq!(crowded.slots["a"].width, crowded.slots["b"].width);
        assert!(crowded.slots["a"].width < TITLE_MIN);
    }

    #[test]
    fn leaving_an_item_out_closes_the_others_up() {
        let tabs = [tab("a"), tab("b"), tab("c")];
        let full = layout(&tabs, "a", 1000.0);
        let lifted = layout_strip(&tabs, &[], Some("a"), 1000.0, &m(), Some("b"), 0);
        assert!(!lifted.slots.contains_key("b"));
        assert_eq!(lifted.slots["c"].x, full.slots["b"].x);
    }

    #[test]
    fn crowded_the_active_tab_keeps_a_wider_minimum_and_the_others_stop_at_theirs_and_scroll() {
        let m = m();
        let few = [tab("a"), tab("b"), tab("c"), tab("d")];
        let roomy = layout(&few, "b", 1000.0);
        assert!(["a", "b", "c", "d"].iter().all(|id| roomy.slots[*id].width == 173.0));
        assert!(!roomy.scrolls);
        // The active cell keeps its minimum, the other three share what remains.
        let tight = layout(&few, "b", 440.0);
        assert_eq!(tight.slots["b"].width, m.active);
        assert_eq!(tight.slots["a"].width, ((440.0 - m.trailing - m.active - 3.0 * m.gap) / 3.0).floor());
        assert!(!tight.scrolls);
        let many: Vec<_> = (0..30).map(|i| tab(&format!("t{i}"))).collect();
        let l = layout(&many, "t25", 400.0);
        assert_eq!(l.open.len(), 30);
        assert_eq!(l.slots["t0"].width, m.floor);
        assert_eq!(l.slots["t25"].width, m.active);
        assert!(l.scrolls && l.end > l.lane);
    }

    #[test]
    fn after_a_close_held_widths_stay_until_released() {
        let tabs: Vec<_> = ["a", "b", "c", "d", "e", "f"].iter().map(|id| tab(id)).collect();
        let before = layout(&tabs, "a", 600.0);
        let closed: Vec<_> = tabs.iter().filter(|t| t.id != "c").cloned().collect();
        let held = layout_strip(&closed, &[], Some("a"), 600.0, &m(), None, before.cells);
        assert_eq!(held.slots["d"].width, before.slots["d"].width);
        assert_eq!(held.slots["d"].x, before.slots["c"].x);
        assert_eq!(held.slots["a"].width, before.slots["a"].width);
        let released = layout(&closed, "a", 600.0);
        assert!(released.slots["d"].width > before.slots["d"].width);
    }

    #[test]
    fn a_collapsed_group_shows_its_chip_and_only_the_item_with_the_active_tab() {
        let group = TabGroup { id: "g".into(), title: String::new(), color: GroupColor::Blue, collapsed: true };
        let grouped = |t: Arc<Tab>| {
            let mut t = (*t).clone();
            t.group = Some("g".into());
            Arc::new(t)
        };
        let tabs = [grouped(tab("a")), grouped(split("b", "s")), grouped(split("c", "s")), tab("d")];
        let l = layout_strip(&tabs, &[group], Some("c"), 1000.0, &m(), None, 0);
        assert!(!l.slots.contains_key("a"));
        assert!(l.slots.contains_key("b") && l.slots.contains_key("c"));
        assert_eq!(l.chips.len(), 1);
    }

    #[test]
    fn a_dragged_item_moves_a_cell_at_a_time_between_items_and_its_drop_names_the_tab_it_goes_before() {
        let m = m();
        let tabs = [tab("a"), split("b", "s"), split("c", "s"), tab("d"), tab("e")];
        let l = layout(&tabs, "a", 2000.0);
        let lane = &l.open;
        let step = m.tab + m.gap;
        // "a" pulled one cell right would land inside the split: it goes after the split or stays.
        assert_eq!(drop_place(lane, &l.slots, "a", step * 0.4, m.gap), Some(0));
        assert_eq!(drop_place(lane, &l.slots, "a", step * 1.6, m.gap), Some(1));
        assert_eq!(drop_before(&tabs, lane, "a", 1).as_deref(), Some("d"));
        // The split moves as one.
        assert_eq!(drop_place(lane, &l.slots, "split:s", step * 2.0, m.gap), Some(3));
        assert_eq!(drop_before(&tabs, lane, "split:s", 3), None);
        assert_eq!(drop_place(lane, &l.slots, "split:s", -step, m.gap), Some(0));
        assert_eq!(drop_before(&tabs, lane, "split:s", 0).as_deref(), Some("a"));
        // The others close up around it.
        let moved = reflow(lane, &l.slots, "split:s", 0);
        assert_eq!(moved["b"].x, l.slots["a"].x);
        assert_eq!(moved["c"].x, l.slots["b"].x);
        assert_eq!(moved["a"].x, l.slots["c"].x);
    }

    #[test]
    fn a_followed_tab_keeps_its_own_width_over_a_wider_active_cell() {
        let m = m();
        let tabs = [tab("a"), tab("b"), tab("c"), tab("d")];
        let full = layout(&tabs, "a", 300.0);
        assert!(full.slots["a"].width > full.slots["b"].width);
        let drag = StripDrag { key: "b".into(), tab_id: "b".into(), dx: -90.0, out: false, released: false };
        let (slots, place) = drag_slots(&full, &full, Some(&drag), &m);
        assert_eq!(place, Some(0));
        assert_eq!(slots["b"].width, full.slots["b"].width);
        assert_eq!(slots["b"].x, full.slots["b"].x + drag.dx);
    }

    #[test]
    fn a_followed_tab_is_drawn_under_the_pointer_a_released_one_in_its_new_place_and_a_lifted_one_where_it_was() {
        let m = m();
        let tabs = [tab("a"), tab("b"), tab("c")];
        let full = layout(&tabs, "a", 2000.0);
        let step = m.tab + m.gap;
        let mut drag = StripDrag { key: "a".into(), tab_id: "a".into(), dx: step * 1.2, out: false, released: false };
        let (slots, place) = drag_slots(&full, &full, Some(&drag), &m);
        assert_eq!(place, Some(1));
        assert_eq!(slots["a"].x, full.slots["a"].x + step * 1.2);
        assert_eq!(slots["b"].x, full.slots["a"].x);
        drag.released = true;
        let (slots, _) = drag_slots(&full, &full, Some(&drag), &m);
        assert_eq!(slots["a"].x, full.slots["b"].x);
        // Out over the page: the others close up, and it stays drawn in its old place, faded.
        drag = StripDrag { out: true, dx: 0.0, ..drag };
        drag.released = false;
        let lifted = drag.lifted(&full).map(|item| item.key.clone());
        assert_eq!(lifted.as_deref(), Some("a"));
        let without = layout_strip(&tabs, &[], Some("a"), 2000.0, &m, Some("a"), 0);
        let (slots, place) = drag_slots(&full, &without, Some(&drag), &m);
        assert_eq!(place, None);
        assert_eq!(slots["a"], full.slots["a"]);
        assert_eq!(slots["b"].x, without.slots["b"].x);
    }

    #[test]
    fn dropped_last_among_the_pinned_tabs_a_tab_goes_before_the_first_of_the_others() {
        let m = m();
        let tabs = [pin("p"), pin("q"), tab("a")];
        let l = layout(&tabs, "a", 1000.0);
        assert_eq!(drop_place(&l.pinned, &l.slots, "p", m.icon + m.pin_gap, m.pin_gap), Some(1));
        assert_eq!(drop_before(&tabs, &l.pinned, "p", 1).as_deref(), Some("a"));
    }

    #[test]
    fn the_dock_uses_even_pin_spacing_and_the_strip_ends_at_its_edge_when_only_pins_remain() {
        let m = m();
        let both = |id: &str| with(id, |t| (t.pinned, t.split) = (true, Some("s".into())));
        let pins = [pin("p"), both("q"), both("r")];
        let dock = layout(&pins, "q", 500.0);
        let step = m.icon + m.pin_gap;
        assert_eq!(["p", "q", "r"].map(|id| dock.slots[id].x), [0.0, step, step * 2.0]);
        assert_eq!(item_slot(&dock.pinned[1], &dock.slots), Some(Slot { x: step, width: m.icon * 2.0 + m.pin_gap }));
        assert_eq!(dock.pinned_end, m.icon + step * 2.0);
        assert_eq!(dock.end, dock.pinned_end);
        let mut with_open = pins.to_vec();
        with_open.push(tab("a"));
        let l = layout(&with_open, "a", 500.0);
        assert_eq!(l.slots["a"].x, dock.pinned_end + m.dock_gap);
    }

    #[test]
    fn a_dock_that_fills_the_lane_cannot_collapse_the_only_open_tab() {
        let m = m();
        let mut tabs: Vec<_> = (0..12).map(|i| pin(&format!("p{i}"))).collect();
        tabs.push(tab("a"));
        let l = layout(&tabs, "a", 400.0);
        assert_eq!(l.slots["a"].width, m.active);
        assert_eq!(l.end, l.slots["a"].x + l.slots["a"].width);
        assert!(l.scrolls);
    }
}

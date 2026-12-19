//! Where a tab dragged out of the tabs would go (`state/tabDrag.ts`). Over
//! the page, every pane on screen except the dragged tab's own shows two
//! drop zones, one by each edge; letting go on one shows the tab on that
//! side in a split view. Alone on screen, the tab's own pane offers a split
//! with the tab used most recently before it. Anywhere else on the page, or
//! outside the window, the tab leaves for a window of its own.

use std::collections::HashSet;

use merlin_protocol::{Split, SplitLayout};

use crate::geometry::{Panes, Rect, pane};

/// Which side of a pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitSide {
    Left,
    Right,
}

/// The pane a dragged tab would go beside, and on which side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropTarget {
    pub tab_id: String,
    pub side: SplitSide,
}

/// A tab being dragged, with the pointer in window coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct TabDrag {
    pub tab_id: String,
    pub x: f64,
    pub y: f64,
    /// It has left the tabs.
    pub out: bool,
    pub target: Option<DropTarget>,
}

/// What letting go does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropOutcome {
    Split(DropTarget),
    Window,
}

/// A zone's size as shares of its pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneStage {
    /// As the tab leaves the tabs.
    Rest,
    /// A moment later.
    Grown,
    /// Under the pointer.
    Active,
}

impl ZoneStage {
    /// (width, height, inset) as shares of the pane.
    fn shares(self) -> (f64, f64, f64) {
        match self {
            Self::Rest => (0.1324, 0.383, 0.025),
            Self::Grown => (0.215, 0.611, 0.02),
            Self::Active => (0.241, 0.69, 0.02),
        }
    }
}

/// How far the zone under the pointer leans towards it.
const LEAN: f64 = 0.43;
/// The dragged tab's footprint for hitting a zone, centred on the pointer.
pub const DROP_FOOTPRINT: (f64, f64) = (209.0, 110.0);

/// Where a zone shows in its pane.
pub fn zone_rect(pane: &Rect, side: SplitSide, stage: ZoneStage, pointer_x: f64) -> Rect {
    let (w, h, i) = stage.shares();
    let width = pane.width * w;
    let height = pane.height * h;
    let inset = pane.width * i;
    let y = pane.y + (pane.height - height) / 2.0;
    if stage != ZoneStage::Active {
        let x = if side == SplitSide::Left { pane.x + inset } else { pane.x + pane.width - inset - width };
        return Rect::new(x, y, width, height);
    }
    let home = zone_rect(pane, side, ZoneStage::Grown, 0.0);
    let centre = home.x + home.width / 2.0;
    let x = (centre + (pointer_x - centre) * LEAN - width / 2.0).min(pane.x + pane.width - inset - width).max(pane.x + inset);
    Rect::new(x, y, width, height)
}

/// The zone a tab dragged to (px, py) drops into: of those its footprint
/// overlaps, the nearest; the current zone keeps it until the footprint leaves.
pub fn zone_hit(candidates: &Panes, px: f64, py: f64, current: Option<&DropTarget>) -> Option<DropTarget> {
    let card = Rect::new(px - DROP_FOOTPRINT.0 / 2.0, py - DROP_FOOTPRINT.1 / 2.0, DROP_FOOTPRINT.0, DROP_FOOTPRINT.1);
    let mut best: Option<(DropTarget, f64)> = None;
    for (tab_id, pane) in candidates {
        for side in [SplitSide::Left, SplitSide::Right] {
            let keep = current.is_some_and(|c| &c.tab_id == tab_id && c.side == side);
            let r = zone_rect(pane, side, if keep { ZoneStage::Active } else { ZoneStage::Grown }, px);
            if !card.overlaps(&r) {
                continue;
            }
            let distance = if keep { -1.0 } else { (r.x + r.width / 2.0 - px).abs() };
            if best.as_ref().is_none_or(|(_, d)| distance < *d) {
                best = Some((DropTarget { tab_id: tab_id.clone(), side }, distance));
            }
        }
    }
    best.map(|(target, _)| target)
}

/// The panes a dragged tab can go beside: those on screen other than its
/// own; alone, its own pane for a split with `partner`.
pub fn drop_candidates(panes: &Panes, dragged: &str, partner: Option<&str>) -> Panes {
    let others: Panes = panes.iter().filter(|(id, _)| id != dragged).cloned().collect();
    if !others.is_empty() {
        return others;
    }
    match (pane(panes, dragged), partner) {
        (Some(own), Some(partner)) if partner != dragged => vec![(partner.to_owned(), *own)],
        _ => Vec::new(),
    }
}

/// The tab a dragged tab shown alone splits with: the one used most
/// recently before it, else its neighbour.
pub fn split_partner(dragged: &str, tab_ids: &[String], recent: &[String]) -> Option<String> {
    if let Some(used) = recent.iter().find(|id| *id != dragged && tab_ids.contains(id)) {
        return Some(used.clone());
    }
    let at = tab_ids.iter().position(|id| id == dragged)?;
    at.checked_sub(1).and_then(|i| tab_ids.get(i)).or_else(|| tab_ids.get(at + 1)).cloned()
}

/// Most recently active first. Keep every visited tab for Control-Tab,
/// forgetting closed tabs and tabs moved to another window.
pub fn remember_active(recent: &mut Vec<String>, active_id: Option<&str>, open: &HashSet<&str>) {
    recent.retain(|id| open.contains(id.as_str()));
    if let Some(active) = active_id.filter(|id| open.contains(id)) {
        record_activation(recent, active);
    }
}

/// Record each accepted switch even if Chromium coalesces several of them
/// into one snapshot.
pub fn record_activation(recent: &mut Vec<String>, active: &str) {
    if let Some(at) = recent.iter().position(|id| id == active) {
        recent[..=at].rotate_right(1);
    } else {
        recent.insert(0, active.to_owned());
    }
}

/// Where each page on screen is within the page area: both sides of a
/// split, else the active tab's page.
pub fn pane_rects(page: &Rect, split: Option<&Split>, active_id: Option<&str>, gap: f64) -> Panes {
    let Some(active) = active_id else { return Vec::new() };
    let Some(split) = split.filter(|s| s.tabs.iter().any(|t| t == active)) else {
        return vec![(active.to_owned(), *page)];
    };
    let stacked = split.layout == SplitLayout::Stacked;
    let shares: Vec<f64> =
        (0..split.tabs.len()).map(|i| if i == 0 { split.ratio } else { 1.0 - split.ratio }.clamp(0.1, 0.9)).collect();
    let sum: f64 = shares.iter().sum();
    let room = if stacked { page.height } else { page.width } - gap * (split.tabs.len() as f64 - 1.0);
    let mut at = if stacked { page.y } else { page.x };
    split
        .tabs
        .iter()
        .zip(shares)
        .map(|(id, share)| {
            let size = room * share / sum;
            let rect = if stacked { Rect::new(page.x, at, page.width, size) } else { Rect::new(at, page.y, size, page.height) };
            at += size + gap;
            (id.clone(), rect)
        })
        .collect()
}

/// What letting go at (x, y) does: on a zone, a split; elsewhere on the
/// page or outside the window, a window of its own (when it isn't the only
/// tab); over the window's controls, nothing.
pub fn drop_outcome(
    x: f64,
    y: f64,
    window: (f64, f64),
    page: Option<&Rect>,
    target: Option<&DropTarget>,
    can_detach: bool,
) -> Option<DropOutcome> {
    let outside = x < 0.0 || y < 0.0 || x > window.0 || y > window.1;
    if outside {
        return can_detach.then_some(DropOutcome::Window);
    }
    if let Some(target) = target {
        return Some(DropOutcome::Split(target.clone()));
    }
    (page.is_some_and(|p| p.contains(x, y)) && can_detach).then_some(DropOutcome::Window)
}

/// The tab's new place among `ids` after moving `steps` rows.
pub fn reorder_target(ids: &[String], id: &str, steps: isize) -> Option<(usize, Option<String>)> {
    let from = ids.iter().position(|other| other == id)? as isize;
    let index = (from + steps).clamp(0, ids.len() as isize - 1);
    if index == from {
        return None;
    }
    let rest: Vec<&String> = ids.iter().filter(|other| *other != id).collect();
    Some((index as usize, rest.get(index as usize).map(|s| (*s).clone())))
}

/// A row dragged within the sidebar's list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListDrag {
    pub tab_id: String,
    pub from: usize,
    pub steps: isize,
}

/// During a drag the lifted row follows the pointer. Once dropped it holds
/// the destination until Chromium reports the new order.
pub fn row_target(drag: Option<&ListDrag>, index: usize, settling: bool) -> isize {
    let Some(drag) = drag else { return 0 };
    if settling && index == drag.from { drag.steps } else { row_shift(Some(drag), index as isize) }
}

/// How many rows the row at `place` slides while another is dragged.
pub fn row_shift(drag: Option<&ListDrag>, place: isize) -> isize {
    let Some(drag) = drag else { return 0 };
    let from = drag.from as isize;
    if place < 0 || place == from {
        return 0;
    }
    let to = from + drag.steps;
    if drag.steps > 0 && place > from && place <= to {
        return -1;
    }
    if drag.steps < 0 && place >= to && place < from {
        return 1;
    }
    0
}

/// How far off a row's centre, in rows, a dragged row may be to make
/// contact, and to keep it.
pub const CONTACT_BAND: (f64, f64) = (0.22, 0.36);

/// The row a dragged row rests on, for grouping on contact.
pub fn contact_row(from: usize, rows: f64, count: usize, held: bool) -> Option<usize> {
    let near = rows.round();
    let index = from as isize + near as isize;
    if near == 0.0 || index < 0 || index >= count as isize {
        return None;
    }
    ((rows - near).abs() <= if held { CONTACT_BAND.1 } else { CONTACT_BAND.0 }).then_some(index as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: (f64, f64) = (1000.0, 700.0);
    const PAGE: Rect = Rect::new(260.0, 50.0, 730.0, 640.0);

    fn split(tabs: &[&str], layout: SplitLayout, ratio: f64) -> Split {
        Split { tabs: tabs.iter().map(|t| t.to_string()).collect(), layout, ratio }
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn target(tab: &str, side: SplitSide) -> DropTarget {
        DropTarget { tab_id: tab.into(), side }
    }

    #[test]
    fn zones_sit_by_each_edge_of_the_pane_and_grow_and_the_one_under_the_pointer_leans_towards_it() {
        let left = zone_rect(&PAGE, SplitSide::Left, ZoneStage::Grown, 0.0);
        let right = zone_rect(&PAGE, SplitSide::Right, ZoneStage::Grown, 0.0);
        assert!(left.x > PAGE.x && left.x + left.width < PAGE.x + PAGE.width / 2.0);
        assert!(right.x > PAGE.x + PAGE.width / 2.0 && right.x + right.width < PAGE.x + PAGE.width);
        assert!(zone_rect(&PAGE, SplitSide::Left, ZoneStage::Rest, 0.0).width < left.width);
        assert_eq!((left.y + left.height / 2.0).round(), (PAGE.y + PAGE.height / 2.0).round());
        let toward = zone_rect(&PAGE, SplitSide::Left, ZoneStage::Active, left.x + left.width + 100.0);
        assert!(toward.x > zone_rect(&PAGE, SplitSide::Left, ZoneStage::Active, left.x + left.width / 2.0).x);
        let far = zone_rect(&PAGE, SplitSide::Right, ZoneStage::Active, 5000.0);
        assert!(far.x + far.width <= PAGE.x + PAGE.width);
    }

    #[test]
    fn a_zone_is_hit_when_the_tab_reaches_it_and_keeps_the_tab_until_it_leaves() {
        let candidates = vec![("a".to_owned(), PAGE)];
        let left = zone_rect(&PAGE, SplitSide::Left, ZoneStage::Grown, 0.0);
        let middle = PAGE.y + PAGE.height / 2.0;
        assert_eq!(zone_hit(&candidates, left.x + left.width / 2.0, middle, None), Some(target("a", SplitSide::Left)));
        assert_eq!(zone_hit(&candidates, PAGE.x + PAGE.width - 40.0, middle, None), Some(target("a", SplitSide::Right)));
        assert_eq!(zone_hit(&candidates, PAGE.x + PAGE.width / 2.0, middle, None), None);
        assert_eq!(zone_hit(&candidates, left.x, PAGE.y + 10.0, None), None);
        let halves = pane_rects(&PAGE, Some(&split(&["a", "b"], SplitLayout::SideBySide, 0.5)), Some("a"), 6.0);
        let b = *pane(&halves, "b").unwrap();
        assert_eq!(zone_hit(&halves, b.x + 30.0, middle, None), Some(target("b", SplitSide::Left)));
    }

    #[test]
    fn the_panes_are_the_tabs_on_screen_and_alone_the_dragged_tab_offers_its_own_pane() {
        let halves = pane_rects(&PAGE, Some(&split(&["a", "b"], SplitLayout::SideBySide, 0.4)), Some("b"), 6.0);
        let (a, b) = (*pane(&halves, "a").unwrap(), *pane(&halves, "b").unwrap());
        assert_eq!((a.width + b.width + 6.0).round(), PAGE.width);
        assert!(a.width < b.width);
        assert_eq!(b.x, a.x + a.width + 6.0);
        let stacked = pane_rects(&PAGE, Some(&split(&["a", "b"], SplitLayout::Stacked, 0.5)), Some("a"), 6.0);
        let (sa, sb) = (pane(&stacked, "a").unwrap(), pane(&stacked, "b").unwrap());
        assert_eq!(sb.y, sa.y + sa.height + 6.0);
        assert_eq!(
            pane_rects(&PAGE, Some(&split(&["x", "y"], SplitLayout::SideBySide, 0.5)), Some("a"), 6.0),
            vec![("a".into(), PAGE)]
        );
        assert!(pane_rects(&PAGE, None, None, 6.0).is_empty());
        let names = |p: Panes| p.into_iter().map(|(id, _)| id).collect::<Vec<_>>();
        assert_eq!(names(drop_candidates(&halves, "c", Some("a"))), ["a", "b"]);
        assert_eq!(drop_candidates(&halves, "b", Some("c")), vec![("a".into(), a)]);
        let alone = vec![("b".to_owned(), PAGE)];
        assert_eq!(drop_candidates(&alone, "b", Some("a")), vec![("a".into(), PAGE)]);
        assert!(drop_candidates(&alone, "b", None).is_empty());
    }

    #[test]
    fn the_partner_is_the_tab_used_most_recently_before_else_a_neighbour() {
        assert_eq!(split_partner("b", &ids(&["a", "b", "c"]), &ids(&["b", "c", "a"])).as_deref(), Some("c"));
        assert_eq!(split_partner("b", &ids(&["a", "b"]), &ids(&["b", "gone", "a"])).as_deref(), Some("a"));
        assert_eq!(split_partner("b", &ids(&["a", "b", "c"]), &[]).as_deref(), Some("a"));
        assert_eq!(split_partner("a", &ids(&["a", "b"]), &[]).as_deref(), Some("b"));
        assert_eq!(split_partner("a", &ids(&["a"]), &ids(&["a"])), None);
    }

    #[test]
    fn recent_tabs_follow_activation_forget_closed_tabs_and_keep_their_list_when_nothing_changes() {
        let both = HashSet::from(["a", "b"]);
        let mut recent = Vec::new();
        remember_active(&mut recent, Some("a"), &both);
        remember_active(&mut recent, Some("b"), &both);
        remember_active(&mut recent, Some("b"), &both);
        assert_eq!(recent, ids(&["b", "a"]));
        remember_active(&mut recent, None, &HashSet::from(["a"]));
        assert_eq!(recent, ids(&["a"]));
        remember_active(&mut recent, Some("b"), &HashSet::from(["b"]));
        assert_eq!(recent, ids(&["b"]));
    }

    #[test]
    fn letting_go_splits_on_a_zone_leaves_for_a_window_elsewhere_and_does_nothing_over_the_controls() {
        let at = |x: f64, y: f64, t: Option<DropTarget>, can: bool| drop_outcome(x, y, WINDOW, Some(&PAGE), t.as_ref(), can);
        assert_eq!(
            at(300.0, 300.0, Some(target("a", SplitSide::Left)), true),
            Some(DropOutcome::Split(target("a", SplitSide::Left)))
        );
        assert_eq!(at(600.0, 300.0, None, true), Some(DropOutcome::Window));
        assert_eq!(at(-20.0, 300.0, None, true), Some(DropOutcome::Window));
        assert_eq!(at(100.0, 300.0, None, true), None);
        assert_eq!(at(500.0, 20.0, None, true), None);
        assert_eq!(at(600.0, 300.0, None, false), None);
        assert_eq!(at(-5.0, -5.0, None, false), None);
    }

    #[test]
    fn reordering_moves_a_tab_before_the_one_now_at_its_place() {
        let list = ids(&["a", "b", "c", "d"]);
        assert_eq!(reorder_target(&list, "a", 2), Some((2, Some("d".into()))));
        assert_eq!(reorder_target(&list, "d", -2), Some((1, Some("b".into()))));
        assert_eq!(reorder_target(&list, "b", 9), Some((3, None)));
        assert_eq!(reorder_target(&list, "b", 0), None);
        assert_eq!(reorder_target(&list, "x", 1), None);
    }

    #[test]
    fn rows_between_a_dragged_row_and_its_landing_place_slide_towards_its_start() {
        let down = ListDrag { tab_id: "b".into(), from: 1, steps: 2 };
        assert_eq!([0, 1, 2, 3, 4].map(|p| row_shift(Some(&down), p)), [0, 0, -1, -1, 0]);
        let up = ListDrag { tab_id: "d".into(), from: 3, steps: -2 };
        assert_eq!([0, 1, 2, 3, 4].map(|p| row_shift(Some(&up), p)), [0, 1, 1, 0, 0]);
        assert_eq!(row_shift(None, 2), 0);
        assert_eq!(row_shift(Some(&down), -1), 0);
    }

    #[test]
    fn only_the_dragged_row_changes_its_target_when_dropped() {
        for (from, steps) in [(1, 2), (3, -2), (2, 0)] {
            let drag = ListDrag { tab_id: "a".into(), from, steps };
            for index in 0..5 {
                let shift = row_shift(Some(&drag), index as isize);
                assert_eq!(row_target(Some(&drag), index, false), shift);
                assert_eq!(row_target(Some(&drag), index, true), if index == from { steps } else { shift });
                assert_eq!(row_target(None, index, true), 0);
            }
        }
    }

    #[test]
    fn a_dragged_row_makes_contact_squarely_over_another_row_and_keeps_it_a_little_further() {
        assert_eq!(contact_row(2, 1.05, 6, false), Some(3));
        assert_eq!(contact_row(2, -2.1, 6, false), Some(0));
        assert_eq!(contact_row(2, 0.5, 6, false), None);
        assert_eq!(contact_row(2, 0.1, 6, false), None);
        assert_eq!(contact_row(2, 4.0, 6, false), None);
        assert_eq!(contact_row(2, 1.3, 6, false), None);
        assert_eq!(contact_row(2, 1.3, 6, true), Some(3));
    }
}

//! Where the sidebar list's rows rest, and where each one starts from when
//! the list changes, so rows slide to their places instead of jumping.
//! Layout goes straight to the new places; only the drawing lags behind,
//! so a click always lands on what is coming to rest under the pointer.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use merlin_protocol::{Tab, TabGroup};

use crate::splits::tab_slices;
use crate::tab_groups::{group_open, tab_blocks};

/// The sizes rows are laid out with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowSizes {
    pub row: f32,
    pub header: f32,
    /// Between rows, and between a header and its rows.
    pub gap: f32,
    /// Between the rows of one split view.
    pub split_gap: f32,
    /// How far a group's rows are set in.
    pub inset: f32,
}

/// A row of the list or a group's header, at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rest<'a> {
    pub id: &'a str,
    pub y: f32,
    pub inset: f32,
    /// The group it is in; a header is in none.
    pub group: Option<&'a str>,
    pub header: bool,
    /// Its rows show, for a header.
    pub open: bool,
}

/// Every row that shows, from the top, and the list's height.
pub fn rest<'a>(tabs: &'a [Arc<Tab>], groups: &'a [TabGroup], active: Option<&str>, sizes: RowSizes) -> (Vec<Rest<'a>>, f32) {
    let mut rows = Vec::with_capacity(tabs.len() + groups.len());
    let mut y = 0.0;
    let mut end = 0.0;
    for block in tab_blocks(tabs, groups) {
        let mut inset = 0.0;
        let group = block.group.map(|group| group.id.as_str());
        if let Some(group) = block.group {
            let open = group_open(group, block.tabs.iter().any(|tab| active == Some(tab.id.as_str())));
            rows.push(Rest { id: &group.id, y, inset: 0.0, group: None, header: true, open });
            end = y + sizes.header;
            y = end + sizes.gap;
            inset = sizes.inset;
            if !open {
                continue;
            }
        }
        for unit in tab_slices(block.tabs) {
            for tab in unit {
                rows.push(Rest { id: &tab.id, y, inset, group, header: false, open: false });
                end = y + sizes.row;
                y = end + sizes.split_gap;
            }
            y = end + sizes.gap;
        }
    }
    (rows, end)
}

/// The list as it was last drawn, to compare the next one with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListShape {
    rows: Vec<Placed>,
    pub height: f32,
    /// How far down it was scrolled.
    pub offset: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct Placed {
    id: String,
    y: f32,
    inset: f32,
    header: bool,
}

/// What a change of the list moves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moves {
    /// How far from its new place each row that moved is drawn at first.
    pub shifts: Vec<(String, f32)>,
    /// Rows that weren't there before.
    pub arrived: Vec<String>,
    /// How far the list scrolls by itself because it got shorter.
    pub scrolled: f32,
}

impl ListShape {
    pub fn new(rows: &[Rest<'_>], height: f32, offset: f32) -> Self {
        let rows =
            rows.iter().map(|row| Placed { id: row.id.to_owned(), y: row.y, inset: row.inset, header: row.header }).collect();
        Self { rows, height, offset }
    }

    /// The same rows in the same places.
    pub fn holds(&self, rows: &[Rest<'_>]) -> bool {
        self.rows.len() == rows.len()
            && self.rows.iter().zip(rows).all(|(was, now)| was.id == now.id && was.y == now.y && was.header == now.header)
    }

    /// Where the tab `id` rests: how far down, and how far in.
    pub fn place(&self, id: &str) -> Option<(f32, f32)> {
        self.rows.iter().find(|row| !row.header && row.id == id).map(|row| (row.y, row.inset))
    }

    /// What going from this list to `rows` moves on screen, in a view
    /// `room` tall. Only what crosses `band` before or after counts. Rows of
    /// a group that was folded unfold instead of arriving.
    pub fn moves(&self, rows: &[Rest<'_>], height: f32, room: f32, band: (f32, f32), drawn: impl Fn(&str) -> f32) -> Moves {
        let was: HashMap<(&str, bool), f32> = self.rows.iter().map(|row| ((row.id.as_str(), row.header), row.y)).collect();
        // A group with a header but no row before was folded.
        let open: HashSet<&str> =
            rows.iter().filter(|row| was.contains_key(&(row.id, row.header))).filter_map(|row| row.group).collect();
        let offset = self.offset.min((height - room).max(0.0));
        let scrolled = offset - self.offset;
        let near = |y: f32| y >= band.0 && y <= band.1;
        let mut moves = Moves { scrolled, ..Moves::default() };
        for row in rows {
            match was.get(&(row.id, row.header)) {
                Some(y) => {
                    let from = y + drawn(row.id) + scrolled - row.y;
                    if from != 0.0 && (near(*y) || near(row.y)) {
                        moves.shifts.push((row.id.to_owned(), from));
                    }
                }
                None => {
                    let unfolds = row.group.is_some_and(|group| was.contains_key(&(group, true)) && !open.contains(group));
                    if !unfolds && near(row.y) {
                        moves.arrived.push(row.id.to_owned());
                    }
                }
            }
        }
        moves
    }
}

/// Which way the selected tab is from what shows of the list: above it,
/// below it, or neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Away {
    Above,
    Below,
}

/// The selected row at `y`, wholly out of a view `view` tall scrolled by `offset`.
pub fn away(y: f32, row: f32, offset: f32, view: f32) -> Option<Away> {
    if view <= 0.0 {
        None
    } else if y + row <= offset {
        Some(Away::Above)
    } else if y >= offset + view {
        Some(Away::Below)
    } else {
        None
    }
}

/// The offset that brings the row at `y` back into view, with a little of
/// what comes after it.
pub fn reveal(y: f32, row: f32, offset: f32, view: f32, height: f32, margin: f32) -> f32 {
    let to = if y < offset {
        y - margin
    } else if y + row > offset + view {
        y + row - view + margin
    } else {
        offset
    };
    to.clamp(0.0, (height - view).max(0.0))
}

/// Whether more of the list is hidden past its top edge, and past its bottom.
pub fn hidden_past(offset: f32, height: f32, view: f32) -> (bool, bool) {
    const SLIVER: f32 = 0.5;
    (offset > SLIVER, height - view - offset > SLIVER)
}

#[cfg(test)]
mod tests {
    use super::*;
    use merlin_protocol::vocabulary::GroupColor;

    const SIZES: RowSizes = RowSizes { row: 36.0, header: 30.0, gap: 4.0, split_gap: 1.0, inset: 8.0 };
    const ALL: (f32, f32) = (-1000.0, 10_000.0);

    fn tab(id: &str) -> Tab {
        Tab { id: id.into(), ..Tab::default() }
    }

    fn tabs(ids: &[&str]) -> Vec<Arc<Tab>> {
        ids.iter().map(|id| Arc::new(tab(id))).collect()
    }

    fn group(id: &str, collapsed: bool) -> TabGroup {
        TabGroup { id: id.into(), title: String::new(), color: GroupColor::Blue, collapsed }
    }

    fn ids<'a>(rows: &'a [Rest<'_>]) -> Vec<(&'a str, f32)> {
        rows.iter().map(|row| (row.id, row.y)).collect()
    }

    #[test]
    fn rows_rest_a_gap_apart_and_a_folded_group_shows_its_header() {
        let mut list = tabs(&["a"]);
        list.extend(["b", "c"].map(|id| Arc::new(Tab { group: Some("g".into()), ..tab(id) })));
        list.extend(["d", "e"].map(|id| Arc::new(Tab { split: Some("s".into()), ..tab(id) })));
        let open = [group("g", false)];
        let (rows, height) = rest(&list, &open, None, SIZES);
        assert_eq!(ids(&rows), [("a", 0.0), ("g", 40.0), ("b", 74.0), ("c", 114.0), ("d", 154.0), ("e", 191.0)]);
        assert_eq!(height, 227.0);
        assert_eq!((rows[2].inset, rows[2].group), (8.0, Some("g")));
        let folded = [group("g", true)];
        let (rows, height) = rest(&list, &folded, None, SIZES);
        assert_eq!(ids(&rows), [("a", 0.0), ("g", 40.0), ("d", 74.0), ("e", 111.0)]);
        assert_eq!(height, 147.0);
        // The selected tab keeps its group open.
        assert_eq!(rest(&list, &folded, Some("c"), SIZES).0.len(), 6);
        assert_eq!(rest(&[], &[], None, SIZES), (Vec::new(), 0.0));
    }

    #[test]
    fn closing_a_tab_starts_the_rows_below_where_they_were() {
        let (before, after) = (tabs(&["a", "b", "c", "d"]), tabs(&["a", "c", "d"]));
        let (rows, height) = rest(&before, &[], None, SIZES);
        let shape = ListShape::new(&rows, height, 0.0);
        assert!(shape.holds(&rows));
        let (rows, height) = rest(&after, &[], None, SIZES);
        assert!(!shape.holds(&rows));
        let moves = shape.moves(&rows, height, 400.0, ALL, |_| 0.0);
        assert_eq!(moves.shifts, [("c".to_owned(), 40.0), ("d".to_owned(), 40.0)]);
        assert!(moves.arrived.is_empty());
        // One still on its way starts from where it is drawn.
        let moves = shape.moves(&rows, height, 400.0, ALL, |id| if id == "c" { 12.0 } else { 0.0 });
        assert_eq!(moves.shifts[0], ("c".to_owned(), 52.0));
        // Rows far out of view aren't moved.
        assert!(shape.moves(&rows, height, 400.0, (-10.0, 20.0), |_| 0.0).shifts.is_empty());
    }

    #[test]
    fn a_new_tab_arrives_and_an_unfolding_group_does_not() {
        let mut list = tabs(&["a"]);
        list.extend(["b", "c"].map(|id| Arc::new(Tab { group: Some("g".into()), ..tab(id) })));
        let (rows, height) = rest(&list, &[], None, SIZES);
        let folded = [group("g", true)];
        let shape = {
            let (rows, height) = rest(&list, &folded, None, SIZES);
            ListShape::new(&rows, height, 0.0)
        };
        let open = [group("g", false)];
        let (unfolded, _) = rest(&list, &open, None, SIZES);
        assert!(shape.moves(&unfolded, height, 400.0, ALL, |_| 0.0).arrived.is_empty());
        // Joining an open group is arriving.
        let shape = ListShape::new(&unfolded[..3], height, 0.0);
        assert_eq!(shape.moves(&unfolded, height, 400.0, ALL, |_| 0.0).arrived, ["c"]);
        let shape = ListShape::new(&rows[..1], height, 0.0);
        assert_eq!(shape.moves(&rows, height, 400.0, ALL, |_| 0.0).arrived, ["b", "c"]);
    }

    #[test]
    fn a_list_that_shortens_at_its_end_scrolls_and_the_rows_still_start_where_they_were() {
        let ids: Vec<String> = (0..10).map(|i| i.to_string()).collect();
        let list: Vec<&str> = ids.iter().map(String::as_str).collect();
        let before = tabs(&list);
        let (rows, height) = rest(&before, &[], None, SIZES);
        // 396 tall in a view of 200, at its end.
        let shape = ListShape::new(&rows, height, 196.0);
        let after = tabs(&[&list[..8], &list[9..]].concat());
        let (rows, height) = rest(&after, &[], None, SIZES);
        let moves = shape.moves(&rows, height, 200.0, ALL, |_| 0.0);
        assert_eq!(moves.scrolled, -40.0);
        // The rows above come down into the room; the one below stays put on screen.
        assert_eq!(moves.shifts[0], ("0".to_owned(), -40.0));
        assert!(moves.shifts.iter().all(|(id, _)| id != "9"));
    }

    #[test]
    fn the_selected_tab_is_away_only_wholly_out_of_view() {
        assert_eq!(away(0.0, 36.0, 35.0, 200.0), None);
        assert_eq!(away(0.0, 36.0, 36.0, 200.0), Some(Away::Above));
        assert_eq!(away(199.0, 36.0, 0.0, 200.0), None);
        assert_eq!(away(200.0, 36.0, 0.0, 200.0), Some(Away::Below));
        assert_eq!(away(200.0, 36.0, 0.0, 0.0), None);
        assert_eq!(reveal(40.0, 36.0, 120.0, 200.0, 400.0, 8.0), 32.0);
        assert_eq!(reveal(0.0, 36.0, 120.0, 200.0, 400.0, 8.0), 0.0);
        assert_eq!(reveal(300.0, 36.0, 0.0, 200.0, 400.0, 8.0), 144.0);
        assert_eq!(reveal(364.0, 36.0, 0.0, 200.0, 400.0, 8.0), 200.0);
        assert_eq!(reveal(50.0, 36.0, 20.0, 200.0, 400.0, 8.0), 20.0);
    }

    #[test]
    fn an_edge_shows_only_while_something_is_hidden_past_it() {
        assert_eq!(hidden_past(0.0, 100.0, 200.0), (false, false));
        assert_eq!(hidden_past(0.0, 400.0, 200.0), (false, true));
        assert_eq!(hidden_past(80.0, 400.0, 200.0), (true, true));
        assert_eq!(hidden_past(200.0, 400.0, 200.0), (true, false));
    }
}

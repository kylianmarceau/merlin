//! The sidebar's favourite grid. Drawing, reordering and dragging a tab in
//! to be pinned all use the same columns and slot origins.

use std::sync::Arc;

/// The most tiles in a row.
pub const GRID_COLUMNS: usize = 4;
const MIN_TILE_WIDTH: f64 = 50.0;

/// Where the grid is on screen and how its tiles are spaced.
#[derive(Clone, Debug, PartialEq)]
pub struct GridZone {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub gap: f64,
    pub tile_height: f64,
    pub adaptive: bool,
    /// One to a row, in the sidebar folded to icons.
    pub rows: bool,
    /// The first pinned tab of each visible slot. A folder takes one slot.
    pub slots: Arc<[String]>,
}

impl GridZone {
    /// The grid with `count` tiles in it.
    pub fn shape(&self, count: usize) -> GridShape {
        if self.rows {
            GridShape::rows(count, self.width, self.tile_height, self.gap)
        } else {
            GridShape::new(count, self.width, self.tile_height, self.gap, self.adaptive)
        }
    }
}

/// Use the fewest rows that fit, then balance their lengths. With no
/// adaptive width, keep the fixed four-column layout.
pub fn columns_for(count: usize, width: Option<f64>, gap: f64) -> usize {
    let count = count.max(1);
    let Some(width) = width else { return count.min(GRID_COLUMNS) };
    let capacity = ((width + gap) / (MIN_TILE_WIDTH + gap)).floor() as usize;
    let rows = count.div_ceil(capacity.clamp(1, GRID_COLUMNS));
    count.div_ceil(rows)
}

/// A tile's width when `columns` share `width` with `gap` between them.
pub fn tile_width(width: f64, columns: usize, gap: f64) -> f64 {
    ((width - gap * (columns as f64 - 1.0)) / columns as f64).max(0.0)
}

/// Where slot `index` sits, from the grid's top-left corner.
pub fn slot_origin(index: usize, columns: usize, tile: (f64, f64), gap: f64) -> (f64, f64) {
    ((index % columns) as f64 * (tile.0 + gap), (index / columns) as f64 * (tile.1 + gap))
}

/// The grid's height for `count` tiles.
pub fn grid_height(count: usize, tile_height: f64, gap: f64, columns: usize) -> f64 {
    let rows = count.max(1).div_ceil(columns) as f64;
    rows * tile_height + (rows - 1.0) * gap
}

/// Whether (x, y) is over the grid, or within `slack` of it.
pub fn over_zone(zone: &GridZone, x: f64, y: f64, slack: f64) -> bool {
    x >= zone.x - slack && x <= zone.x + zone.width + slack && y >= zone.y - slack && y <= zone.y + zone.height + slack
}

/// `ids` with `id` put at `index`.
pub fn place_at(ids: &[String], id: &str, index: usize) -> Vec<String> {
    let mut rest: Vec<String> = ids.iter().filter(|other| *other != id).cloned().collect();
    rest.insert(index.min(rest.len()), id.to_owned());
    rest
}

/// The tab to move a tile in front of so it lands at `index` of `order`.
pub fn before_id_for(order: &[String], index: usize, first_open_id: Option<&str>) -> Option<String> {
    order.get(index + 1).cloned().or_else(|| first_open_id.map(Into::into))
}

/// How near a tile's middle, as a share of its size, a dragged tile must
/// rest to make a folder, and to keep it.
pub const FOLDER_BAND_ENTER: f64 = 0.25;
pub const FOLDER_BAND_HELD: f64 = 0.4;

/// The grid as laid out, for working out where a dragged tile is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridShape {
    count: usize,
    adaptive: bool,
    pub columns: usize,
    /// A tile's width and height.
    pub tile: (f64, f64),
    pub gap: f64,
}

impl GridShape {
    pub fn new(count: usize, width: f64, tile_height: f64, gap: f64, adaptive: bool) -> Self {
        let columns = columns_for(count, adaptive.then_some(width), gap);
        Self { count: count.max(1), adaptive, columns, tile: (tile_width(width, columns, gap), tile_height), gap }
    }

    /// One tile to a row, each as wide as the grid.
    pub fn rows(count: usize, width: f64, tile_height: f64, gap: f64) -> Self {
        Self { count: count.max(1), adaptive: false, columns: 1, tile: (width, tile_height), gap }
    }

    /// In an adaptive grid a shorter last row is centred, with the
    /// same tile width as the rows above it. A fixed grid stays flush.
    fn row_inset(&self, row: usize) -> f64 {
        if !self.adaptive {
            return 0.0;
        }
        let filled = self.count.saturating_sub(row * self.columns).min(self.columns);
        (self.columns - filled) as f64 * (self.tile.0 + self.gap) / 2.0
    }

    pub fn origin(&self, index: usize) -> (f64, f64) {
        let (x, y) = slot_origin(index, self.columns, self.tile, self.gap);
        (x + self.row_inset(index / self.columns), y)
    }

    /// The middle, from the grid's corner, of the tile dragged from slot
    /// `from` by (dx, dy).
    pub fn dragged_middle(&self, from: usize, dx: f64, dy: f64) -> (f64, f64) {
        let (x, y) = self.origin(from);
        (x + self.tile.0 / 2.0 + dx, y + self.tile.1 / 2.0 + dy)
    }

    /// The slot nearest (x, y) in this grid.
    pub fn slot_at(&self, x: f64, y: f64) -> usize {
        let nearest = |position: f64, size: f64, slots: usize| {
            ((position + self.gap / 2.0) / (size + self.gap)).floor().clamp(0.0, slots as f64 - 1.0) as usize
        };
        let row = nearest(y, self.tile.1, self.count.div_ceil(self.columns));
        let column = nearest(x - self.row_inset(row), self.tile.0, self.columns);
        (row * self.columns + column).min(self.count - 1)
    }

    /// The other slot whose middle (x, y) rests on, with the tiles in their
    /// places: a dragged tile let go there makes a folder with it. Nearer
    /// is needed to reach it than to keep it (`merging`).
    pub fn merge_target<'a>(&self, ids: &'a [String], x: f64, y: f64, dragged: &str, merging: Option<&str>) -> Option<&'a str> {
        let slot = self.slot_at(x, y);
        let target = ids.get(slot).filter(|id| *id != dragged)?;
        let (ox, oy) = self.origin(slot);
        let band = if merging == Some(target.as_str()) { FOLDER_BAND_HELD } else { FOLDER_BAND_ENTER };
        let near =
            (x - ox - self.tile.0 / 2.0).abs() <= self.tile.0 * band && (y - oy - self.tile.1 / 2.0).abs() <= self.tile.1 * band;
        near.then_some(target.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_tile_takes_the_slot_under_it_and_rests_on_a_tile_near_its_middle() {
        let shape = GridShape::new(3, 192.0, 45.0, 6.0, true);
        let ids: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        // From the first slot, a tile's width and a gap right: the second slot's middle.
        let (x, y) = shape.dragged_middle(0, 66.0, 0.0);
        assert_eq!(shape.slot_at(x, y), 1);
        assert_eq!(shape.merge_target(&ids, x, y, "a", None), Some("b"));
        // Off its middle by a third of a tile: too far to reach it, near enough to keep it.
        let (x, y) = shape.dragged_middle(0, 66.0 + 20.0, 0.0);
        assert_eq!(shape.merge_target(&ids, x, y, "a", None), None);
        assert_eq!(shape.merge_target(&ids, x, y, "a", Some("b")), Some("b"));
        // Over its own slot, nothing.
        let (x, y) = shape.dragged_middle(0, 0.0, 0.0);
        assert_eq!(shape.merge_target(&ids, x, y, "a", None), None);
    }

    #[test]
    fn one_or_two_favourites_share_the_whole_row_and_past_four_they_wrap_in_fours() {
        assert_eq!([0, 1, 2, 4, 5, 9].map(|n| columns_for(n, None, 6.0)), [1, 1, 2, 4, 4, 4]);
        assert_eq!(tile_width(230.0, 1, 6.0), 230.0);
        assert_eq!(tile_width(230.0, 2, 6.0), 112.0);
        assert_eq!(grid_height(4, 44.0, 6.0, GRID_COLUMNS), 44.0);
        assert_eq!(grid_height(5, 44.0, 6.0, GRID_COLUMNS), 94.0);
    }

    #[test]
    fn adaptive_columns_balance_the_rows_within_the_available_width() {
        let columns = |n, width| columns_for(n, Some(width), 6.0);
        assert_eq!([0, 1, 2, 3, 4, 5, 6, 7, 8, 9].map(|n| columns(n, 238.0)), [1, 1, 2, 3, 4, 3, 3, 4, 4, 3]);
        assert_eq!([0.0, 105.0, 106.0, 161.0, 162.0, 172.0, 238.0].map(|w| columns(5, w)), [1, 1, 2, 2, 3, 3, 3]);
        assert_eq!([217.0, 218.0, 600.0].map(|w| columns(8, w)), [3, 4, 4]);
    }

    #[test]
    fn a_balanced_last_row_keeps_its_drop_and_folder_targets() {
        let ids = ["a", "b", "c", "d", "e"].map(String::from);
        for width in [172.0, 213.0, 238.0] {
            let shape = GridShape::new(ids.len(), width, 45.0, 6.0, true);
            assert_eq!(shape.columns, 3);
            assert_eq!(grid_height(ids.len(), shape.tile.1, shape.gap, shape.columns), 96.0);
            for (index, id) in ids.iter().enumerate() {
                let (x, y) = shape.dragged_middle(index, 0.0, 0.0);
                assert_eq!(shape.slot_at(x, y), index);
                assert_eq!(shape.merge_target(&ids, x, y, "other", None), Some(id.as_str()));
            }
            let left = shape.origin(3).0;
            let right = width - shape.origin(4).0 - shape.tile.0;
            assert!(left > 0.0 && (left - right).abs() < 1e-6);
            assert_eq!(shape.slot_at(width / 2.0 - 1.0, 70.0), 3);
            assert_eq!(shape.slot_at(width / 2.0 + 1.0, 70.0), 4);
            assert_eq!(shape.slot_at(width, 90.0), 4);
            assert_eq!(shape.merge_target(&ids, width, 90.0, "a", None), None);
        }
    }

    #[test]
    fn in_rows_a_tile_goes_up_and_down() {
        let shape = GridShape::rows(4, 172.0, 36.0, 4.0);
        assert_eq!([0, 1, 3].map(|slot| shape.origin(slot)), [(0.0, 0.0), (0.0, 40.0), (0.0, 120.0)]);
        assert_eq!(shape.slot_at(160.0, 50.0), 1);
        assert_eq!(shape.slot_at(10.0, 900.0), 3);
        assert_eq!(grid_height(4, 36.0, 4.0, shape.columns), 156.0);
    }

    #[test]
    fn slots_run_left_to_right_then_down() {
        let tile = (50.0, 44.0);
        assert_eq!(slot_origin(0, 4, tile, 6.0), (0.0, 0.0));
        assert_eq!(slot_origin(3, 4, tile, 6.0), (168.0, 0.0));
        assert_eq!(slot_origin(5, 4, tile, 6.0), (56.0, 50.0));
    }

    #[test]
    fn the_slot_under_the_pointer_is_the_nearest_one_never_past_the_last() {
        let two = GridShape::new(2, 230.0, 44.0, 6.0, false);
        assert_eq!(two.slot_at(10.0, 10.0), 0);
        assert_eq!(two.slot_at(200.0, 10.0), 1);
        assert_eq!(two.slot_at(-40.0, -40.0), 0);
        let five = GridShape::new(5, 230.0, 44.0, 6.0, false);
        assert_eq!(five.slot_at(200.0, 60.0), 4);
        assert_eq!(five.slot_at(10.0, 60.0), 4);
        assert_eq!(five.slot_at(180.0, 10.0), 3);
    }

    #[test]
    fn a_dragged_tile_or_tab_lands_at_its_slot_and_moves_in_front_of_the_tile_after_it() {
        let ids = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(place_at(&ids(&["a", "b", "c"]), "a", 2), ids(&["b", "c", "a"]));
        assert_eq!(place_at(&ids(&["a", "b", "c"]), "c", 0), ids(&["c", "a", "b"]));
        assert_eq!(place_at(&ids(&["a", "b"]), "x", 1), ids(&["a", "x", "b"]));
        assert_eq!(place_at(&ids(&["a", "b"]), "x", 9), ids(&["a", "b", "x"]));
        assert_eq!(before_id_for(&ids(&["b", "c", "a"]), 1, Some("open")).as_deref(), Some("a"));
        assert_eq!(before_id_for(&ids(&["b", "c", "a"]), 2, Some("open")).as_deref(), Some("open"));
        assert_eq!(before_id_for(&ids(&["b", "c", "a"]), 2, None), None);
    }

    #[test]
    fn the_grid_takes_a_drop_a_little_outside_its_edge() {
        let zone = GridZone {
            x: 10.0,
            y: 100.0,
            width: 230.0,
            height: 44.0,
            gap: 6.0,
            tile_height: 44.0,
            adaptive: false,
            rows: false,
            slots: Arc::default(),
        };
        assert!(over_zone(&zone, 5.0, 98.0, 8.0));
        assert!(!over_zone(&zone, 5.0, 160.0, 8.0));
    }
}

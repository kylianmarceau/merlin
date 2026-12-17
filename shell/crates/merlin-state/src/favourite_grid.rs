//! The favourite tiles' grid (`state/favouriteGrid.ts`): tiles share the
//! sidebar's width up to four across, then wrap in rows of four. A tile
//! dragged in the grid, or a tab dragged in to be pinned, takes the slot
//! under the pointer.

/// The most tiles in a row.
pub const GRID_COLUMNS: usize = 4;

/// Where the grid is on screen and how its tiles are spaced.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridZone {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub gap: f64,
    pub tile_height: f64,
    pub adaptive: bool,
}

/// How many tiles a row holds for `count` tiles.
pub fn columns_for(count: usize, width: Option<f64>) -> usize {
    let limit = width.map_or(GRID_COLUMNS, |w| GRID_COLUMNS.min((w / 76.0).floor().max(0.0) as usize));
    limit.min(count).max(1)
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

/// The slot nearest (x, y) among `count` slots.
pub fn slot_at(x: f64, y: f64, count: usize, width: f64, tile_height: f64, gap: f64, adaptive: bool) -> usize {
    let columns = columns_for(count, adaptive.then_some(width));
    let tile = tile_width(width, columns, gap);
    let column = ((x + gap / 2.0) / (tile + gap)).floor().clamp(0.0, columns as f64 - 1.0) as usize;
    let rows = count.div_ceil(columns).max(1);
    let row = ((y + gap / 2.0) / (tile_height + gap)).floor().clamp(0.0, rows as f64 - 1.0) as usize;
    (row * columns + column).min(count.saturating_sub(1))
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
    pub columns: usize,
    /// A tile's width and height.
    pub tile: (f64, f64),
    pub gap: f64,
    pub width: f64,
    pub adaptive: bool,
}

impl GridShape {
    /// The middle, from the grid's corner, of the tile dragged from slot
    /// `from` by (dx, dy).
    pub fn dragged_middle(&self, from: usize, dx: f64, dy: f64) -> (f64, f64) {
        let (x, y) = slot_origin(from, self.columns, self.tile, self.gap);
        (x + self.tile.0 / 2.0 + dx, y + self.tile.1 / 2.0 + dy)
    }

    /// The slot nearest (x, y) among `count`.
    pub fn slot_at(&self, x: f64, y: f64, count: usize) -> usize {
        slot_at(x, y, count, self.width, self.tile.1, self.gap, self.adaptive)
    }

    /// The other slot whose middle (x, y) rests on, with the tiles in their
    /// places: a dragged tile let go there makes a folder with it. Nearer
    /// is needed to reach it than to keep it (`merging`).
    pub fn merge_target<'a>(&self, ids: &'a [String], x: f64, y: f64, dragged: &str, merging: Option<&str>) -> Option<&'a str> {
        let slot = self.slot_at(x, y, ids.len());
        let target = ids.get(slot).filter(|id| *id != dragged)?;
        let (ox, oy) = slot_origin(slot, self.columns, self.tile, self.gap);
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
        let shape = GridShape { columns: 3, tile: (60.0, 41.0), gap: 6.0, width: 192.0, adaptive: false };
        let ids: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        // From the first slot, a tile's width and a gap right: the second slot's middle.
        let (x, y) = shape.dragged_middle(0, 66.0, 0.0);
        assert_eq!(shape.slot_at(x, y, 3), 1);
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
        assert_eq!([0, 1, 2, 4, 9].map(|n| columns_for(n, None)), [1, 1, 2, 4, 4]);
        assert_eq!(tile_width(230.0, 1, 6.0), 230.0);
        assert_eq!(tile_width(230.0, 2, 6.0), 112.0);
        assert_eq!(grid_height(4, 44.0, 6.0, GRID_COLUMNS), 44.0);
        assert_eq!(grid_height(5, 44.0, 6.0, GRID_COLUMNS), 94.0);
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
        assert_eq!(slot_at(10.0, 10.0, 2, 230.0, 44.0, 6.0, false), 0);
        assert_eq!(slot_at(200.0, 10.0, 2, 230.0, 44.0, 6.0, false), 1);
        assert_eq!(slot_at(-40.0, -40.0, 2, 230.0, 44.0, 6.0, false), 0);
        assert_eq!(slot_at(200.0, 60.0, 5, 230.0, 44.0, 6.0, false), 4);
        assert_eq!(slot_at(10.0, 60.0, 5, 230.0, 44.0, 6.0, false), 4);
        assert_eq!(slot_at(180.0, 10.0, 5, 230.0, 44.0, 6.0, false), 3);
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
        let zone = GridZone { x: 10.0, y: 100.0, width: 230.0, height: 44.0, gap: 6.0, tile_height: 44.0, adaptive: false };
        assert!(over_zone(&zone, 5.0, 98.0, 8.0));
        assert!(!over_zone(&zone, 5.0, 160.0, 8.0));
    }
}

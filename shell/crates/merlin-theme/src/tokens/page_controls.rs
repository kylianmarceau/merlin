//! The page controls: the panel under the button at the end of the toolbar's
//! address field.

pub const WIDTH: f32 = 276.0;
pub const RADIUS: f32 = 20.0;
/// From its edge to what is in it, and between its tiles.
pub const INSET: f32 = 10.0;
pub const GAP: f32 = 6.0;
/// Over each heading, over the rule at its foot, and under it.
pub const SECTION: f32 = 12.0;
pub const TILE: f32 = 36.0;
/// How many tiles share a row of extensions.
pub const ACROSS: usize = 4;
/// Something set for the site: its height, and the round its icon is in.
pub const FACT: f32 = 44.0;
pub const MARK: f32 = 26.0;
pub const FACT_INSET: f32 = 7.0;
/// The buttons at its foot.
pub const FOOT: f32 = 32.0;
/// A tile's edge line.
pub const LINE: f32 = 0.5;
/// The pin over an extension's corner.
pub const PIN: f32 = 16.0;

/// What is across from side to side, inside the insets.
pub const ROOM: f32 = WIDTH - 2.0 * INSET;
/// One of two and one of four in a row.
pub const HALF: f32 = (ROOM - GAP) / 2.0;
pub const QUARTER: f32 = (ROOM - 3.0 * GAP) / 4.0;

//! The tiles' drawing, on a square 16 units across from its middle, and the
//! bars that stand in for words.

/// The square the tiles are drawn on.
pub const UNITS: f32 = 16.0;
/// A tile's side and corner, and how far its middle is from the square's.
pub const TILE: f32 = 6.2;
pub const CORNER: f32 = 1.9;
pub const PLACE: f32 = 3.75;
/// The tick they make, corner by corner.
pub const TICK: [(f32, f32); 3] = [(-4.9, 0.5), (-1.6, 3.8), (5.0, -3.9)];
/// Its line at 16 points; a larger one's is a little thinner for its size.
pub const LINE: f32 = 1.904;
pub const LINE_EASES: f32 = 0.3;
/// How far across comes before how high, as they set off for it.
pub const LEFT_FIRST: f32 = 0.12;

/// A bar standing in for words.
pub const BAR: f32 = 8.0;
/// How wide the light that crosses the rows is, and how far it leans.
pub const LIGHT: f32 = 130.0;
pub const LIGHT_LEANS: f32 = 0.5;
/// Rows read later rise this far into place.
pub const OLDER_RISES: f32 = 8.0;

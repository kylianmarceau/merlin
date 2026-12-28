//! The panel the address field opens into while it is typed in.

/// How far it reaches past the toolbar's field: before it, where its icon
/// goes, and above and below it.
pub const BEFORE: f32 = 36.0;
pub const RISE: f32 = 11.5;
/// Past the sidebar's field, all round: there is no room for the icon.
pub const SIDE: f32 = 6.0;
pub const RADIUS: f32 = 24.0;
/// The middle of its icon, and of its rows' icons, from its left.
pub const ICON: f32 = 28.0;
pub const LEAD_SLOT: f32 = 2.0 * ICON;
/// The magnifying glass before the text, and before a search.
pub const LEAD: f32 = 18.0;
pub const GLYPH: f32 = 14.0;
/// Its rows, from its sides.
pub const INSET: f32 = 8.0;
pub const ROW: f32 = 36.0;
/// Above and below each row, and under the last one besides.
pub const ROW_GAP: f32 = 2.0;
pub const FOOT: f32 = 6.0;
/// Kept clear after the text.
pub const END: f32 = 20.0;

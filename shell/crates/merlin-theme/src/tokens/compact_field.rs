//! The field that opens a compact window from any app, floating over it.

pub const WIDTH: f32 = 560.0;
pub const LINE: f32 = 57.0;
/// How far down the screen it is, as a share of its height.
pub const DOWN: f32 = 0.24;
/// Clear all round it, for its shadow.
pub const ROUND: f32 = 60.0;
/// Where its text starts.
pub const TEXT: f32 = 54.0;
/// The most rows Chromium suggests, which its window has room for.
pub const ROWS: usize = 8;
/// A compact window narrower than this shows only the icon of "Open in Merlin".
pub const ROOM_FOR_WORDS: f32 = 460.0;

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
/// The window it becomes, and the least it keeps clear of the edges of the
/// screen.
pub const PAGE: (f32, f32) = (700.0, 620.0);
pub const CLEAR: f32 = 16.0;
/// The corners macOS gives that window, which the pane ends with: since
/// macOS 26, and before.
pub const PAGE_ROUND: f32 = 17.0;
pub const PAGE_ROUND_BEFORE: f32 = 10.0;

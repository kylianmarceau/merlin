//! The sizes of what lists can be worked with.

/// The ring a row is picked with, its line, and the square that takes the
/// press around it.
pub const RING: f32 = 18.0;
pub const RING_LINE: f32 = 1.5;
pub const RING_PRESS: f32 = 28.0;
/// The tick in it.
pub const RING_TICK: f32 = 12.0;
/// The gap between two picked rows that haven't grown together yet, half of
/// it on either side.
pub const PICKED_GAP: f32 = 3.0;

/// The bar at the foot of a list.
pub const BAR: f32 = 44.0;
/// How far it is from the foot, and how far it rises to get there.
pub const BAR_FOOT: f32 = 14.0;
pub const BAR_RISES: f32 = 62.0;
pub const BAR_LEFT: f32 = 16.0;
pub const BAR_RIGHT: f32 = 8.0;
pub const BAR_GAP: f32 = 6.0;
pub const BAR_LEAST: f32 = 60.0;

/// Past this a row that is let go has been thrown away.
pub const SWIPE_LINE: f32 = 92.0;
/// Least of it for a fling to count.
pub const SWIPE_LEAST: f32 = 40.0;
/// How wide the bin's room is, and how far from the row the red stays.
pub const SWIPE_BIN: f32 = 82.0;
pub const SWIPE_GAP: f32 = 6.0;
/// The red is all there after so much, and so is the bin, which starts later.
pub const SWIPE_RED: f32 = 18.0;
pub const SWIPE_BIN_AFTER: f32 = 20.0;
pub const SWIPE_BIN_OVER: f32 = 30.0;
/// The bin comes from this far to the side.
pub const SWIPE_BIN_SHIFT: f32 = 10.0;
/// A row that leaves goes this much further than its own width.
pub const SWIPE_PAST: f32 = 20.0;

/// How far rows leave to one side, and come from the other.
pub const WALK_LEAVES: f32 = 26.0;
pub const WALK_COMES: f32 = 34.0;

/// How far a new result rises to its place.
pub const RESULT_RISES: f32 = 6.0;

/// Every row of the Library, whatever it lists.
pub const ROW: f32 = 40.0;

/// How far past a row's middle the one dragged takes its place; a folder
/// waits a little longer, so there is time to drop into it.
pub const ORDER_PLACE: f32 = 17.0;
pub const ORDER_FOLDER: f32 = 10.0;
/// Near an edge the list runs along.
pub const ORDER_EDGE: f32 = 44.0;
/// How far past the ends of the list it can be held.
pub const ORDER_PAST: f32 = 8.0;
/// Its shadow.
pub const ORDER_SHADE: crate::tokens::shadow::Shadow =
    crate::tokens::shadow::Shadow { opacity: 0.16, radius: 12.0, offset_y: 8.0 };
/// Where in a row its icon's middle is: a row that goes into a folder
/// shrinks about that.
pub const ORDER_ICON: f32 = 16.0;

/// The ruler's strip, how far its marks stay from either end, and each mark.
pub const RULER: f32 = 46.0;
pub const RULER_ENDS: f32 = 12.0;
pub const RULER_RIGHT: f32 = 12.0;
pub const RULER_LINE: f32 = 2.0;
pub const RULER_MARK: f32 = 6.0;
pub const RULER_MORE: f32 = 12.0;
pub const RULER_REACH: f32 = 20.0;
pub const RULER_NEAR: f32 = 44.0;
/// Marks are never closer together than this, nor further apart than that.
pub const RULER_STEP: f32 = 4.0;
pub const RULER_APART: f32 = 22.0;
/// The plate that says the day.
pub const PLATE: f32 = 40.0;
pub const PLATE_RIGHT: f32 = 56.0;
pub const PLATE_FROM: f32 = 8.0;
pub const PLATE_ENDS: f32 = 6.0;

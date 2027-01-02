//! The sizes of what Merlin tells of things with: notes over the foot of the
//! page, and the ring that says how long one stays.

use super::shadow::Shadow;

/// A note behind another stands so much higher; fanned out they are this far
/// apart.
pub const NOTE_BEHIND: f32 = 8.0;
pub const NOTE_GAP: f32 = 7.0;
/// So many are seen in the pile, and fanned out.
pub const NOTES_SEEN: usize = 3;
pub const NOTES_FANNED: usize = 5;

/// The ring around a note's cross, its line, the cross in it, and how strong
/// the ring is where it has run out.
pub const COUNTDOWN: f32 = 20.0;
pub const COUNTDOWN_RING: f32 = 17.0;
pub const COUNTDOWN_LINE: f32 = 1.5;
pub const COUNTDOWN_CROSS: f32 = 5.0;
pub const COUNTDOWN_CROSS_LINE: f32 = 1.4;
pub const COUNTDOWN_TRACK: f32 = 0.25;

/// The ring round a match in a page: how far outside the words its edge is,
/// across and down, its line, its corners, and the light line round it that
/// keeps it clear of any page.
pub const HOP_OUT: (f32, f32) = (4.0, 3.0);
pub const HOP_LINE: f32 = 2.5;
pub const HOP_ROUND: f32 = 7.0;
pub const HOP_EDGE: f32 = 1.0;
pub const HOP_EDGE_INK: f32 = 0.7;
pub const HOP_SHADOW: Shadow = Shadow { opacity: 0.3, radius: 4.0, offset_y: 2.0 };

/// A panel that pours out of its button begins with corners this round, and
/// is never smaller than this.
pub const PLATE_ROUND: f32 = 9.0;
pub const PANE_LEAST: f32 = 20.0;

/// What a small pill says beside its buttons: the room between its parts and
/// at its ends, the most of a name it shows, and its marks.
pub const ASIDE_GAP: f32 = 8.0;
pub const ASIDE_LEFT: f32 = 7.0;
pub const ASIDE_RIGHT: f32 = 8.0;
pub const ASIDE_NAME: f32 = 168.0;
pub const ASIDE_FILE: f32 = 17.0;
/// Its button, and the room a number in it always takes.
pub const ASIDE_BUTTON: f32 = 20.0;
pub const ASIDE_NUMBER: f32 = 33.0;
/// The most it takes of the row, and the least it leaves the tabs: with less
/// room than that it says nothing.
pub const ASIDE_MOST: f32 = 340.0;
pub const ASIDE_LEAVES: f32 = 220.0;

/// The line that says what is wrong with what was typed.
pub const MISTAKE: f32 = 34.0;
pub const MISTAKE_GAP: f32 = 7.0;

/// How far a folder's small icons draw apart, and how high they rise on
/// their way to its panel.
pub const FAN_APART: f32 = 2.5;
pub const FAN_RISES: f32 = 5.0;

/// The chip a link flies to its tab as: its height, where its words begin,
/// the room after them, the widest it is, and how far it lifts off.
pub const CHIP: f32 = 26.0;
pub const CHIP_WORDS: f32 = 29.0;
pub const CHIP_END: f32 = 11.0;
pub const CHIP_MOST: f32 = 240.0;
pub const CHIP_LIFTS: f32 = 8.0;

/// The pill that drops from the window's top edge: how tall it is and how far
/// from the edge, the room before what it says, after words and after a key,
/// and between.
pub const DROPPED: f32 = 44.0;
pub const DROPPED_TOP: f32 = 16.0;
pub const DROPPED_BEFORE: f32 = 14.0;
pub const DROPPED_AFTER: (f32, f32) = (14.0, 12.0);
pub const DROPPED_GAP: f32 = 7.0;
/// Its key: how much further from the words, the room in it, how round it
/// is, how far it goes down, and how much of the ink its face and its side
/// have.
pub const DROPPED_KEY_AWAY: f32 = 6.0;
pub const DROPPED_KEY: (f32, f32) = (9.0, 4.0);
pub const DROPPED_KEY_ROUND: f32 = 7.0;
pub const DROPPED_KEY_SINKS: f32 = 2.0;
pub const DROPPED_KEY_INK: (f32, f32) = (0.17, 0.3);
/// How strongly it fills.
pub const DROPPED_FILL: f32 = 0.62;
/// A pointer this far from the top edge brings a page's back. At the very
/// edge the Mac's menus and the window's own buttons come down over this
/// much of the page, and it goes below them.
pub const DROPPED_NEAR: f32 = 34.0;
pub const DROPPED_MENUS: f32 = 52.0;

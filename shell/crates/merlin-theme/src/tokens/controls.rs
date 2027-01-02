//! Sizes that controls take on only while they are used.

/// The drop over a slider's thumb: its size, its point's height and half
/// width, how far its middle stands over the thumb's, how far it rises as it
/// comes, and the height over it that it grows and leans about.
pub const DROP: (f32, f32) = (46.0, 26.0);
pub const DROP_POINT: (f32, f32) = (5.0, 5.0);
pub const DROP_STANDS: f32 = 48.0;
pub const DROP_RISE: f32 = 18.0;
pub const DROP_PIVOT: f32 = 38.0;
/// The dot that marks the usual setting: its size, and how far under the
/// track's middle it is.
pub const MARK: (f32, f32) = (3.0, 8.0);

/// The list a pop-up unfolds into: a row, the room around them all, the tick
/// before the words and what follows the longest of them.
pub const CHOICE: f32 = 26.0;
pub const CHOICES_INSET: f32 = 5.0;
pub const CHOICE_TICK: f32 = 20.0;
pub const CHOICE_END: f32 = 12.0;
/// How far from its place a row comes.
pub const CHOICE_FROM: f32 = 9.0;
/// The list is at most this tall, so that a row cut in half says there are
/// more, and stays this far from the window's edges.
pub const CHOICES_TALL: f32 = 382.0;
pub const CHOICES_ENDS: f32 = 8.0;

/// The keys under a shortcut that is being chosen: their row, a cap and the
/// last one, the room between and over them, how round they are, the side
/// that shows under a cap at rest, how far it sinks, and from how far below
/// it rises.
pub const KEYS: f32 = 74.0;
pub const KEY: (f32, f32) = (54.0, 44.0);
pub const KEY_LAST: f32 = 66.0;
pub const KEY_GAP: f32 = 8.0;
pub const KEYS_TOP: f32 = 12.0;
pub const KEY_ROUND: f32 = 9.0;
pub const KEY_SIDE: f32 = 3.0;
pub const KEY_SIDE_SHADE: f32 = 0.32;
pub const KEY_SINKS: f32 = 2.5;
pub const KEY_RISES: f32 = 8.0;
/// A sign on its cap: its size and line, and how much lower Control's has to
/// stand to look level with the others.
pub const SIGN: (f32, f32) = (16.0, 19.0);
pub const SIGN_LOWER: f32 = 3.0;
/// In the button each has at least this much room, this far apart.
pub const SIGN_ROOM: f32 = 13.0;
pub const SIGN_GAP: f32 = 3.0;

/// The divider between two pages: its grip, how long that is as it comes, and
/// how far past the gap it can be taken hold of on either side. No further:
/// a page's scroll bar is right there.
pub const GRIP: f32 = 4.0;
pub const GRIP_FROM: f32 = 12.0;
pub const GRIP_LONG: f32 = 40.0;
pub const GRIP_REACH: f32 = 2.0;
/// The pill with the first page's share: its size, how far above the middle
/// it stands, and how large it comes.
pub const SHARE: (f32, f32) = (54.0, 28.0);
pub const SHARE_ABOVE: f32 = 24.0;
pub const SHARE_FROM: f32 = 0.9;
/// A page about to go: how much of its colour covers it, and its icon's size
/// with where that starts and how much it grows.
pub const LEAVES_DIM: f32 = 0.86;
pub const LEAVES_ICON: f32 = 28.0;
pub const LEAVES_FROM: f32 = 0.5;
pub const LEAVES_GROWS: f32 = 0.7;

/// The line at the foot of a player: how thick it is, and once it is pointed
/// at, how far in from the sides and up from the foot, and its knob. The
/// pointer finds it this far up, and the words above rise to make room.
pub const SCRUB_LINE: (f32, f32) = (3.0, 6.0);
pub const SCRUB_SIDES: f32 = 10.0;
pub const SCRUB_FOOT: f32 = 4.0;
pub const SCRUB_KNOB: f32 = 10.0;
pub const SCRUB_REACH: f32 = 13.0;
pub const SCRUB_RISES: f32 = 3.0;

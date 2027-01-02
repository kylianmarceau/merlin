//! The sizes of what Merlin asks with: the disc a site's question leads with,
//! and the dots of a word typed in secret.

/// A question's panel and its corners, and the room inside it.
pub const PANEL: f32 = 300.0;
pub const ROUND: f32 = 20.0;
pub const INSET: f32 = 14.0;
/// Between its buttons, and above them.
pub const BUTTONS_GAP: f32 = 7.0;

/// The disc, its symbol, and the ring that leaves it.
pub const DISC: f32 = 44.0;
pub const SYMBOL: f32 = 22.0;
pub const RING: f32 = 2.0;
/// The badge on it, its rim, and how far it hangs over the edge.
pub const BADGE: f32 = 19.0;
pub const BADGE_RIM: f32 = 2.0;
pub const BADGE_OVER: f32 = 3.0;
pub const BADGE_TICK: f32 = 12.0;
/// The line that strikes its symbol out, from here to there on the disc,
/// cut out of it by this much on both sides together.
pub const STRIKE: [(f32, f32); 2] = [(13.0, 12.0), (31.0, 33.0)];
pub const STRIKE_LINE: f32 = 3.0;
pub const STRIKE_EDGE: f32 = 2.5;
/// How light the grey is that a disc told no turns to, black to white.
pub const PALE: f64 = 0.48;

/// A place on a map in a square of sixteen: its line, the middle of its head
/// and how round it is, how far down its sides bend in, its foot and its eye.
pub const PIN_UNITS: f32 = 16.0;
pub const PIN_LINE: f32 = 1.5;
pub const PIN_HEAD: f32 = 6.6;
pub const PIN_ROUND: f32 = 4.6;
pub const PIN_BEND: f32 = 3.7;
pub const PIN_FOOT: f32 = 14.4;
pub const PIN_EYE: f32 = 1.7;

/// A place in a secret word, and the dot in it.
pub const PLACE: f32 = 10.0;
pub const DOT: f32 = 7.0;

/// The eye in a square of sixteen: its corners, how far its lids bend shut
/// and open, its pupil and its line.
pub const EYE: f32 = 16.0;
pub const EYE_CORNERS: (f32, f32) = (1.5, 14.5);
pub const EYE_SHUT: f32 = 11.6;
pub const EYE_OPEN: (f32, f32) = (-0.6, 16.6);
pub const PUPIL: f32 = 2.1;
pub const EYE_LINE: f32 = 1.3;

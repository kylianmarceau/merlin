//! How a drag's speed is taken as it is let go.

use super::{Duration, ms};

/// How much the newest move counts against the ones before it.
pub const NEWEST: f32 = 0.6;
/// Moves closer together than this, in milliseconds, count as this far apart.
pub const LEAST_GAP: u64 = 4;
/// Held still for this long before it is let go, a drag has no speed.
pub const STOPPED: Duration = ms(90);

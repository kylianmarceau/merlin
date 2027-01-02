//! How Merlin asks: a site's question, whose symbol acts out what it is about
//! and takes the answer, and a word that is typed in secret.

use super::{Duration, Presence, Spring, ms};

/// The question's panel.
pub const PANEL: Presence = Presence { enter: ms(260), exit: ms(130), scale_from: 0.9, shift_from: -8.0, spring_in: true };
/// The symbol acts this long after the panel opens, and then every
/// [`super::acts::AGAIN`]. Each time a ring leaves its disc, which grows to
/// this and fades from that.
pub const FIRST: Duration = ms(220);
pub const RING: Duration = ms(900);
pub const RING_GROWS: f64 = 0.75;
pub const RING_SHOWS: f64 = 0.5;

/// Allowed: a badge pops up on the disc and its tick draws in it.
pub const TICK_AFTER: Duration = ms(90);
pub const TICK: Duration = ms(200);
/// Blocked: a line strikes the symbol out, which dims to this.
pub const STRIKE: Duration = ms(180);
pub const STRUCK: f64 = 0.55;
/// The disc loses this much of its colour.
pub const PALES: f64 = 0.6;
/// From an answer to the panel's folding.
pub const SAID: Duration = ms(620);

/// The disc then flies to the button that keeps the answer, getting this
/// small, and fades at the very end. The button nods, so many points a second.
pub const FLIGHT: Duration = ms(340);
pub const LANDS: f64 = 0.36;
pub const SIDEWAYS: f64 = 2.2;
pub const UPWARDS: f64 = 1.6;
pub const FADES: f64 = 6.0;
pub const NOD: f64 = -90.0;
pub fn nods() -> Spring {
    Spring::response(0.34, 0.4)
}

/// A word typed in secret, and looked at.
pub mod secret {
    use super::super::{Duration, Spring, ms};

    /// A dot comes as its letter is typed, and goes as it is taken out.
    pub fn pops() -> Spring {
        Spring::response(0.32, 0.45)
    }
    pub fn goes() -> Spring {
        Spring::response(0.12, 1.0)
    }
    /// A dot turns into its letter, and back.
    pub fn turns() -> Spring {
        Spring::response(0.3, 0.7)
    }
    /// The eye's lid.
    pub fn lid() -> Spring {
        Spring::response(0.3, 0.62)
    }
    /// One place after the next, and all of a long word within this.
    pub const APART: Duration = ms(20);
    pub const WITHIN: Duration = ms(400);
    /// How small a letter is as it begins.
    pub const LETTER_FROM: f64 = 0.5;
}

//! What a small mark does as it takes effect: a bookmark bursting into
//! petals, two sheets closing into a tick, play melting into pause, and a
//! button that has to be held.

/// A bookmark being made. Taken back, it only settles.
pub mod bookmark {
    use super::super::{Duration, ms};

    /// The bookmark under the pointer's press, and how it starts again when
    /// it is taken back.
    pub const HELD: f64 = 0.7;
    /// A disc grows over the first share, and from the second opens into a
    /// ring, which fades from the third.
    pub const RING: Duration = ms(420);
    pub const GROWN: f64 = 0.5;
    pub const OPENS: f64 = 0.3;
    pub const FADES: f64 = 0.8;
    /// The filled bookmark pops in after this long.
    pub const MARK_AFTER: Duration = ms(130);
    /// The petals set off, and are gone.
    pub const PETALS_AFTER: Duration = ms(110);
    pub const PETALS: Duration = ms(640);
    /// A petal is as large as it gets after this share of its way.
    pub const PETAL_GROWN: f64 = 0.2;
    pub const PETAL_SIZE: f64 = 0.62;
    /// Degrees it turns on the way, and points it falls.
    pub const PETAL_TURNS: f64 = 50.0;
    pub const PETAL_FALLS: f64 = 5.0;
    /// Everything has come to rest by then.
    pub const SETTLED: Duration = ms(1100);
}

/// A link copied: a light along it, and the two sheets closing into a tick.
pub mod copied {
    use super::super::{Duration, ms};

    /// The light's way across, from this far before the words to this far
    /// past them, as shares of their width, and half its own width.
    pub const LIGHT: Duration = ms(620);
    pub const FROM: f64 = -0.35;
    pub const TO: f64 = 1.25;
    pub const HALF: f64 = 0.21;
    /// The sheets close up by so many of their sixteenths each, fade from
    /// this share of the way, and the tick is there from the next.
    pub const CLOSE: f64 = 1.4;
    pub const SHEETS_FADE: f64 = 0.55;
    pub const TICK_FROM: f64 = 0.7;
    pub const TICK_SIZE: f64 = 0.6;
}

/// Play and pause, one shape; and the arrows that skip.
pub mod player {
    use super::super::{Duration, Spring, ms};

    pub fn melt() -> Spring {
        Spring::response(0.34, 0.62)
    }
    /// The whole glyph dips to this as it changes.
    pub const DIP: f64 = 0.84;
    /// An arrow leaves by so many points the way it points, as its twin
    /// comes in behind it.
    pub fn skip() -> Spring {
        Spring::response(0.38, 0.8)
    }
    pub const SKIPS: f64 = 17.0;
    /// The title before leaves by this share of its line, and the next one
    /// rolls in from this far the other way.
    pub const LEAVES: Duration = ms(150);
    pub const LEAVES_BY: f64 = 0.7;
    pub const ROLLS: Duration = ms(300);
    pub const ROLLS_FROM: f64 = 0.8;
}

/// A button that does what can't be undone: it has to be held down.
pub mod hold {
    use super::super::{Duration, ms};

    pub const FILLS: Duration = ms(900);
    /// Let go, it drains, from full in this long.
    pub const DRAINS: Duration = ms(260);
    /// What it says while it is held stays this long after.
    pub const SAYS: Duration = ms(520);
    /// Filled, it takes effect with a small kick from this size.
    pub const KICK: f64 = 0.96;
    /// How far down it is while it is held.
    pub const HELD: f64 = 0.98;
    /// What it did stays on it this long.
    pub const DONE: Duration = ms(2600);
}

/// The light that follows the pointer over a panel of glass tiles.
pub mod torch {
    use super::super::Spring;

    pub fn follows() -> Spring {
        Spring::response(0.08, 1.0)
    }
    pub fn fades() -> Spring {
        Spring::response(0.34, 1.0)
    }
}

/// Dots that lean towards the pointer, and the ring a press sends out
/// through them.
pub mod lean {
    use super::super::{Duration, Spring, ms};

    pub fn follows() -> Spring {
        Spring::response(0.2, 0.9)
    }
    pub fn fades() -> Spring {
        Spring::response(0.4, 1.0)
    }
    /// How near the pointer has to be, in points, and how the pull eases off
    /// on the way out there.
    pub const NEAR: f64 = 64.0;
    pub const EASES: f64 = 1.5;
    /// A dot goes this share of the way to the pointer, and so many points at
    /// most; it grows and brightens by these.
    pub const SHARE: f64 = 0.35;
    pub const MOST: f64 = 4.5;
    pub const GROWS: f64 = 0.28;
    pub const LIGHTENS: f64 = 0.35;
    /// How fast the ring runs, in points a second, and for how long.
    pub const RUNS: f64 = 380.0;
    pub const LASTS: Duration = ms(1100);
    /// How strong it still is, for the share of its time that is left.
    pub const DIES: f64 = 1.2;
    /// How far on either side of it dots feel it, how far it pushes them out,
    /// and by how much they grow and brighten as it passes.
    pub const WIDE: f64 = 34.0;
    pub const PUSHES: f64 = 6.0;
    pub const SWELLS: f64 = 0.5;
    pub const LIGHTS: f64 = 0.4;
}

/// The seal of a big moment: it pops in turning, and then its tick draws.
pub mod seal {
    use super::super::{Duration, ms};

    /// How far back it is turned as it starts, in degrees.
    pub const TURNS: f64 = 50.0;
    pub const TICK_AFTER: Duration = ms(150);
    pub const TICK: Duration = ms(200);
    /// How long after a note has come its petals leave it: it is in place.
    pub const PETALS_AFTER: Duration = ms(240);
    /// How long after the window has opened Merlin says it is a newer one.
    pub const NEWS_AFTER: Duration = ms(900);
    /// How often macOS is asked whether the person has said yes, and for how
    /// many times.
    pub const ASKS_EVERY: Duration = ms(400);
    pub const ASKS: usize = 300;
}

/// A handful of petals thrown up from a button, for the few big moments.
pub mod petals {
    use super::super::{Duration, ms};

    pub const MANY: usize = 18;
    /// They leave in a fan this wide (radians), at so many points a second.
    pub const FAN: f64 = 2.1;
    pub const SPEED: (f64, f64) = (250.0, 430.0);
    /// What slows them each second, and how fast they then fall.
    pub const DRAG: f64 = 2.3;
    pub const FALL: f64 = 520.0;
    /// They sway by so many points a second, and turn as fast as this.
    pub const SWAY: f64 = 26.0;
    pub const SPIN: f64 = 210.0;
    pub const FLUTTER: (f64, f64) = (4.0, 7.0);
    pub const SIZE: (f64, f64) = (0.62, 1.05);
    /// The last sets off this long after the first.
    pub const APART: Duration = ms(60);
    pub const FADES_AFTER: Duration = ms(1050);
    pub const FADES: Duration = ms(650);
}

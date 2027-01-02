//! What waiting looks like: the tiles, the light over words and rows that
//! are on their way, and a bar that doesn't know its length yet.

/// Three tiles on a square of four places, taking turns to slide into the
/// empty one. They fly together into a tick when the wait is over, or make
/// way for what was waited for.
pub mod tiles {
    use super::super::{Curve, Duration, Spring, ms};

    /// One tile sets off this often, and how it slides.
    pub const STEP: Duration = ms(440);
    pub fn slide() -> Spring {
        Spring::response(0.27, 0.74)
    }
    /// A slide may pass its place by this much of the way.
    pub const PAST: f64 = 1.03;
    /// How strongly a tile shows at rest; the one that moves comes up to
    /// full strength over the first share of a step, and goes back over the
    /// second share of the next.
    pub const REST: f64 = 0.48;
    pub const LIGHTS: f64 = 2.2;
    pub const DIMS: f64 = 1.3;
    /// Coming in, from this size.
    pub const COME: Duration = ms(260);
    pub const COME_FROM: f64 = 0.6;
    /// Making way for what was waited for, down to this size.
    /// What they make way for pops in from this size, and has settled by then.
    pub const MARK_FROM: f64 = 0.4;
    pub const MARK_SETTLES: Duration = ms(900);
    pub const GO: Duration = ms(200);
    pub const GO_TO: f64 = 0.55;
    /// Turning into the tick: they all light up over the first share, then
    /// set off a little apart.
    pub const TICK: Duration = ms(580);
    pub const LIT: f64 = 0.24;
    pub const APART: f64 = 0.13;
    pub const FLIGHT: f64 = 0.74;
    pub const LAND: Curve = Curve::Bezier(0.32, 0.1, 0.12, 1.0);
    /// A tile draws out into its stretch of the tick over the rest of its
    /// flight from here on.
    pub const DRAWS: f64 = 0.62;
    /// The tick swells by this much as it is made.
    pub const SWELL: f64 = 0.14;
    /// With Reduce Motion the tiles stand still: their strength, and how far
    /// it swings `BREATHS` radians a second.
    pub const STILL: f64 = 0.72;
    pub const BREATH: f64 = 0.28;
    pub const BREATHS: f64 = 3.2;
}

/// Words with a light passing over them while something works.
pub mod words {
    use super::super::{Duration, Spring, ms};

    pub const ROUND: Duration = ms(1700);
    /// How strong the words are where the light isn't.
    pub const REST: f64 = 0.55;
    /// The light's width as a share of the words', and how far outside them
    /// it starts and ends.
    pub const WIDTH: f64 = 0.52;
    pub const OUTSIDE: f64 = 0.35;
    /// New words roll up into the place of the old ones.
    pub fn roll() -> Spring {
        Spring::response(0.34, 0.9)
    }
}

/// Rows of a list that is still loading.
pub mod rows {
    use super::super::{Duration, Spring, ms};

    /// A list that is there sooner than this never shows them.
    pub const LATE: Duration = ms(150);
    /// One light crosses all of them.
    pub const ROUND: Duration = ms(1600);
    /// How strong a bar is out of the light, and in it.
    pub const REST: f64 = 0.45;
    /// A bar growing to the width of its words, crossing over into them.
    pub fn width() -> Spring {
        Spring::response(0.34, 0.85)
    }
    pub const CROSS: Duration = ms(160);
    /// By then a row that arrived is as it will stay.
    pub const SETTLES: Duration = ms(700);
    /// The icon pops in from this size, where a dot fades out.
    pub const ICON_FROM: f64 = 0.6;
    pub const DOT_FADES: Duration = ms(200);
    /// As its turn comes a row's bars are as bright as under the light.
    pub const LIT: Duration = ms(40);
    /// Rows read later rise into place, one after another.
    pub const OLDER: Duration = ms(260);
    pub const OLDER_NEXT: Duration = ms(60);
}

/// A bar of how far something has come.
pub mod bar {
    use super::super::{Duration, Spring, ms};

    /// While the size isn't known a run of light crosses it this often. Its
    /// head is there after the first share, its tail sets off after the second.
    pub const ROUND: Duration = ms(1300);
    pub const HEAD: f64 = 0.7;
    pub const TAIL: f64 = 0.3;
    /// From one report to the next, never past it.
    pub fn fill() -> Spring {
        Spring::response(0.5, 1.0)
    }
    /// Full, a glint crosses it, this wide, and then it folds away.
    pub const FULL: Duration = ms(380);
    pub const GLINT: Duration = ms(300);
    pub const GLINT_WIDTH: f64 = 0.3;
    pub const DONE: Duration = ms(680);
}

/// A button that does its own waiting.
pub mod button {
    use super::super::{Duration, Spring, ms};

    /// Its width, following its words.
    pub fn width() -> Spring {
        Spring::response(0.34, 0.78)
    }
    /// How much of it is filled, from one report to the next.
    pub fn fill() -> Spring {
        Spring::response(0.4, 1.0)
    }
    /// The old words go up by so many points, the new ones come up from
    /// below.
    pub const LEAVE: Duration = ms(130);
    pub const UP: f32 = 12.0;
    pub const ARRIVE: Duration = ms(240);
    pub const FROM: f32 = 14.0;
    /// From here on what fills it covers it.
    pub const COVERS: f64 = 0.995;
    /// Done and full, what filled it stays a moment and then clears.
    pub const CLEARS_AFTER: Duration = ms(260);
    pub const CLEARS: Duration = ms(300);
}

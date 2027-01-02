//! How one pop-up goes from owner to owner: it slides over, and what it says
//! changes on the way.

use super::{Duration, Spring, ms};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passage {
    /// Its place and its width, and its height.
    pub slide: Spring,
    pub grow: Spring,
    /// The old words leave; a moment later the new ones arrive, each by so
    /// many points, from the side it is heading to.
    pub leave: Duration,
    pub after: Duration,
    pub arrive: Duration,
    pub shift: f32,
}

/// The tip under a button.
pub mod tip {
    use super::{Duration, Passage, Spring, ms};

    pub fn passage() -> Passage {
        Passage {
            slide: Spring::response(0.26, 0.86),
            grow: Spring::response(0.26, 1.0),
            leave: ms(90),
            after: ms(40),
            arrive: ms(170),
            shift: 10.0,
        }
    }
    /// It stays this long after the pointer leaves its button, so the next
    /// one finds it still there.
    pub const STAYS: Duration = ms(110);
    /// Fainter than this, it is simply at the next one.
    pub const SLIDES_FROM: f64 = 0.2;
}

/// The card beside a tab.
pub mod card {
    use super::{Passage, Spring, ms};

    pub fn passage() -> Passage {
        Passage {
            slide: Spring::response(0.3, 0.86),
            grow: Spring::response(0.3, 1.0),
            leave: ms(90),
            after: ms(50),
            arrive: ms(180),
            shift: 12.0,
        }
    }
}

/// A space's colour running out over the window from where it was picked.
pub mod spread {
    use super::super::Curve;
    use super::{Duration, ms};

    pub const LENGTH: Duration = ms(760);
    pub const CURVE: Curve = Curve::Bezier(0.35, 0.1, 0.35, 1.0);
    /// How wide its front is, from none of the colour to all of it.
    pub const SOFT: f32 = 150.0;
    /// How much lighter the middle of the front is, of 255: in the dark, and
    /// in the light.
    pub const CREST: (f32, f32) = (16.0, 9.0);
    /// How much larger a dot is while the front passes it.
    pub const SWELLS: f32 = 0.35;
    /// The native backdrop's picture has a pixel every so many points while
    /// one is on its way.
    pub const PIXEL: f32 = 12.0;
    /// So many run at once: with one more the first is all there.
    pub const MOST: usize = 3;
    /// Highlights turn as the front passes here, among the first tabs.
    pub const ACCENT_AT: (f32, f32) = (140.0, 20.0);
}

/// The ring that goes from match to match as you look for words in a page.
pub mod hop {
    use super::super::controls::Gait;
    use super::{Duration, Spring, ms};

    pub fn gait() -> Gait {
        Gait { lead: Spring::response(0.2, 0.84), tail: Spring::response(0.34, 0.8) }
    }
    pub fn comes() -> Spring {
        Spring::response(0.18, 1.0)
    }
    pub fn goes() -> Spring {
        Spring::response(0.5, 1.0)
    }
    /// So long after it set off.
    pub const STAYS: Duration = ms(1100);
    /// Round the first match it closes from this large.
    pub const FROM: f64 = 1.3;
    pub fn bounce() -> Spring {
        Spring::response(0.26, 0.4)
    }
    /// Landing, so long after it set off, it is knocked larger this fast.
    pub const LANDS: Duration = ms(190);
    pub const KNOCK: f64 = 1.6;
}

/// A link opened behind the page: a chip with its words lifts off it and
/// flies to the new tab, sideways first and then up.
pub mod lands {
    use super::super::Curve;
    use super::{Duration, Spring, ms};

    /// A tab that opens this soon after the pointer was pressed came from there.
    pub const FROM_PRESS: Duration = ms(1200);
    pub const LIFTS: Duration = ms(90);
    pub const FLIES: Duration = ms(350);
    /// How much sooner it is across than up: 1 - (1 - t)^a and t^b.
    pub const SIDEWAYS: f64 = 2.3;
    pub const UPWARD: f64 = 1.9;
    /// Its words fold away between these parts of the flight.
    pub const FOLDS: (f64, f64) = (0.075, 0.815);
    pub const FROM_SCALE: f64 = 0.8;
    pub const LANDS_SCALE: f64 = 0.92;
    /// Its tab opens meanwhile, on a spring of 0.34 s.
    pub const OPENS: (Duration, Curve) = (ms(500), Curve::Sprung(0.68, 0.9));
    /// The title comes in from so many points to the left.
    pub const TITLE: Duration = ms(170);
    pub const TITLE_FROM: f32 = 7.0;
    /// The tab is knocked down by it, two points.
    pub fn dips() -> Spring {
        Spring::response(0.3, 0.42)
    }
    pub const DIP_SPEED: f64 = 70.0;
    pub const SETTLED: Duration = ms(700);
    /// So many fly at once; any more simply open.
    pub const MOST: usize = 6;
}

//! How switches, choices, sliders and steppers move.

use super::Spring;

/// Two ends that move on springs of their own: the one in front is quicker,
/// so what lies between them reaches over and then draws itself together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gait {
    pub lead: Spring,
    pub tail: Spring,
}

impl Gait {
    fn new(lead: (f64, f64), tail: (f64, f64)) -> Self {
        Self { lead: Spring::response(lead.0, lead.1), tail: Spring::response(tail.0, tail.1) }
    }
    /// Both ends alike: it slides over in one piece.
    pub fn whole(spring: Spring) -> Self {
        Self { lead: spring, tail: spring }
    }
}

/// An on/off switch.
pub mod switch {
    use super::Gait;

    pub fn gait() -> Gait {
        Gait::new((0.2, 0.84), (0.38, 0.74))
    }
    /// How much thinner the thumb is at its longest.
    pub const THIN: f32 = 0.2;
    /// A press that has moved this far drags the thumb.
    pub const DRAG: f32 = 3.0;
    /// Let go faster than this, in points a second, the side it is thrown to
    /// counts; slower, the nearer one.
    pub const FLICK: f32 = 160.0;
}

/// One choice of a few, side by side.
pub mod segments {
    use super::Gait;

    pub fn gait() -> Gait {
        Gait::new((0.22, 0.82), (0.4, 0.78))
    }
    pub const THIN: f32 = 0.16;
}

/// The divider between two pages side by side.
pub mod divider {
    use super::super::{Curve, Duration, ms};
    use super::Spring;

    /// Under the hand.
    pub fn held() -> Spring {
        Spring::response(0.1, 1.0)
    }
    /// Back to half and half.
    pub fn half() -> Spring {
        Spring::response(0.42, 0.74)
    }
    pub fn step() -> Spring {
        Spring::response(0.2, 1.0)
    }
    pub fn pill() -> Spring {
        Spring::response(0.22, 0.9)
    }
    /// A page pushed away, and the other taking the room, on a spring of
    /// 0.38 s.
    pub const GOES_IN: (Duration, Curve) = (ms(560), Curve::Sprung(0.68, 0.88));
    /// It catches at these shares, from so many points.
    pub const PLACES: [f64; 3] = [1.0 / 3.0, 0.5, 2.0 / 3.0];
    pub const CATCHES: f32 = 12.0;
    /// A page with less than this goes, and it dims from one of these shares
    /// to the other.
    pub const GOES: f64 = 0.22;
    pub const DIMS: (f64, f64) = (0.3, 0.2);
    /// The least a page has under the hand, and with the keyboard.
    pub const LEAST: f64 = 0.03;
    pub const LEAST_STEPPED: f64 = 0.25;
    pub const STEP: f64 = 0.05;
    /// The share is said so long after a drag, and after a key or a click.
    pub const SAYS: Duration = ms(500);
    pub const SAYS_STEPPED: Duration = ms(900);
}

/// The line that says how far along a track is.
pub mod scrub {
    use super::super::{Duration, ms};

    /// It stays grown so long once the pointer has left it.
    pub const LINGERS: Duration = ms(260);
    /// Seconds an arrow key goes.
    pub const STEP: f64 = 10.0;
    /// How long a page has to say that it is where it was asked to go.
    pub const ANSWERS: Duration = ms(2500);
    /// Steps of less than this many points are the track going on by itself,
    /// which needs no spring.
    pub const CREEPS: f64 = 1.5;
    /// The soonest and the latest it draws itself again, in seconds.
    pub const SOONEST: f64 = 0.25;
    pub const LATEST: f64 = 60.0;
    /// It rests this close to its place, as a share.
    pub const STILL: f64 = 0.000_5;
}

/// The ring round the chosen one of a few pictures.
pub mod pictures {
    use super::{Gait, Spring};

    pub fn ring() -> Gait {
        Gait::new((0.24, 0.9), (0.42, 0.86))
    }
    /// A picture lifting under the pointer and leaning with it, and how far
    /// it comes up. `tokens::pictures` has how far what it shows shifts.
    pub fn lift() -> Spring {
        Spring::response(0.34, 0.9)
    }
    pub const LIFT: f32 = 2.0;
    pub const PRESS: f64 = 0.97;
    /// What a picture shows turning from day to night, or taking the tint.
    pub fn turns() -> Spring {
        Spring::response(0.3, 1.0)
    }
    /// The tabs in it crossing from the top of the window to its side.
    pub fn crosses() -> Spring {
        Spring::response(0.5, 0.92)
    }
}

/// A slider.
pub mod slider {
    use super::super::{Duration, Spring, ms};

    /// The thumb and its track grow under the pointer, by these shares.
    pub const THUMB: f32 = 0.16;
    pub const TRACK: f32 = 1.0 / 3.0;
    /// Held, the thumb gives a little of that back.
    pub const THUMB_HELD: f32 = 0.12;
    /// A press this far outside the thumb still takes hold of it.
    pub const THUMB_NEAR: f32 = 3.0;
    /// The thumb going to where the track was clicked, for this long; after
    /// that it keeps up with the hand.
    pub fn glide() -> Spring {
        Spring::response(0.26, 0.8)
    }
    pub const GLIDES: Duration = ms(190);
    /// The drop that carries the value: it comes up over the thumb, trails
    /// behind it and leans by its speed, at most this far.
    pub fn drop() -> Spring {
        Spring::response(0.3, 0.72)
    }
    /// The size it comes up from.
    pub const DROP_FROM: f32 = 0.3;
    pub fn trail() -> Spring {
        Spring::response(0.24, 0.62)
    }
    /// Turns (of a whole one) for every point it is behind, and at most.
    pub const LEAN: f32 = 1.1 / 360.0;
    pub const LEAN_MOST: f32 = 20.0 / 360.0;
    /// How long it stays after an arrow key, and once it is let go.
    pub const DROP_STAYS: Duration = ms(900);
    pub const DROP_LINGERS: Duration = ms(420);
    /// Past an end the track stretches at most this far, for a hand that is
    /// some way further, thinning as it does, and the thumb with it.
    pub const STRETCH: f32 = 15.0;
    pub const STRETCH_EASES: f32 = 46.0;
    pub const TRACK_THINS: f32 = 46.0;
    pub const THUMB_PULLED: f32 = 90.0;
    pub fn back() -> Spring {
        Spring::response(0.3, 0.5)
    }
    /// An arrow key at an end knocks it this fast, in points a second.
    pub const KNOCK: f64 = 260.0;
    /// How close the thumb comes to the usual setting before it catches there.
    pub const CATCH: f32 = 5.0;
}

/// A pop-up's value unfolding into the list of its choices.
pub mod choices {
    use super::super::{Duration, Spring, ms};

    /// Out of the button, and back into it.
    pub fn opens() -> Spring {
        Spring::response(0.34, 0.8)
    }
    pub fn folds() -> Spring {
        Spring::response(0.28, 0.92)
    }
    /// By this share of the way its pane is all there.
    pub const PLATE: f64 = 0.3;
    /// The rows come one after another, those next to the chosen one first;
    /// past so many they come together.
    pub const AFTER: Duration = ms(30);
    pub const NEXT: Duration = ms(26);
    pub const MOST: u32 = 8;
    pub const COMES: Duration = ms(170);
    /// The row that is taken blinks once, then the others go.
    pub const BLINK: Duration = ms(50);
    pub const TAKEN: Duration = ms(70);
    pub const GOES: Duration = ms(110);
    /// It is back in its button by then.
    pub const FOLDED: Duration = ms(420);
    /// Letters typed within this of each other are one word.
    pub const TYPED: Duration = ms(1000);
    /// The press that opened it takes the row it is let go over once it has
    /// gone this far, in points, or been held this long.
    pub const DRAG: f32 = 6.0;
    pub const HELD: Duration = ms(350);
}

/// − and + with the number between them.
pub mod stepper {
    use super::super::{Duration, Spring, ms};

    /// Held this long it goes on by itself, each step sooner than the last.
    pub const HOLD: Duration = ms(380);
    pub const EVERY: Duration = ms(170);
    pub const FASTEST: Duration = ms(70);
    pub const QUICKENS: f64 = 0.86;
    /// Dragging the number takes a step every so many points.
    pub const DRAG: f32 = 13.0;
    /// A press that has moved this far drags it.
    pub const DRAG_FROM: f32 = 4.0;
    /// At the end of the range the number is knocked aside at this speed and
    /// shows a warning as it comes back.
    pub fn knock() -> Spring {
        Spring::response(0.3, 0.42)
    }
    pub const KNOCK: f64 = 260.0;
    pub const WARNS: Duration = ms(400);
}

/// The keys of a shortcut that is being chosen.
pub mod keys {
    use super::super::{Duration, Spring, ms};

    /// The row unfolds, and its caps rise one after another.
    pub fn room() -> Spring {
        Spring::response(0.3, 1.0)
    }
    pub fn rises() -> Spring {
        Spring::response(0.3, 0.8)
    }
    pub const FIRST: Duration = ms(40);
    pub const NEXT: Duration = ms(28);
    /// A cap as its key goes down, and as its colour turns. It comes back
    /// like anything else that was pressed.
    pub fn sinks() -> Spring {
        Spring::response(0.1, 1.0)
    }
    pub fn lights() -> Spring {
        Spring::response(0.12, 1.0)
    }
    /// The last key's sign pops from this size.
    pub const POPS_FROM: f64 = 0.4;
    /// What can't be used is answered after this, each cap so much after the
    /// one before; the last key is then forgotten.
    pub const ANSWERS: Duration = ms(160);
    pub const APART: Duration = ms(50);
    pub const FORGETS: Duration = ms(760);
    /// The caps that are missing hop twice, this high at first.
    pub const HOPS: Duration = ms(520);
    pub const HOP: f64 = 6.0;
    /// The ones another app has shake their heads, this far at first.
    pub const SWAYS: Duration = ms(420);
    pub const SWAY: f64 = 4.0;
    pub const SWAY_TURNS: f64 = 2.5;
    /// A shortcut that is taken leaves the caps after this, sign after sign.
    pub const LEAVES: Duration = ms(300);
    pub fn flies() -> Spring {
        Spring::response(0.34, 0.86)
    }
    pub const SIGN_NEXT: Duration = ms(24);
    /// The button it goes to changes its width, and its words come in.
    pub fn button() -> Spring {
        Spring::response(0.3, 0.86)
    }
    pub const WORDS: Duration = ms(200);
}

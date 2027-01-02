//! Lists that can be worked in: rows that are picked, swiped off, dragged
//! into order and walked through, and the ruler of days beside them.

/// A row being picked, and the wash behind the rows that are.
pub mod pick {
    use super::super::{Duration, Spring, ms};

    /// The icon gives way to the ring, and comes back.
    pub fn ring() -> Spring {
        Spring::response(0.26, 0.7)
    }
    /// The ring fills.
    pub fn disc() -> Spring {
        Spring::response(0.3, 0.62)
    }
    pub fn wash() -> Spring {
        Spring::response(0.2, 1.0)
    }
    /// Two washes that touch grow into one.
    pub fn joins() -> Spring {
        Spring::response(0.24, 0.9)
    }
    /// The icon has gone this much faster than the ring has come, which
    /// starts this late; both change size on the way.
    pub const ICON_GOES: f64 = 1.6;
    pub const RING_LATE: f64 = 0.3;
    pub const ICON_SHRINKS: f64 = 0.45;
    pub const RING_FROM: f64 = 0.55;
    /// The wash over a picked row, as a share of the accent.
    pub const WASH: f32 = 0.24;
    /// Rows taken out together leave one after another.
    pub const NEXT: Duration = ms(45);
}

/// The bar at the foot of a list: what can be done to the rows picked, and
/// what was just done.
pub mod bar {
    use super::super::{Duration, Spring, ms};

    pub fn rises() -> Spring {
        Spring::response(0.34, 0.8)
    }
    pub fn width() -> Spring {
        Spring::response(0.3, 0.86)
    }
    /// What it said goes, and what it says now comes.
    pub const GOES: Duration = ms(90);
    pub const COMES: Duration = ms(200);
    /// How long it says what was done, and how long that can be undone.
    pub const TOLD: Duration = ms(1700);
    pub const UNDO: Duration = ms(5000);
    /// At least this long once the pointer has left it.
    pub const AFTER_LOOKING: Duration = ms(1500);
}

/// A list pulled past its end.
pub mod give {
    use super::super::{Duration, Spring, ms};

    /// Let go, it closes up again.
    pub fn closes() -> Spring {
        Spring::response(0.42, 0.86)
    }
    /// Closed, this near and this slow.
    pub const CLOSED: f64 = 0.1;
    pub const STILL: f64 = 4.0;
    /// It follows the fingers by this much at first, then less and less.
    pub const FOLLOWS: f32 = 0.55;
    /// The row at the end goes this share of the way the furthest one does.
    pub const NEAREST: f32 = 0.34;
    /// A throw that meets the end goes on with this share of its speed, and
    /// no faster than this.
    pub const THROWN: f32 = 0.45;
    pub const FASTEST: f32 = 900.0;
    /// Fingers that rest on the trackpad say nothing. After this long
    /// without a word, a pointer that moves means they have left it.
    pub const UNHEARD: Duration = ms(250);
}

/// A row pushed aside to be thrown away.
pub mod swipe {
    use super::super::{Duration, Spring, ms};

    /// Let go past the line, it leaves with the speed it had, at least this.
    pub fn leaves() -> Spring {
        Spring::response(0.3, 1.0)
    }
    pub const LEAST_SPEED: f64 = 600.0;
    /// Faster than this, it goes wherever it is let go.
    pub const FLING: f32 = 900.0;
    /// The gap closes this long after.
    pub const CLOSES_AFTER: Duration = ms(130);
    pub fn closes() -> Spring {
        Spring::response(0.34, 0.92)
    }
    /// Let go before the line, it swings back.
    pub fn back() -> Spring {
        Spring::response(0.36, 0.74)
    }
    /// Undone, it slides in again.
    pub fn returns() -> Spring {
        Spring::response(0.42, 0.86)
    }
    /// The red deepens, and the bin jumps from this size.
    pub fn deep() -> Spring {
        Spring::response(0.18, 1.0)
    }
    pub const BIN_FROM: f64 = 1.32;
    /// How strong the red is before the line.
    pub const PALE: f32 = 0.52;
    /// To the right it hardly gives; to the left it follows all the way,
    /// then less past this share of the row.
    pub const WRONG_WAY: f32 = 0.18;
    pub const FAR: f32 = 0.72;
    pub const BEYOND: f32 = 0.25;
    /// A row that was taken out is out of the way by then.
    pub const GONE: Duration = ms(900);
}

/// Folders that are walked into, and back out of.
pub mod walk {
    use super::super::{Duration, Spring, ms};

    /// The folder's name, from its row to the end of the path.
    pub fn flies() -> Spring {
        Spring::response(0.36, 0.88)
    }
    /// The rows that were there leave, and the new ones come.
    pub const LEAVES: Duration = ms(130);
    pub const AFTER: Duration = ms(40);
    pub const NEXT: Duration = ms(16);
    pub const COMES: Duration = ms(240);
    /// The mark before a new name in the path comes; the names that are no
    /// longer in it go.
    pub const MARK: Duration = ms(200);
    pub const CRUMB: Duration = ms(120);
    /// The row come back to is lit for a moment.
    pub const LIGHTS: Duration = ms(180);
    pub const LIT: Duration = ms(350);
    pub const FADES: Duration = ms(420);
    pub const LIGHT: f32 = 0.26;
}

/// Rows dragged into another order, or into a folder.
pub mod order {
    use super::super::{Duration, Spring, ms};

    pub fn lift() -> Spring {
        Spring::response(0.24, 0.8)
    }
    /// The others part, and the one let go comes to rest.
    pub fn parts() -> Spring {
        Spring::response(0.3, 0.86)
    }
    /// A folder that would take it lights up, and its icon pops.
    pub fn takes() -> Spring {
        Spring::response(0.2, 1.0)
    }
    /// Lifted it is this much larger; over a folder, this much smaller.
    pub const LARGER: f32 = 0.02;
    pub const SMALLER: f32 = 0.06;
    pub const POPS: f64 = 1.2;
    pub const LIGHT: f32 = 0.3;
    /// It shrinks into the folder, to this size, and fades towards the end.
    /// The folder's icon jumps from that size as it lands.
    pub const INTO: Duration = ms(220);
    pub const INTO_SIZE: f32 = 0.12;
    pub const INTO_FADES: f32 = 2.2;
    pub const LANDS: f64 = 1.3;
    /// A row put back comes in where it was.
    pub const COMES: Duration = ms(200);
    /// How fast the list runs along at most, in points a second.
    pub const RUNS: f32 = 900.0;
}

/// The ruler of days.
pub mod ruler {
    use super::super::Spring;

    /// The marks reach out as the pointer comes.
    pub fn near() -> Spring {
        Spring::response(0.26, 0.86)
    }
    /// The list goes to the day, never past it.
    pub fn travels() -> Spring {
        Spring::response(0.3, 1.0)
    }
    /// How strong a mark is, and how much stronger right under the pointer.
    pub const REST: f32 = 0.34;
    pub const NEAR: f32 = 0.5;
    /// The plate comes at this size.
    pub const PLATE_FROM: f32 = 0.94;
}

/// Results that keep their place while the answer changes with every letter.
pub mod results {
    use super::super::{Duration, Spring, ms};

    /// A row that is still there goes to its new place, never past it.
    pub fn glides() -> Spring {
        Spring::response(0.26, 1.0)
    }
    /// One that isn't fades where it is; a new one waits for that, and rises
    /// as it comes.
    pub const GOES: Duration = ms(80);
    pub const AFTER: Duration = ms(50);
    pub const COMES: Duration = ms(160);
}

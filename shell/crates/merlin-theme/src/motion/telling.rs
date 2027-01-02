//! How Merlin tells of things: notes that pile up over the foot of the page,
//! panels that pour out of their button, and a line that says what is wrong.

/// Notes over the foot of the page, the newest in front.
pub mod notes {
    use super::super::{Duration, Spring, ms};

    /// To its place in the pile, or fanned out.
    pub fn place() -> Spring {
        Spring::response(0.42, 0.78)
    }
    pub fn size() -> Spring {
        Spring::response(0.36, 0.8)
    }
    pub fn fade() -> Spring {
        Spring::response(0.22, 1.0)
    }
    /// A new one comes from so many points below, this small.
    pub const RISES: f64 = 44.0;
    pub const FROM: f64 = 0.9;
    /// Each is so much smaller than the one in front of it.
    pub const SMALLER: f64 = 0.06;
    /// Going, it falls so far and shrinks to this; one that was undone only
    /// shrinks.
    pub fn falls() -> Spring {
        Spring::response(0.3, 1.0)
    }
    pub fn shrinks() -> Spring {
        Spring::response(0.24, 1.0)
    }
    pub const FALLS: f64 = 16.0;
    pub const GONE: f64 = 0.96;
    pub const UNDONE: f64 = 0.92;
    pub const LEAVES: Duration = ms(260);
    /// The ring that says how long it stays empties in so many steps.
    pub const STEPS: u32 = 200;
}

/// A pill that drops from the window's top edge: a page has the whole
/// screen, or how to quit.
pub mod dropped {
    use super::super::{Duration, Spring, ms};

    pub fn drops() -> Spring {
        Spring::response(0.42, 0.76)
    }
    pub fn leaves() -> Spring {
        Spring::response(0.3, 1.0)
    }
    /// How far above its place it comes from, and goes to.
    pub const FROM: f64 = -60.0;
    pub const GONE: f64 = -64.0;
    /// Over the last so many points of that it fades.
    pub const FADES: f64 = 24.0;
    /// It rests this close to its place, and this slow.
    pub const STILL: (f64, f64) = (0.1, 1.0);
    /// A page's comes so long after the page has the screen, waits at most so
    /// long for the Mac to give it that, and stays; a pointer that moves
    /// keeps it a while longer.
    pub const COMES: Duration = ms(260);
    pub const WAITS: Duration = ms(1500);
    pub const STAYS: Duration = ms(4000);
    pub const LINGERS: Duration = ms(1500);
    /// Its key goes down by itself once, so long after: down, and back up
    /// from halfway.
    pub const KEY_AFTER: Duration = ms(900);
    pub const KEY_GOES: Duration = ms(520);
    pub const KEY_DOWN: f64 = 0.3;
    pub const KEY_UP: f64 = 0.5;
    /// Quitting: it fills while the keys are held, and drains when they are
    /// let go. What it says then stays so long.
    pub const FILLS: Duration = ms(900);
    pub const DRAINS: Duration = ms(260);
    pub const SAYS: Duration = ms(1100);
}

/// A panel pouring out of its button: one pane of glass goes from the
/// button's plate to the panel's place, and the rows land in it.
pub mod panel {
    use super::super::{Duration, Spring, ms};

    pub fn width() -> Spring {
        Spring::response(0.34, 0.74)
    }
    pub fn height() -> Spring {
        Spring::response(0.42, 0.72)
    }
    pub fn place() -> Spring {
        Spring::response(0.3, 0.9)
    }
    pub fn shade() -> Spring {
        Spring::response(0.14, 1.0)
    }
    /// Back into the button.
    pub fn width_back() -> Spring {
        Spring::response(0.3, 0.95)
    }
    pub fn height_back() -> Spring {
        Spring::response(0.26, 1.0)
    }
    pub fn shade_back() -> Spring {
        Spring::response(0.16, 1.0)
    }
    /// The first row sets off after this long and each one after it this much
    /// later; it comes from so many points above, this small.
    pub const ROWS_AFTER: Duration = ms(70);
    pub const ROWS_APART: Duration = ms(34);
    /// From here on they land together.
    pub const ROWS_MOST: u32 = 14;
    pub const ROW: Duration = ms(240);
    pub const ROW_FROM: f64 = 12.0;
    pub const ROW_SIZE: f64 = 0.96;
    /// Closing, the rows fade, the glass sets off back and fades last.
    pub const ROWS_FADE: Duration = ms(90);
    pub const BACK_AFTER: Duration = ms(40);
    pub const SHADE_AFTER: Duration = ms(230);
    pub const GONE: Duration = ms(480);
    /// Its corners are the panel's own once it is 1/this of its width.
    pub const ROUNDS: f64 = 1.4;
}

/// A small pill that widens to say something, then folds back to its buttons.
pub mod aside {
    use super::super::{Duration, Spring, ms};

    pub fn widens() -> Spring {
        Spring::response(0.38, 0.78)
    }
    pub fn folds() -> Spring {
        Spring::response(0.36, 0.9)
    }
    /// What it said goes, and what it says next follows it in from so many
    /// points to the right.
    pub const LEAVES: Duration = ms(120);
    pub const AFTER: Duration = ms(70);
    pub const ARRIVES: Duration = ms(200);
    pub const FROM: f64 = 10.0;
    /// Folding, its words go over this.
    pub const FADES: Duration = ms(130);
    /// What has landed in it pushes its arrow down, this fast.
    pub fn landed() -> Spring {
        Spring::response(0.34, 0.36)
    }
    pub const PUSH: f64 = 90.0;
    /// Pointing at the small sign that is left of it opens it again after this.
    pub const OPENS_AFTER: Duration = ms(120);
}

/// A line under a field that says what is wrong with what was typed there.
pub mod mistake {
    use super::super::{Duration, Spring, ms};

    pub fn fold() -> Spring {
        Spring::response(0.34, 0.86)
    }
    /// Its words come in from so many points above, and begin to show once it
    /// is a quarter open.
    pub const WORDS_FROM: f64 = 8.0;
    pub const WORDS_SHOW: (f64, f64) = (1.5, -0.4);
    /// A name that is free types itself in, and the panel closes so long after
    /// it was taken.
    pub const TYPED: Duration = ms(220);
    pub const CLOSES: Duration = ms(620);
}

/// A folder's small icons: they draw apart under the pointer, and travel to
/// their places in its panel, which grows out of the tile they were on.
pub mod fan {
    use super::super::{Duration, Spring, ms};

    /// Pointed at, each sets off so much after the one before, and grows by
    /// this.
    pub fn apart() -> Spring {
        Spring::response(0.3, 0.6)
    }
    pub const APART_NEXT: Duration = ms(22);
    pub const LARGER: f32 = 0.1;
    /// The panel, out of its tile and back into it.
    pub fn grows() -> Spring {
        Spring::response(0.34, 0.8)
    }
    pub fn shrinks() -> Spring {
        Spring::response(0.3, 0.95)
    }
    pub fn shade() -> Spring {
        Spring::response(0.16, 1.0)
    }
    pub fn shade_back() -> Spring {
        Spring::response(0.14, 1.0)
    }
    pub const SHADE_AFTER: Duration = ms(200);
    /// An icon, to its tile after the one before it, and back with the others.
    pub fn travels() -> Spring {
        Spring::response(0.4, 0.82)
    }
    pub fn returns() -> Spring {
        Spring::response(0.3, 0.88)
    }
    pub const NEXT: Duration = ms(24);
    /// The folder's name and the faces of the tiles.
    pub fn faces() -> Spring {
        Spring::response(0.3, 1.0)
    }
    pub fn faces_back() -> Spring {
        Spring::response(0.16, 1.0)
    }
    pub const FACES_AFTER: Duration = ms(70);
    /// The icons the folder had no room to show pop in last, from this size.
    pub const LATE_AFTER: Duration = ms(190);
    pub const LATE_NEXT: Duration = ms(40);
    pub const LATE_FROM: f64 = 0.3;
    pub const LATE_GOES: Duration = ms(90);
    /// All of it is over. The folder has its own icons again a moment before,
    /// so there is never a frame without any.
    pub const GONE: Duration = ms(390);
    pub const HOME: Duration = ms(360);
}

/// The compact window's field opens out into its window, one pane from start
/// to end, and folds back into it.
pub mod enlarge {
    use super::super::{Duration, Spring, ms};

    pub fn wide() -> Spring {
        Spring::response(0.36, 0.86)
    }
    pub fn tall() -> Spring {
        Spring::response(0.42, 0.84)
    }
    pub fn folds() -> Spring {
        Spring::response(0.3, 0.92)
    }
    /// What was typed goes, and then the window's bar comes in.
    pub const WORDS_GO: Duration = ms(90);
    pub const BAR: Duration = ms(200);
    /// Folding back, the bar goes, and what was typed is there again.
    pub const BAR_GOES: Duration = ms(110);
    pub const WORDS_AFTER: Duration = ms(150);
    pub const WORDS: Duration = ms(180);
    /// So near its place, it covers the window that waits behind it.
    pub const COVERS: f64 = 0.002;
    /// The glass has given way to the window's own ground by then.
    pub const SOLID_BY: f32 = 0.6;
    /// The page comes in once it has something to show, or has had this long.
    pub const PAGE: Duration = ms(240);
    pub const WAITS: Duration = ms(4000);
}

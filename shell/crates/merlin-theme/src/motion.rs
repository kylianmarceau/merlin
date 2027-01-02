//! Every timing, curve and spring the shell animates with (`motion.ts`).
//! Curves and springs reproduce React Native's `Easing.bezier` and
//! `Animated.spring` exactly, so the GPUI shell moves as the React one did;
//! `tests/motion.rs` compares them with curves taken from React Native's own
//! code. With Reduce Motion everything lands at once.

use std::time::Duration;

pub mod acts;
pub mod asking;
pub mod controls;
pub mod drag;
pub mod lists;
pub mod marks;
pub mod passing;
pub mod telling;
pub mod waiting;

const fn ms(v: u64) -> Duration {
    Duration::from_millis(v)
}

/// Durations.
pub mod duration {
    use super::ms;
    use std::time::Duration;

    /// Leave room for the first-run UI to paint between batches.
    pub const IMPORT_SLICE: Duration = ms(8);
    pub const IMPORT_YIELD: Duration = ms(1);
    pub const INSTANT: Duration = ms(0);
    pub const FAST: Duration = ms(100);
    pub const BASE: Duration = ms(150);
    pub const SLOW: Duration = ms(220);
    /// The window's colour changing with the space.
    pub const SPACE_COLOR: Duration = ms(250);
    pub const CHAPTER_SCROLL: Duration = ms(1200);
    /// A step of a glide that GPUI's animations can't drive (a scroll offset).
    pub const FRAME: Duration = ms(8);
    /// A closed WebKit tab's page waits this long for its tab to come back.
    pub const CLOSED_TAB_GRACE: Duration = ms(1000);
    /// How long a hover must rest before a tooltip-like hint appears.
    pub const HOVER_INTENT: Duration = ms(350);
    /// Rows wash in on hover almost at once and fade out more slowly, as in Dia.
    pub const HOVER_IN: Duration = ms(50);
    pub const HOVER_OUT: Duration = ms(200);
    /// A tooltip or hover card waits this long under a still pointer; once
    /// one shows, the next appears at once within `HOVER_WARM`.
    pub const HOVER_CARD: Duration = ms(500);
    pub const HOVER_WARM: Duration = ms(300);
    /// A hover card stays this long after the pointer leaves its tab, so
    /// the pointer can cross to it.
    pub const HOVER_CARD_CLOSE: Duration = ms(200);
    /// How long the pointer rests on the folded sidebar before its names
    /// come out: one on its way past brings out nothing.
    pub const RAIL_OPEN: Duration = ms(110);
    /// How long peeking tabs stay once the pointer leaves them.
    pub const PEEK_CLOSE: Duration = ms(200);
    /// A press this long on Back or Forward shows the history.
    pub const HOLD_MENU: Duration = ms(450);
    /// How long a command result or error shows in the status line.
    pub const STATUS_MESSAGE: Duration = ms(5000);
    /// How long a note with something to press shows once the pointer isn't on it.
    pub const NOTE: Duration = ms(6000);
    /// How long a page has settled before its language is looked at.
    pub const PAGE_SETTLES: Duration = ms(500);
    /// The same for a page that is still loading.
    pub const PAGE_LOADS: Duration = ms(2000);
    /// How often a translated page is asked for new words: while more of it is
    /// below, once it is all done, and while the window is out of sight.
    pub const TRANSLATION_NEXT: Duration = ms(400);
    pub const TRANSLATION_WATCH: Duration = ms(1200);
    pub const TRANSLATION_ASIDE: Duration = ms(4000);
    /// How long the translator waits for more before its memory is given back.
    pub const TRANSLATOR_REST: Duration = ms(45_000);
    /// How long a settings row a search led to glows.
    pub const HIGHLIGHT: Duration = ms(1600);
    /// The joined tab sliding to the newly active tab.
    pub const SLIDE: Duration = ms(340);
    /// How long a dropped tab keeps its new place while the browser confirms it.
    pub const DROP_SETTLE: Duration = ms(1500);
    /// A dragged row resting on another this long groups them, as in Ardia.
    pub const CONTACT: Duration = ms(450);
    /// A pop-up field takes the focus back if the page took it as it opened.
    pub const REFOCUS: Duration = ms(50);
    /// Debounce for search fields that ask the browser.
    pub const SEARCH: Duration = ms(180);
    /// How long old suggestions wait for the next query's before greying out.
    pub const STALE_ROWS: Duration = ms(250);
    /// How long the text caret stays on, then off, as it blinks; AppKit's
    /// for the React shell's fields.
    pub const CARET_BLINK: Duration = ms(530);
    /// The caret stops blinking, and stays on, this long after the field was
    /// last focused, typed in or moved through, as GTK's does: each blink
    /// redraws the window, which an idle New Tab shouldn't spend energy on.
    pub const CARET_BLINK_STOP: Duration = ms(10_000);
    /// How often `MERLIN_GPUI_STATE` writes GPUI's account of its windows.
    pub const STATE_REPORT: Duration = ms(1000);
    /// Native prompts ignore answers for their first half second.
    pub const PROMPT_ARM: Duration = ms(550);
    /// A row taken out of a list slides off, and a moment later the list
    /// closes up behind it.
    pub const ROW_OFF: Duration = ms(220);
    pub const ROW_CLOSE_DELAY: Duration = ms(70);
    /// Between one row of a cleared list setting off and the next.
    pub const ROW_STAGGER: Duration = ms(45);
    /// How long the browser may take to drop a row that has left its list.
    pub const FORGOTTEN: Duration = ms(5000);
    /// How long a tab has to set off after Back, Forward or Reload was typed.
    pub const NUDGE_WAIT: Duration = ms(1200);
    /// A download's bar flowing from one report of it to the next.
    pub const FLOW: Duration = ms(460);
    /// A tick draws in a button that has done its work, and is there a
    /// moment.
    pub const PROMPT_DONE: Duration = ms(440);
    /// A badge bouncing as its count grows.
    pub const BOUNCE: Duration = ms(420);
    /// The pointer rests on a link this long before its address shows, and
    /// the address stays this long after, on the way to the next.
    pub const LINK_REST: Duration = ms(160);
    pub const LINK_STAY: Duration = ms(180);
    /// How long a page's new size shows.
    pub const ZOOM_STAY: Duration = ms(1700);
    /// A page just come to may still be taking its site's size.
    pub const ZOOM_SETTLE: Duration = ms(600);
    /// A tab's icon losing its colour as it falls asleep, and getting it back.
    pub const DOZE: Duration = ms(700);
    /// The address glow waits for a lasting load, then sweeps out when it ends.
    pub const LOAD_DELAY: Duration = ms(150);
    pub const LOAD_SHOW: Duration = ms(200);
    pub const LOAD_START: Duration = ms(250);
    pub const LOAD_CREEP: Duration = ms(9000);
    pub const LOAD_FINISH: Duration = ms(300);
    pub const LOAD_HOLD: Duration = ms(200);
    pub const LOAD_FADE: Duration = ms(250);
    /// A background tab's icon breathing while its page loads.
    pub const BREATHE: Duration = ms(700);
    /// A new download's icon rising, flying to the downloads button, and the button's nudge.
    pub const FLY_RISE: Duration = ms(260);
    pub const FLY_TRAVEL: Duration = ms(620);
    /// The downloads ring stays full this long after the last file arrives.
    pub const RING_HOLD: Duration = ms(900);
    /// A dragged tab's drop zones sliding in, and growing once they have.
    pub const DROP_ZONE: Duration = ms(110);
    /// Refused input shaking, or flashing red with reduced motion.
    pub const SHAKE: Duration = ms(350);
    /// The address's suggestions unfolding out of the field, and a centred
    /// pop-up's list following its rows.
    pub const GROW: Duration = ms(130);
    /// The address field opening into its panel. It closes in `FAST`.
    pub const ADDRESS_OPEN: Duration = ms(170);
    /// A press stays down at least this long, so a quick click still shows.
    pub const PRESS_HOLD: Duration = ms(90);
    /// The new tab page's area light breathing (each way).
    pub const AREA_LIGHT: Duration = ms(3200);
    /// The new tab page's two colour fields easing into place.
    pub const START_DRIFT: [Duration; 2] = [ms(12000), ms(14500)];
    /// A playing tab's equaliser bars, unequal so they never move together.
    pub const EQUALISER: [Duration; 3] = [ms(380), ms(520), ms(440)];
    /// Rows light up again this long after their list last scrolled.
    pub const ROWS_SETTLE: Duration = ms(150);
    /// The pill that leads back to the selected tab leaving.
    pub const PILL_OUT: Duration = ms(50);
    /// Scrolling back to the selected tab.
    pub const REVEAL: Duration = ms(250);
    /// Control-Tab held this long brings up the cards; quicker, it only
    /// changes tab.
    pub const SWITCHER_HOLD: Duration = ms(140);
    /// Presses closer together than this are a run: its highlight goes
    /// straight to each tab, with no glide to catch up with.
    pub const HURRIED: Duration = ms(230);
    /// How long "Link copied" and its tick stay.
    pub const COPIED: Duration = ms(2000);
    /// The tick drawing itself, and the moment before it starts.
    pub const TICK: Duration = ms(200);
    pub const TICK_DELAY: Duration = ms(60);
    /// The copied message dropping in; it fades over `FAST` both ways.
    pub const DROP_IN: Duration = ms(250);
    /// Stop turning back into Reload, slower than the way there (`BASE`).
    pub const GLYPH_BACK: Duration = ms(250);
    /// A split view's second page sliding in or out.
    pub const SPLIT: Duration = ms(300);
    /// A link's preview growing out of it, and folding back.
    pub const PEEK_GROW: Duration = ms(280);
    /// How long after a click or a hint a preview still belongs to it.
    pub const PEEK_LINK: Duration = ms(1000);
    pub const PEEK_FOLD: Duration = ms(220);
    /// The toolbar gliding away as a page scrolls down, and back.
    pub const TOOLBAR_AWAY: Duration = ms(150);
    /// The sidebar's player opening as it's pointed at, and how long it
    /// stays once the pointer has left.
    pub const PLAYER_OPEN: Duration = ms(150);
    pub const PLAYER_STAY: Duration = ms(200);
    /// A title too long for its room waits this long at each end.
    pub const MARQUEE_PAUSE: Duration = ms(1500);
}

/// How far refused input swings each way at first, in points.
pub const SHAKE_REACH: f64 = 6.0;
/// Each swing of a shake, as shares of the reach.
pub const SHAKE_SWINGS: [f64; 7] = [1.0, -1.0, 2.0 / 3.0, -2.0 / 3.0, 1.0 / 3.0, -1.0 / 3.0, 0.0];
/// How strongly refused input flashes red with reduced motion.
pub const FLASH_OPACITY: f64 = 0.22;
/// Past a limit a dragged edge gives less and less, never more than about this far.
pub const RUBBER_REACH: f64 = 120.0;
/// How close a dragged sidebar edge comes to its default width before it snaps there.
pub const SNAP_DISTANCE: f64 = 4.0;
/// How large a popping glyph starts before it springs back.
pub const POP_FROM: f64 = 1.35;
/// Window surfaces scale up from this.
pub const APPEAR_FROM: f64 = 0.92;
/// The new tab page's search card settles from this.
pub const SETTLE_FROM: f64 = 0.99;
/// The equaliser's bars at rest, and their lowest.
pub const EQUALISER_REST: [f64; 3] = [0.55, 0.9, 0.7];
pub const EQUALISER_LOW: f64 = 0.3;
/// A breathing icon's lowest opacity; the area light's.
pub const BREATHE_LOW: f64 = 0.4;
pub const AREA_LIGHT_LOW: f64 = 0.55;

/// How far a pressed control dips. Only what is inside it moves: its fill
/// and its clickable area keep their size, so a click on the edge counts.
pub mod press_scale {
    /// An icon button's glyph.
    pub const ICON: f64 = 0.88;
    /// A labelled button's icon and label.
    pub const CONTROL: f64 = 0.97;
    /// A tab's icon. Its row and title stay still.
    pub const FAVICON: f64 = 0.86;
    /// A small round button, which dips whole.
    pub const TILE: f64 = 0.94;
    /// A whole card, too large to dip far.
    pub const CARD: f64 = 0.985;
}

/// A new row of the sidebar's list comes in from this far above, in points.
pub const ROW_ARRIVAL: f64 = -14.0;
/// The pill that leads back to the selected tab comes from this far past
/// its edge, and this small; it leaves over less of the way.
pub const PILL_REACH: f64 = 13.0;
pub const PILL_FROM: f64 = 0.2;
pub const PILL_LEAVE_REACH: f64 = 0.2;
pub const PILL_LEAVE_TO: f64 = 0.5;
/// How large a glyph or badge is as it comes and goes.
pub const GLYPH_FROM: f64 = 0.72;
/// How far Reload's arrow turns as it gives way to Stop, in turns.
pub const GLYPH_AWAY: f64 = -150.0 / 360.0;
/// How far it turns as it comes back.
pub const GLYPH_TURN: f64 = 28.0 / 360.0;
/// The copied message drops in from this far above, in points.
pub const DROP_REACH: f64 = -22.0;
/// How fast a title too long for its room scrolls, in points a second.
pub const MARQUEE_SPEED: f64 = 30.0;

/// How far to the side Back's and Forward's arrows start as they are
/// clicked, in points, before springing back.
pub const NUDGE_REACH: f64 = 5.0;
/// How far a row slides as it is taken out of its list.
pub const ROW_OFF_REACH: f64 = 30.0;
/// How large a badge gets for a moment as its count grows.
pub const BOUNCE_TO: f64 = 1.32;

/// The keys that open a page's links.
pub mod hint {
    use std::time::Duration;

    /// Each comes a moment after the one before, all of them within `SPREAD`.
    pub const STAGGER: Duration = super::ms(28);
    pub const SPREAD: Duration = super::ms(170);
    /// How large one starts, how small it ends when another is typed, and
    /// how large the chosen one swells as it goes.
    pub const FROM: f64 = 0.3;
    pub const AWAY: f64 = 0.5;
    pub const CHOSEN: f64 = 1.9;
    /// How strongly the letters already typed still show.
    pub const TYPED: f32 = 0.35;
    /// How long after a key a hint still belongs to it.
    pub const KEY: Duration = super::ms(400);
}

/// A tab's hover card fading in and growing from 92%.
pub mod hover_card {
    pub const FADE: std::time::Duration = super::ms(100);
    pub const SCALE_FROM: f64 = 0.92;
    pub const CURVE: super::Curve = super::Curve::Bezier(0.25, 0.46, 0.45, 0.94);
}

/// A new download's flight: how high it lifts, and how large it is as it lifts and lands.
pub mod flight {
    pub const LIFT: f64 = 28.0;
    pub const START_SCALE: f64 = 0.5;
    pub const LAND_SCALE: f64 = 0.32;
    /// It lifts off where the pointer was pressed, if that was this recently.
    pub const FROM_PRESS: super::Duration = super::ms(60_000);
}

/// A dragged edge past its limits, as a scroll view's rubber band (Apple's
/// 0.55 constant).
pub fn rubber_band(value: f64, min: f64, max: f64, reach: f64) -> f64 {
    let pull = |distance: f64| (1.0 - 1.0 / ((distance * 0.55) / reach + 1.0)) * reach;
    if value < min {
        min - pull(min - value)
    } else if value > max {
        max + pull(value - max)
    } else {
        value
    }
}

/// An easing curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Linear,
    /// `Easing.bezier(x1, y1, x2, y2)`.
    Bezier(f64, f64, f64, f64),
    /// Smootherstep, for long scrolls.
    Chapter,
    /// `Easing.out(Easing.exp)`.
    ExpoOut,
    /// `Easing.out(Easing.cubic)`.
    CubicOut,
    /// `Easing.in(Easing.quad)`.
    QuadIn,
    /// `Easing.in(Easing.cubic)`.
    CubicIn,
    /// `Easing.out(Easing.back(s))`: past the end by a little, then back.
    BackOut(f64),
    /// `Easing.inOut(Easing.sin)`.
    SinInOut,
    /// A spring, by its response as a share of the length, and its damping.
    Sprung(f64, f64),
}

/// The named curves.
pub mod curve {
    use super::Curve;

    pub const CHAPTER: Curve = Curve::Chapter;
    /// Things arriving: quick start, soft landing.
    pub const ENTER: Curve = Curve::Bezier(0.16, 1.0, 0.3, 1.0);
    /// Things leaving: gentle start, quick finish.
    pub const EXIT: Curve = Curve::Bezier(0.4, 0.0, 1.0, 1.0);
    /// Things moving within the layout.
    pub const MOVE: Curve = Curve::Bezier(0.25, 0.1, 0.25, 1.0);
    /// The joined tab: a fast start that settles softly onto the tab.
    pub const SLIDE: Curve = Curve::Bezier(0.2, 0.9, 0.25, 1.0);
    /// Rows of the sidebar's list moving up or down, the selected tab's
    /// highlight and folding groups: nearly there at once, then settling.
    pub const GLIDE: Curve = Curve::Bezier(0.23, 1.0, 0.32, 1.0);
    pub const LINEAR: Curve = Curve::Linear;
    /// Dia's exponential ease-out.
    pub const EXPO_OUT: Curve = Curve::ExpoOut;
    /// `Easing.inOut(Easing.sin)`: the start page's slow drift.
    pub const SINE_IN_OUT: Curve = Curve::Bezier(0.37, 0.0, 0.63, 1.0);
}

impl Curve {
    /// Progress at `t`, 0 to 1.
    pub fn ease(self, t: f64) -> f64 {
        match self {
            Self::Linear => t,
            Self::Bezier(x1, y1, x2, y2) => bezier(x1, y1, x2, y2, t),
            Self::Chapter => t * t * t * (t * (t * 6.0 - 15.0) + 10.0),
            Self::ExpoOut => 1.0 - 2f64.powf(10.0 * ((1.0 - t) - 1.0)),
            Self::CubicOut => 1.0 - (1.0 - t).powi(3),
            Self::QuadIn => t * t,
            Self::CubicIn => t * t * t,
            Self::BackOut(s) => {
                let u = 1.0 - t;
                1.0 - u * u * ((s + 1.0) * u - s)
            }
            Self::Sprung(response, damping) => Spring::response(response, damping).sample(0.0, 1.0, 0.0, t).0,
            Self::SinInOut => {
                let sin = |x: f64| 1.0 - (x * std::f64::consts::PI / 2.0).cos();
                if t < 0.5 { sin(t * 2.0) / 2.0 } else { 1.0 - sin((1.0 - t) * 2.0) / 2.0 }
            }
        }
    }
}

// React Native's bezier.js (from bezier-easing), step for step.
const NEWTON_ITERATIONS: usize = 4;
const NEWTON_MIN_SLOPE: f64 = 0.001;
const SUBDIVISION_PRECISION: f64 = 0.0000001;
const SUBDIVISION_MAX_ITERATIONS: usize = 10;
const SPLINE_TABLE_SIZE: usize = 11;
const SAMPLE_STEP: f64 = 1.0 / (SPLINE_TABLE_SIZE as f64 - 1.0);

fn calc_bezier(t: f64, a1: f64, a2: f64) -> f64 {
    (((1.0 - 3.0 * a2 + 3.0 * a1) * t + (3.0 * a2 - 6.0 * a1)) * t + 3.0 * a1) * t
}

fn slope(t: f64, a1: f64, a2: f64) -> f64 {
    3.0 * (1.0 - 3.0 * a2 + 3.0 * a1) * t * t + 2.0 * (3.0 * a2 - 6.0 * a1) * t + 3.0 * a1
}

fn bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    if x1 == y1 && x2 == y2 {
        return x;
    }
    if x == 0.0 {
        return 0.0;
    }
    if x == 1.0 {
        return 1.0;
    }
    // React Native keeps the table in a Float32Array.
    let samples: [f64; SPLINE_TABLE_SIZE] = std::array::from_fn(|i| calc_bezier(i as f64 * SAMPLE_STEP, x1, x2) as f32 as f64);
    let mut start = 0.0;
    let mut current = 1;
    while current != SPLINE_TABLE_SIZE - 1 && samples[current] <= x {
        start += SAMPLE_STEP;
        current += 1;
    }
    current -= 1;
    let dist = (x - samples[current]) / (samples[current + 1] - samples[current]);
    let guess = start + dist * SAMPLE_STEP;
    let initial = slope(guess, x1, x2);
    let t = if initial >= NEWTON_MIN_SLOPE {
        let mut t = guess;
        for _ in 0..NEWTON_ITERATIONS {
            let s = slope(t, x1, x2);
            if s == 0.0 {
                break;
            }
            t -= (calc_bezier(t, x1, x2) - x) / s;
        }
        t
    } else if initial == 0.0 {
        guess
    } else {
        let (mut a, mut b) = (start, start + SAMPLE_STEP);
        let mut i = 0;
        loop {
            let t = a + (b - a) / 2.0;
            let current_x = calc_bezier(t, x1, x2) - x;
            if current_x > 0.0 {
                b = t;
            } else {
                a = t;
            }
            i += 1;
            if current_x.abs() <= SUBDIVISION_PRECISION || i >= SUBDIVISION_MAX_ITERATIONS {
                break t;
            }
        }
    };
    calc_bezier(t, y1, y2)
}

/// A spring, as `Animated.spring` takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub stiffness: f64,
    pub damping: f64,
    pub mass: f64,
}

impl Spring {
    /// From its response (seconds per swing) and damping ratio, as Core
    /// Animation and SwiftUI describe springs.
    pub fn response(response: f64, ratio: f64) -> Self {
        let omega = 2.0 * std::f64::consts::PI / response;
        Self { stiffness: omega * omega, damping: 2.0 * ratio * omega, mass: 1.0 }
    }

    /// Position and velocity `t` seconds after leaving `from` for `to` at
    /// `velocity` units a second: React Native's closed form. Overdamped
    /// springs use the critically damped form, as React Native does.
    pub fn sample(&self, from: f64, to: f64, velocity: f64, t: f64) -> (f64, f64) {
        let (c, m, k) = (self.damping, self.mass, self.stiffness);
        let v0 = -velocity;
        let zeta = c / (2.0 * (k * m).sqrt());
        let omega0 = (k / m).sqrt();
        let omega1 = omega0 * (1.0 - zeta * zeta).sqrt();
        let x0 = to - from;
        if zeta < 1.0 {
            let envelope = (-zeta * omega0 * t).exp();
            let (sin, cos) = (omega1 * t).sin_cos();
            let position = to - envelope * (((v0 + zeta * omega0 * x0) / omega1) * sin + x0 * cos);
            let velocity = zeta * omega0 * envelope * ((sin * (v0 + zeta * omega0 * x0)) / omega1 + x0 * cos)
                - envelope * (cos * (v0 + zeta * omega0 * x0) - omega1 * x0 * sin);
            (position, velocity)
        } else {
            let envelope = (-omega0 * t).exp();
            let position = to - envelope * (x0 + (v0 + omega0 * x0) * t);
            let velocity = envelope * (v0 * (t * omega0 - 1.0) + t * x0 * (omega0 * omega0));
            (position, velocity)
        }
    }
}

/// The named springs.
pub mod spring {
    use super::Spring;

    pub const SNAPPY: Spring = Spring { stiffness: 520.0, damping: 40.0, mass: 1.0 };
    pub const GENTLE: Spring = Spring { stiffness: 260.0, damping: 28.0, mass: 1.0 };
    /// Control-Tab's highlight going to the tab beside: there within 90 ms,
    /// before a hand can press again.
    pub fn keep_up() -> Spring {
        Spring::response(0.08, 1.0)
    }
    /// The sidebar's edge returning within its limits: Dia's response 0.215 s, damping 0.79.
    pub const SIDEBAR: Spring = Spring { stiffness: 854.0, damping: 46.0, mass: 1.0 };
    /// The page making room for the sidebar, or taking it back: it stops
    /// where it is going, with no swing.
    pub fn dock_sidebar() -> Spring {
        Spring::response(0.215, 1.0)
    }
    /// The same for the tabs along the top, which have less far to go.
    pub fn dock_strip() -> Spring {
        Spring::response(0.13, 1.0)
    }
    /// A hover card growing in (0.25 s, 0.75) and shrinking away (0.2 s, 0.6).
    pub fn hover_card_in() -> Spring {
        Spring::response(0.25, 0.75)
    }
    pub fn hover_card_out() -> Spring {
        Spring::response(0.2, 0.6)
    }
    /// A control dipping under a press, never past where it is going.
    pub fn press() -> Spring {
        Spring::response(0.12, 1.0)
    }
    /// A control let go: a little past its rest, then still.
    pub fn release() -> Spring {
        Spring::response(0.28, 0.68)
    }
    /// Back's and Forward's arrows returning after a click.
    pub fn nudge() -> Spring {
        Spring::response(0.3, 0.6)
    }
    /// A window surface scaling up from 92%.
    pub fn appear() -> Spring {
        Spring::response(0.3, 0.82)
    }
    /// A centred pop-up leaving: quicker than it came, straight down.
    pub fn leave() -> Spring {
        Spring::response(0.16, 1.0)
    }
    /// The joined tab sliding to the newly active tab; a redirected slide keeps its speed.
    pub fn slide() -> Spring {
        Spring::response(0.34, 0.9)
    }
    /// A space sliding in, as Arc's do.
    pub fn space() -> Spring {
        Spring::response(0.3, 0.88)
    }
    /// One thing gliding into the place of another, with the least swing.
    pub fn glide() -> Spring {
        Spring::response(0.26, 0.86)
    }
    /// A glyph popping as it takes effect.
    pub fn pop() -> Spring {
        Spring::response(0.32, 0.45)
    }
    /// A link's keys popping in over the page.
    pub fn hint() -> Spring {
        Spring::response(0.28, 0.62)
    }
    fn swing(speed: f64, ratio: f64) -> Spring {
        Spring::response(std::f64::consts::TAU / speed, ratio)
    }
    /// A petal of the new tab page's tulip turning about its foot: the middle
    /// one, the left and the right, each at its own pace and with a swing.
    pub fn petal(index: usize) -> Spring {
        [swing(10.0, 0.62), swing(13.0, 0.5), swing(11.5, 0.5)][index]
    }
    /// The same petal taking a new colour.
    pub fn petal_colour(index: usize) -> Spring {
        swing([11.0, 18.0, 14.0][index], 1.0)
    }
    /// The same petal coming up from behind the field.
    pub fn petal_rise(index: usize) -> Spring {
        swing([11.5, 12.0, 12.5][index], 0.74)
    }
    /// The flower leaning to the pointer.
    pub fn tulip_lean() -> Spring {
        swing(9.0, 0.55)
    }
    /// The flower going down behind the field as someone types.
    pub fn tulip_sink() -> Spring {
        swing(12.0, 1.0)
    }
    /// The dots of Signal's tulip coming on, from the foot.
    pub fn tulip_grow() -> Spring {
        swing(7.0, 1.0)
    }
    /// The new tab page's search card settling as the page opens.
    pub fn settle() -> Spring {
        Spring::response(0.7, 0.85)
    }
}

/// A running spring, stepped once a frame as React Native steps one.
#[derive(Clone, Debug, PartialEq)]
pub struct SpringAnimation {
    pub spring: Spring,
    pub from: f64,
    pub to: f64,
    pub initial_velocity: f64,
    pub rest_displacement: f64,
    pub rest_speed: f64,
    elapsed: f64,
    pub value: f64,
    pub velocity: f64,
    pub done: bool,
}

/// React Native advances at most this far in one frame after a stall.
const MAX_STEP: Duration = Duration::from_millis(64);

impl SpringAnimation {
    pub fn new(spring: Spring, from: f64, to: f64, velocity: f64) -> Self {
        Self {
            spring,
            from,
            to,
            initial_velocity: velocity,
            rest_displacement: 0.001,
            rest_speed: 0.001,
            elapsed: 0.0,
            value: from,
            velocity,
            done: from == to && velocity == 0.0,
        }
    }

    /// With React Native's rest thresholds changed.
    pub fn resting_within(self, displacement: f64, speed: f64) -> Self {
        Self { rest_displacement: displacement, rest_speed: speed, ..self }
    }

    /// Advances by `delta` (at most 64 ms) and returns the new value. At
    /// rest it lands exactly on `to`.
    pub fn step(&mut self, delta: Duration) -> f64 {
        if self.done {
            return self.value;
        }
        self.elapsed += delta.min(MAX_STEP).as_secs_f64();
        let (position, velocity) = self.spring.sample(self.from, self.to, self.initial_velocity, self.elapsed);
        self.value = position;
        self.velocity = velocity;
        let still = velocity.abs() <= self.rest_speed;
        let there = self.spring.stiffness == 0.0 || (self.to - position).abs() <= self.rest_displacement;
        if still && there {
            self.value = self.to;
            self.velocity = 0.0;
            self.done = true;
        }
        self.value
    }

    /// A knock: faster by `velocity`, still on its way to where it was going.
    pub fn push(&mut self, velocity: f64) {
        self.velocity += velocity;
        self.retarget(self.to);
    }

    /// Sends it towards `to` from where it is, keeping its speed, as a
    /// redirected React Native spring does.
    pub fn retarget(&mut self, to: f64) {
        *self = Self { to, ..Self::new(self.spring, self.value, to, self.velocity) }
            .resting_within(self.rest_displacement, self.rest_speed);
    }
}

/// How an overlay moves between hidden (0) and shown (1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presence {
    pub enter: Duration,
    pub exit: Duration,
    pub scale_from: f64,
    pub shift_from: f64,
    /// Arrives on the `appear` spring rather than the enter curve.
    pub spring_in: bool,
}

/// Overlays in the middle of the window arrive from 92% on the `appear`
/// spring; popovers grow out of their arrow from 94%.
pub mod presence {
    use super::{APPEAR_FROM, Presence, duration};

    pub const POPOVER: Presence =
        Presence { enter: duration::BASE, exit: duration::FAST, scale_from: 0.94, shift_from: -4.0, spring_in: false };
    pub const DIALOG: Presence =
        Presence { enter: duration::SLOW, exit: duration::BASE, scale_from: APPEAR_FROM, shift_from: 4.0, spring_in: true };
    /// The command bar, the new-tab pop-up, Run a Command and naming.
    pub const POPUP: Presence =
        Presence { enter: duration::SLOW, exit: duration::BASE, scale_from: APPEAR_FROM, shift_from: 0.0, spring_in: true };
    pub const SHEET: Presence =
        Presence { enter: duration::SLOW, exit: duration::BASE, scale_from: APPEAR_FROM, shift_from: 6.0, spring_in: true };
    pub const MEDIA_PLAYER: Presence =
        Presence { enter: duration::SLOW, exit: duration::BASE, scale_from: APPEAR_FROM, shift_from: 8.0, spring_in: true };
    pub const FADE: Presence =
        Presence { enter: duration::BASE, exit: duration::FAST, scale_from: 1.0, shift_from: 0.0, spring_in: false };
    /// Find in page dropping in from the toolbar.
    pub const FIND: Presence =
        Presence { enter: duration::SLOW, exit: duration::FAST, scale_from: 0.97, shift_from: -14.0, spring_in: true };
    /// A page's new size, at its corner.
    pub const ZOOM: Presence =
        Presence { enter: duration::SLOW, exit: duration::FAST, scale_from: 0.9, shift_from: 0.0, spring_in: true };
    /// The address of the link under the pointer, up from the page's foot.
    pub const LINK: Presence =
        Presence { enter: duration::SLOW, exit: duration::FAST, scale_from: 0.96, shift_from: 6.0, spring_in: false };
    pub const DROP_ZONE: Presence =
        Presence { enter: duration::DROP_ZONE, exit: duration::DROP_ZONE, scale_from: 1.0, shift_from: 0.0, spring_in: false };
}

impl Presence {
    /// Opacity, vertical shift and scale at `progress` (0 hidden, 1 shown).
    /// A spring passes 1 on its way in; the scale may, the opacity can't.
    pub fn style(&self, progress: f64, upward: bool) -> (f64, f64, f64) {
        let shift = if upward { -self.shift_from } else { self.shift_from };
        (progress.clamp(0.0, 1.0), shift + (0.0 - shift) * progress, self.scale_from + (1.0 - self.scale_from) * progress)
    }
}

/// Reduce Motion: durations collapse to nothing.
pub const fn timed(length: Duration, reduce: bool) -> Duration {
    if reduce { duration::INSTANT } else { length }
}

/// A stop in a scene: (milliseconds, value).
pub type Stop = (f64, f64);

const KEYFRAME_SAMPLES: usize = 8;

/// Keyframes for a value along a looping scene of `total` ms, eased between
/// stops (cubic out by default), as `track` builds them: (shares of the
/// scene, values).
pub fn track(total: f64, stops: &[Stop], ease: Option<Curve>) -> (Vec<f64>, Vec<f64>) {
    let ease = ease.unwrap_or(Curve::CubicOut);
    let mut input: Vec<f64> = Vec::new();
    let mut output: Vec<f64> = Vec::new();
    let push = |ms: f64, value: f64, input: &mut Vec<f64>, output: &mut Vec<f64>| {
        let last = input.last().map_or(f64::NEG_INFINITY, |l| l * total);
        input.push(ms.max(last + 0.5) / total);
        output.push(value);
    };
    for (i, (ms, value)) in stops.iter().copied().enumerate() {
        if i == 0 {
            push(ms, value, &mut input, &mut output);
            continue;
        }
        let (from, start) = stops[i - 1];
        if value == start {
            push(ms, value, &mut input, &mut output);
            continue;
        }
        for k in 1..=KEYFRAME_SAMPLES {
            let share = k as f64 / KEYFRAME_SAMPLES as f64;
            push(from + (ms - from) * share, start + (value - start) * ease.ease(share), &mut input, &mut output);
        }
    }
    if input.len() == 1 {
        let (at, value) = (input[0] * total + 1.0, output[0]);
        push(at, value, &mut input, &mut output);
    }
    (input, output)
}

/// The value of keyframes at `share` of the scene, clamped at both ends.
pub fn interpolate(input: &[f64], output: &[f64], share: f64) -> f64 {
    let Some(first) = input.first() else { return 0.0 };
    if share <= *first {
        return output[0];
    }
    for i in 1..input.len() {
        if share <= input[i] {
            let t = (share - input[i - 1]) / (input[i] - input[i - 1]);
            return output[i - 1] + (output[i] - output[i - 1]) * t;
        }
    }
    output[output.len() - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_out_overshoots_then_lands_and_cubic_in_starts_slowly() {
        let back = Curve::BackOut(2.0);
        assert_eq!(back.ease(0.0), 0.0);
        assert!((back.ease(1.0) - 1.0).abs() < 1e-12);
        assert!((1..20).any(|i| back.ease(f64::from(i) / 20.0) > 1.0), "it goes past the end");
        assert_eq!(Curve::CubicIn.ease(0.5), 0.125);
    }

    #[test]
    fn a_rubber_band_follows_inside_its_limits_and_gives_less_past_them() {
        assert_eq!(rubber_band(50.0, 0.0, 100.0, RUBBER_REACH), 50.0);
        let past = rubber_band(200.0, 0.0, 100.0, RUBBER_REACH);
        assert!(past > 100.0 && past < 100.0 + RUBBER_REACH);
        assert!(rubber_band(-1000.0, 0.0, 100.0, RUBBER_REACH) > -RUBBER_REACH);
    }

    #[test]
    fn a_spring_lands_exactly_on_its_target_and_a_redirect_keeps_its_speed() {
        let mut run = SpringAnimation::new(spring::SNAPPY, 0.0, 1.0, 0.0);
        let frame = Duration::from_micros(16_667);
        let mut frames = 0;
        while !run.done && frames < 600 {
            run.step(frame);
            frames += 1;
        }
        assert!(run.done);
        assert_eq!(run.value, 1.0);
        let mut moving = SpringAnimation::new(spring::slide(), 0.0, 100.0, 0.0);
        moving.step(frame);
        moving.step(frame);
        let speed = moving.velocity;
        moving.retarget(-50.0);
        assert_eq!(moving.initial_velocity, speed);
        assert!(!moving.done);
    }

    #[test]
    fn presences_fade_shift_and_scale_in() {
        assert_eq!(presence::POPOVER.style(0.0, false), (0.0, -4.0, 0.94));
        assert_eq!(presence::POPOVER.style(1.0, true), (1.0, 0.0, 1.0));
        assert_eq!(presence::DIALOG.style(1.1, false).0, 1.0);
    }

    #[test]
    fn scene_tracks_ease_between_stops_and_hold_a_lone_stop() {
        let (input, output) = track(1000.0, &[(0.0, 0.0), (240.0, 1.0)], None);
        assert_eq!(input.len(), 9);
        assert_eq!(output[8], 1.0);
        assert!((interpolate(&input, &output, 0.24) - 1.0).abs() < 1e-12);
        let (lone, _) = track(1000.0, &[(500.0, 1.0)], None);
        assert_eq!(lone, [0.5, 0.501]);
    }
}

/// The panel a Space's colours are mixed in.
pub mod colour_panel {
    use super::{Duration, Spring, ms};
    use std::f64::consts::TAU;

    /// A new tab shows it by itself this long after it opened, once ever.
    pub const MEET: Duration = ms(1150);
    /// A change spreads across the wheel's dots.
    pub const RIPPLE: Duration = ms(850);
    /// One change after another of the same kind this soon is one to undo.
    pub const STROKE: Duration = ms(600);

    /// A colour's handle on its way to a new place, and under the pointer.
    pub fn handle() -> Spring {
        Spring::response(TAU / 15.0, 1.0)
    }
    pub fn held() -> Spring {
        Spring::response(TAU / 34.0, 1.0)
    }
    /// One coming or going, with a little swing.
    pub fn shown() -> Spring {
        Spring::response(TAU / 20.0, 0.7)
    }
    /// The wheel's dots coming out from its middle.
    pub fn bloom() -> Spring {
        Spring::response(TAU / 9.0, 1.0)
    }
    pub fn slider() -> Spring {
        Spring::response(TAU / 17.0, 1.0)
    }
    pub fn dial() -> Spring {
        Spring::response(TAU / 13.0, 1.0)
    }
}

/// The new-tab designs settle without a repeating idle animation.
pub mod new_tab {
    use super::{Curve, Duration, ms};
    pub const PRESS: Duration = ms(132);
    pub const SIGNAL: Duration = ms(410);
    pub const GLIDE: Curve = Curve::Bezier(0.22, 0.91, 0.26, 1.);
    /// How much further the tulip opens under the pointer, and how far it
    /// leans that way, in degrees.
    pub const WELCOME: f64 = 0.34;
    pub const LEAN: f64 = 7.;
    /// When each petal comes up as a tab opens: the right one first, then the
    /// left and the middle one.
    pub const PETALS: [Duration; 3] = [ms(190), ms(115), ms(40)];
    /// When they open: once they are up, or where they are up already.
    pub const BLOOM: Duration = ms(230);
    pub const BLOOM_IN_PLACE: Duration = ms(110);
    /// How far behind the field a petal starts, in the logo's units.
    pub const HIDDEN: f64 = 520.;
    /// Its field rises into place.
    pub const RISE: Duration = ms(380);
    /// The light round the field as a tab opens, from first to last.
    pub const LIGHT: Duration = ms(1500);
    /// Once round while the page asked for is on its way.
    pub const LAP: Duration = ms(820);

    /// How much further the petals open while colours run through them at
    /// `speed`.
    pub fn ruffle(speed: f64) -> f64 {
        (speed * 0.08).min(0.3)
    }

    /// A light running round the field both ways at once, from the middle
    /// of its top (0) to the middle of its foot (1).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Light {
        /// How far it has come.
        pub head: f32,
        /// How far behind it the glow reaches.
        pub tail: f32,
        /// How bright it is, 0 to 1.
        pub glow: f32,
    }

    fn part(at: Duration, of: Duration) -> f32 {
        (at.as_secs_f32() / of.as_secs_f32()).clamp(0., 1.)
    }

    fn eased(t: f32) -> f32 {
        t * t * (3. - 2. * t)
    }

    impl Light {
        /// `since` a tab opened, until it has gone.
        pub fn opening(since: Duration) -> Option<Self> {
            let t = part(since, LIGHT);
            if t >= 1. {
                return None;
            }
            // Round by three quarters of the time; then it fades.
            let way = (t / 0.74).min(1.);
            let round = if way < 0.5 { 2. * way * way } else { 1. - (2. - 2. * way).powi(2) / 2. };
            Some(Self {
                head: -0.05 + 1.07 * round,
                tail: 0.3 + 0.32 * way,
                glow: (t * 9.).min(1.) * (1. - eased(((t - 0.68) / 0.32).clamp(0., 1.))),
            })
        }

        /// `since` a page was asked for: round and round until it comes.
        pub fn waiting(since: Duration) -> Self {
            let lap = (since.as_secs_f32() / LAP.as_secs_f32()).fract();
            Self { head: -0.04 + 1.54 * lap, tail: 0.5, glow: 1. }
        }

        /// How bright the edge is at `t`: a soft front, then the tail.
        pub fn at(self, t: f32) -> f32 {
            let behind = self.head - t;
            let shape = if behind < 0. { (-(behind / 0.03).powi(2)).exp() } else { (1. - behind / self.tail).max(0.).powf(1.5) };
            shape * self.glow
        }
    }
}

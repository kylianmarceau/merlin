//! The panel a Space's colours are mixed in, and the button that opens it
//! from a new tab page.
use super::shadow::Shadow;
use crate::blend::Hue;
use crate::{Mode, Rgba};

pub const WIDTH: f32 = 340.;
pub const RADIUS: f32 = 20.;
/// Inside its edges, over the room every popover keeps.
pub const SIDE: f32 = 16.;
pub const HEAD: f32 = 4.;
pub const FOOT: f32 = 10.;
pub const HEADER: f32 = 32.;
/// Between its parts.
pub const GAP: f32 = 14.;

/// The palette button: as wide as it is high, and as far from the page's
/// foot as from its side.
pub const BUTTON: f32 = 34.;
pub const BUTTON_INSET: f32 = 14.;
/// The panel's foot, this far over the page's.
pub const LIFT: f32 = 60.;

/// The wheel: a sunflower of dots, each in the colour it stands for.
pub mod wheel {
    pub const HEIGHT: f32 = 212.;
    pub const RADIUS: f32 = 98.;
    pub const SEEDS: usize = 640;
    /// The first colour's handle, and the others'.
    pub const LEAD: f32 = 36.;
    pub const HANDLE: f32 = 24.;
    pub const LEAD_RING: f32 = 3.;
    pub const RING: f32 = 2.5;
    pub const THREAD: f32 = 1.5;
    /// A press this far out still counts as on the wheel.
    pub const REACH: f32 = 1.08;
}
pub const HANDLE_SHADOW: Shadow = Shadow { offset_y: 2., radius: 5., opacity: 0.4 };

pub const BIRD: f32 = 46.;
pub const BIRD_RADIUS: f32 = 12.;
pub const BIRD_GAP: f32 = 4.;
pub const BIRD_MARK: f32 = 32.;
pub const BIRDS_ACROSS: usize = 6;
pub const DOT: f32 = 24.;
/// The chosen dot's ring stands this far off it.
pub const DOT_RING: f32 = 4.;

/// Strength and Grain.
pub const SLIDER: f32 = 162.;
pub const SLIDER_HEIGHT: f32 = 34.;
pub const NAME: f32 = 62.;
pub const NAME_HEIGHT: f32 = 26.;
pub const THUMB: (f32, f32) = (9., 26.);
pub const THUMB_SHADOW: Shadow = Shadow { offset_y: 1., radius: 2.5, opacity: 0.45 };
pub const BARB: f32 = 1.35;
pub const BARBS: usize = 52;
pub const GRAINS: usize = 300;

/// The dial that turns the colours, and the picture of them in it.
pub const DIAL: f32 = 60.;
pub const DIAL_FACE: f32 = 46.;
pub const NEEDLE: f32 = 7.;
pub const NEEDLE_LENGTH: f32 = 17.;

/// A dot of the wheel, `rich` of the way out.
pub fn seed(mode: Mode, place: Hue) -> Rgba {
    place.ink(if mode.is_dark() { 0.77 } else { 0.67 }, 1.05)
}

/// A colour's handle.
pub fn handle(place: Hue) -> Rgba {
    place.ink(0.72, 1.1)
}

/// What the wheel's threads are drawn in.
pub const fn thread(mode: Mode) -> Rgba {
    match mode {
        Mode::Light => Rgba::hexa(0x23262D, 0x80),
        Mode::Dark => Rgba::hexa(0xFFFFFF, 0x80),
    }
}

/// A slider's colour up to its thumb, and past it.
pub fn filled(mode: Mode, hue: Hue, share: f32) -> Rgba {
    hue.ink(if mode.is_dark() { 0.8 } else { 0.62 }, share)
}
pub const fn unfilled(mode: Mode) -> Rgba {
    match mode {
        Mode::Light => Rgba::hexa(0x191B1F, 0x33),
        Mode::Dark => Rgba::hexa(0xFFFFFF, 0x38),
    }
}

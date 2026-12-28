//! Keycap dimensions in points, measured from the unpressed key faces.

pub const SPACE_WIDTH: f32 = 478.0;
/// The tulip on the Go key: its pictures' size, how far down the key they
/// start, how many there are and how much further each is open.
pub const TULIP: f32 = 52.;
pub const TULIP_TOP: f32 = 11.;
pub const TULIP_STEPS: f32 = 17.;
pub const TULIP_STEP: f32 = 0.08;
pub const GO_WIDTH: f32 = 88.0;
pub const KEY_GAP: f32 = 8.0;
pub const WIDTH: f32 = SPACE_WIDTH + KEY_GAP + GO_WIDTH;
pub const HEIGHT: f32 = 84.0;
pub const MIN_HEIGHT: f32 = 56.0;

// The base layers include the cast shadow around the stationary rims.
pub const BLEED_SIDE: f32 = 36.0;
pub const BLEED_TOP: f32 = 16.0;
pub const BASE_HEIGHT: f32 = HEIGHT + BLEED_TOP + 52.0;

pub const COMPACT_WIDTH: f32 = 350.0;
pub const INSET: f32 = 30.0;
pub const COMPACT_INSET: f32 = 14.0;
pub const FACE_BOTTOM: f32 = 14.0;
pub const LOUPE: f32 = 21.0;
pub const LOUPE_GAP: f32 = 14.0;
pub const TYPE_SIZE: f32 = 18.0;
pub const LEADING: f32 = 6.0;

pub const HOVER_TRAVEL: f32 = 1.0;
pub const TYPE_TRAVEL: f32 = 3.0;
pub const PRESS_TRAVEL: f32 = 5.0;

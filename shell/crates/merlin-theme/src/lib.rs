//! The shell's look and motion: colours, sizes, curves and springs, ported
//! from the React shell's `tokens.ts` and `motion.ts`. Plain Rust with no
//! GPUI, so every value and curve is tested on its own.

pub mod chrome;
pub mod color;
pub mod motion;
pub mod palette;
pub mod theme;
pub mod tokens;

pub use color::Rgba;
pub use palette::{Mode, Palette, Role, palette};
pub use theme::Theme;

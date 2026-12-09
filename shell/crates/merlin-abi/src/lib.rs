//! Merlin's C ABI with Chromium (`packages/engine/include`, ABI 1).
//!
//! - [`entry`]: the executable's `main`, a port of the React Native host's
//!   `main.m`.
//! - [`host`]: `MerlinShellGetAPI`, which Chromium calls for every window.
//! - [`engine`]: safe calls into Chromium's `MerlinEngineAPI`.
//!
//! No panic crosses into C: every entry point catches unwinds.

pub mod engine;
pub mod entry;
mod ffi;
pub mod host;
pub mod time;
pub mod view;

pub use engine::{Engine, Subscription, engine};
pub use host::{OwnedRoot, ShellHost, WebKitDataReply};
pub use view::RawView;

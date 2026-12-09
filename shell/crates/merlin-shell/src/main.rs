//! The Merlin executable.
//!
//! Chromium owns the process: `main` (in `merlin-abi`, a port of the React
//! Native host's `main.m`) loads its framework and calls `ChromeMain`, and
//! Chromium asks this executable for each browser window's interface through
//! `MerlinShellGetAPI`. GPUI draws the interface, attached to Chromium's run
//! loop.

#![no_main]

mod browser_window;
mod engine;
mod gpui_app;
mod host;
mod look;
mod model;
mod platform;
mod prefs;
mod recovery;
mod trace;

merlin_abi::shell_main!(host::Shell::new());

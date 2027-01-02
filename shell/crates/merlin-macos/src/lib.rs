//! AppKit for the GPUI shell, through `objc2`.
//!
//! - [`root`]: the view Chromium puts in each window, which GPUI draws into.
//! - [`page`]: the views pages are shown in, beneath GPUI's content.
//! - [`input`]: routes a Chromium window's input through GPUI.
//! - [`defaults`]: the shell's preferences in user defaults.
//! - [`symbols`]: SF Symbols, drawn for GPUI.
//! - [`menus`]: native pop-up menus.
//! - [`apps`]: the Mac's other apps.
//! - [`hot_key`] and [`floating`]: a shortcut in every app, and a window over them.
//!
//! Everything here runs on the main thread, Chromium's UI thread.

pub mod apps;
pub mod dates;
pub mod defaults;
pub mod files;
pub mod floating;
pub mod hot_key;
pub mod input;
pub mod menus;
pub mod onboarding;
pub mod onboarding_import;
pub mod page;
pub mod quit;
pub mod root;
pub mod services;
pub mod share;
pub mod symbols;
pub mod system;
pub mod translation;
pub mod update;
pub mod webkit;
pub mod window_state;

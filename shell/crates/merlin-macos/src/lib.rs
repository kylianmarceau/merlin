//! AppKit for the GPUI shell, through `objc2`.
//!
//! - [`root`]: the view Chromium puts in each window, which GPUI draws into.
//! - [`page`]: the views pages are shown in, beneath GPUI's content.
//! - [`input`]: routes a Chromium window's input through GPUI.
//!
//! Everything here runs on the main thread, Chromium's UI thread.

pub mod input;
pub mod page;
pub mod root;

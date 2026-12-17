//! Views that cross the C interface.

use std::ffi::c_void;
use std::ptr::NonNull;

/// A pointer to a live `NSView`, passed to or from Chromium.
///
/// Holding one owns nothing: the code that made it keeps the view alive. Only
/// the unsafe crates (`merlin-abi`, `merlin-macos`) make one from a pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RawView(NonNull<c_void>);

impl RawView {
    /// # Safety
    ///
    /// `view` must point to an `NSView` that stays alive for as long as this
    /// value, or any copy of it, is used.
    pub unsafe fn new(view: NonNull<c_void>) -> Self {
        Self(view)
    }

    pub(crate) fn from_non_null(view: NonNull<c_void>) -> Self {
        Self(view)
    }

    /// The view's address, for Objective-C calls.
    pub fn as_ptr(self) -> *mut c_void {
        self.0.as_ptr()
    }

    /// The view's address as non-null.
    pub fn as_non_null(self) -> NonNull<c_void> {
        self.0
    }
}

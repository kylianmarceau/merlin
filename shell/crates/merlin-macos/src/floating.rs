//! A GPUI window of Merlin's own that floats over other apps without
//! bringing Merlin to the front.

use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_app_kit::NSView;
use objc2_foundation::{NSArray, NSPoint, NSRect, NSString};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// The display the pointer is on, as GPUI numbers them.
pub fn pointer_display() -> Option<u64> {
    // SAFETY: Class properties and a screen's own, read on the main thread;
    // "NSScreenNumber" is always an NSNumber.
    unsafe {
        let at: NSPoint = msg_send![class!(NSEvent), mouseLocation];
        let screens: objc2::rc::Retained<NSArray<AnyObject>> = msg_send![class!(NSScreen), screens];
        screens.iter().find_map(|screen| {
            let frame: NSRect = msg_send![&*screen, frame];
            let inside = at.x >= frame.origin.x
                && at.x < frame.origin.x + frame.size.width
                && at.y >= frame.origin.y
                && at.y <= frame.origin.y + frame.size.height;
            if !inside {
                return None;
            }
            let about: *mut AnyObject = msg_send![&*screen, deviceDescription];
            let number: *mut AnyObject = msg_send![about, objectForKey: &*NSString::from_str("NSScreenNumber")];
            let number: u32 = msg_send![number.as_ref()?, unsignedIntValue];
            Some(u64::from(number))
        })
    }
}

/// Shows only what `window` draws, over every app and in every desktop,
/// full-screen ones too.
pub fn float_over_apps(window: &gpui::Window) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return };
    // SAFETY: GPUI's own view, live while its window is, on the main thread.
    let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
    let Some(window) = view.window() else { return };
    // NSWindowCollectionBehaviorCanJoinAllSpaces, Transient, IgnoresCycle and
    // FullScreenAuxiliary.
    let behavior: usize = 1 | 1 << 3 | 1 << 6 | 1 << 8;
    // SAFETY: Plain properties of a live panel; a window without one of the
    // title bar's buttons answers nil, and a message to nil does nothing.
    unsafe {
        let () = msg_send![&*window, setCollectionBehavior: behavior];
        let () = msg_send![&*window, setHasShadow: false];
        let () = msg_send![&*window, setHidesOnDeactivate: false];
        let () = msg_send![&*window, setAnimationBehavior: 2isize];
        for button in 0..3usize {
            let button: *mut AnyObject = msg_send![&*window, standardWindowButton: button];
            if let Some(button) = button.as_ref() {
                let () = msg_send![button, setHidden: true];
            }
        }
    }
}

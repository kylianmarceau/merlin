//! A GPUI window of Merlin's own that floats over other apps without
//! bringing Merlin to the front.

use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_app_kit::NSView;
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::root::HostWindow;
use crate::window_state::watched;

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
    let Some(window) = native(window) else { return };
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

/// GPUI's own window.
fn native(window: &gpui::Window) -> Option<objc2::rc::Retained<objc2_app_kit::NSWindow>> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return None };
    // SAFETY: GPUI's own view, live while its window is, on the main thread.
    let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
    view.window()
}

/// A place on the screen, as AppKit counts it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenPlace(NSRect);

/// Where a part of `window` is on the screen, given from its top left.
pub fn on_screen(window: &gpui::Window, (x, y): (f32, f32), (width, height): (f32, f32)) -> Option<ScreenPlace> {
    let frame = native(window)?.frame();
    let (x, y, width, height) = (f64::from(x), f64::from(y), f64::from(width), f64::from(height));
    let origin = NSPoint::new(frame.origin.x + x, frame.origin.y + frame.size.height - y - height);
    Some(ScreenPlace(NSRect::new(origin, NSSize::new(width, height))))
}

/// Puts a browser window that has just been made, and isn't seen yet, there.
pub fn put(window: HostWindow, ScreenPlace(frame): ScreenPlace) {
    let window = window.as_non_null().as_ptr().cast::<AnyObject>();
    // SAFETY: A live NSWindow (AppKit has just reported it) on the main thread.
    unsafe {
        let () = msg_send![window, setFrame: frame, display: false];
    }
}

/// Whether anything of a browser window shows. Hidden so, it draws on.
pub fn set_seen(window: HostWindow, seen: bool) {
    let window = window.as_non_null().as_ptr().cast::<AnyObject>();
    if !watched(window) {
        return;
    }
    // SAFETY: An NSWindow its watch retains, asked on the main thread.
    unsafe {
        let (is, alpha): (f64, f64) = (msg_send![window, alphaValue], if seen { 1.0 } else { 0.0 });
        if is != alpha {
            let () = msg_send![window, setAlphaValue: alpha];
        }
    }
}

/// Whether a browser window has the keyboard.
pub fn has_keyboard(window: HostWindow) -> bool {
    let window = window.as_non_null().as_ptr().cast::<AnyObject>();
    // SAFETY: An NSWindow its watch retains, asked on the main thread.
    watched(window) && unsafe { msg_send![window, isKeyWindow] }
}

/// Gives a browser window the keyboard.
pub fn bring_forward(window: HostWindow) {
    let window = window.as_non_null().as_ptr().cast::<AnyObject>();
    if watched(window) {
        // SAFETY: An NSWindow its watch retains, asked on the main thread.
        unsafe {
            let () = msg_send![window, makeKeyAndOrderFront: std::ptr::null_mut::<AnyObject>()];
        }
    }
}

/// Closes a browser window as its close button does.
pub fn close(window: HostWindow) {
    let window = window.as_non_null().as_ptr().cast::<AnyObject>();
    if watched(window) {
        // SAFETY: An NSWindow its watch retains, asked on the main thread.
        unsafe {
            let () = msg_send![window, performClose: std::ptr::null_mut::<AnyObject>()];
        }
    }
}

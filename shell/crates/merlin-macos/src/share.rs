//! The system's share menu for a page.

use objc2::rc::{Allocated, Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use crate::root::HostWindow;

/// `NSRectEdgeMinY` and `NSRectEdgeMaxY`: below something in a view that
/// counts from its bottom, and in one that counts from its top.
const BELOW: (usize, usize) = (1, 3);

/// Shows the share menu for `url` under `anchor` (x, y, width and height in
/// points from the window's top left). It runs AppKit's menu tracking, so
/// call it from a task on the main queue, never from inside GPUI.
pub fn share(window: HostWindow, url: &str, anchor: (f32, f32, f32, f32)) {
    autoreleasepool(|_| {
        // SAFETY: `window` is a live NSWindow, as `HostWindow` promises, on
        // the main thread. Each message has the argument types its method
        // takes, and nil is checked for before use.
        unsafe {
            let window: *mut AnyObject = window.as_non_null().as_ptr().cast();
            let view: *mut AnyObject = msg_send![window, contentView];
            let text = NSString::from_str(url);
            let link: *mut AnyObject = msg_send![class!(NSURL), URLWithString: &*text];
            if view.is_null() || link.is_null() {
                return;
            }
            let items: Retained<AnyObject> = msg_send![class!(NSArray), arrayWithObject: link];
            let picker: Allocated<AnyObject> = msg_send![class!(NSSharingServicePicker), alloc];
            let picker: Retained<AnyObject> = msg_send![picker, initWithItems: &*items];
            let bounds: NSRect = msg_send![view, bounds];
            let flipped: bool = msg_send![view, isFlipped];
            let (x, y, width, height) = anchor;
            let top = if flipped { f64::from(y) } else { bounds.size.height - f64::from(y + height) };
            let rect = NSRect::new(NSPoint::new(f64::from(x), top), NSSize::new(f64::from(width), f64::from(height)));
            let edge = if flipped { BELOW.1 } else { BELOW.0 };
            let () = msg_send![&*picker, showRelativeToRect: rect, ofView: view, preferredEdge: edge];
        }
    })
}

//! The views Chromium's pages are shown in.
//!
//! A [`PageHolder`] is an empty view GPUI shows beneath its content, as a
//! [`gpui::NativeView`] that the window's page slot paints. `attach_page`
//! puts the page's own view inside it, and the holder keeps that view filling
//! it as GPUI lays it out.

use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::OnceLock;

use merlin_abi::RawView;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_app_kit::{NSColor, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize};

fn holder_class() -> &'static AnyClass {
    static CLASS: OnceLock<&'static AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        let name = c"MerlinPageHolder";
        let Some(mut builder) = ClassBuilder::new(name, class!(NSView)) else {
            return AnyClass::get(name).expect("MerlinPageHolder is registered");
        };
        // SAFETY: Each function's signature matches its selector's.
        unsafe {
            builder.add_method(sel!(setFrameSize:), set_frame_size as extern "C" fn(_, _, _));
            builder.add_method(sel!(didAddSubview:), did_add_subview as extern "C" fn(_, _, _));
        }
        builder.register()
    })
}

/// Makes every subview fill the holder: a page is always the holder's size.
fn fill(holder: &AnyObject) {
    // SAFETY: `holder` is a live view on the main thread.
    unsafe {
        let bounds: NSRect = msg_send![holder, bounds];
        let subviews: *mut AnyObject = msg_send![holder, subviews];
        let count: usize = msg_send![subviews, count];
        for index in 0..count {
            let view: *mut AnyObject = msg_send![subviews, objectAtIndex: index];
            let frame: NSRect = msg_send![view, frame];
            if frame != bounds {
                let () = msg_send![view, setFrame: bounds];
            }
            // NSViewWidthSizable | NSViewHeightSizable.
            let () = msg_send![view, setAutoresizingMask: 2usize | 16usize];
        }
    }
}

extern "C" fn set_frame_size(this: &AnyObject, _: Sel, size: NSSize) {
    // SAFETY: NSView implements setFrameSize:.
    let () = unsafe { msg_send![super(this, class!(NSView)), setFrameSize: size] };
    fill(this);
}

extern "C" fn did_add_subview(this: &AnyObject, _: Sel, subview: *mut AnyObject) {
    // SAFETY: NSView implements didAddSubview:.
    let () = unsafe { msg_send![super(this, class!(NSView)), didAddSubview: subview] };
    fill(this);
}

/// An empty view for one page slot.
#[derive(Debug, Clone)]
pub struct PageHolder {
    view: Retained<NSView>,
}

impl PageHolder {
    /// A new holder, in no window yet.
    pub fn new() -> Self {
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 100.0));
        // SAFETY: The class is an NSView subclass; initWithFrame: is its initializer.
        let view: Retained<NSView> = unsafe {
            let view: *mut AnyObject = msg_send![holder_class(), alloc];
            let view: *mut AnyObject = msg_send![view, initWithFrame: frame];
            Retained::from_raw(view.cast()).expect("a page holder")
        };
        view.setWantsLayer(true);
        Self { view }
    }

    /// The holder, for `attach_page` and `detach_page`.
    pub fn raw(&self) -> RawView {
        // SAFETY: `self.view` keeps the view alive while `self` lives.
        unsafe { RawView::new(NonNull::from(&*self.view).cast()) }
    }

    /// Sizes a page just attached to the holder. Chromium may set the page's
    /// frame after adding it, so the holder's own sizing on adding it isn't
    /// enough; a page laid out at zero size has no links to hint.
    pub fn fit(&self) {
        fill(&self.view);
    }

    /// The colour the holder shows while no page fills it.
    pub fn set_sheet(&self, colour: Option<[u8; 3]>) {
        let colour = colour.map(|colour| {
            let [r, g, b] = colour.map(|part| f64::from(part) / 255.0);
            NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0).CGColor()
        });
        // SAFETY: The view is layer-backed (see `new`), and a message to no
        // layer does nothing. CALayer keeps the colour itself.
        unsafe {
            let layer: *mut AnyObject = msg_send![&*self.view, layer];
            let () = msg_send![layer, setBackgroundColor: colour.as_deref()];
        }
    }

    /// Whether the holder is in a window, which `attach_page` requires.
    pub fn in_window(&self) -> bool {
        self.view.window().is_some()
    }

    /// Shows the holder in a GPUI window, beneath its content. GPUI decides
    /// its frame and order from then on.
    pub fn native_view(&self, window: &mut gpui::Window, cx: &mut gpui::App) -> anyhow::Result<gpui::NativeView> {
        let view: NonNull<c_void> = NonNull::from(&*self.view).cast();
        // SAFETY: A live NSView that is in no other hierarchy yet (it was just
        // made, and only this call puts it anywhere).
        unsafe { gpui::NativeView::new(view, window, cx) }
    }
}

impl Default for PageHolder {
    fn default() -> Self {
        Self::new()
    }
}

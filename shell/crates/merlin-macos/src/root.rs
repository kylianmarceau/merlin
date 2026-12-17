//! The view Chromium asks for with `create_root`.
//!
//! Chromium puts it in the window as the whole window's content. GPUI then
//! opens a window hosted in that `NSWindow`, with this view as its host view,
//! once the view is in the window (`viewDidMoveToWindow`).

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::OnceLock;

use merlin_abi::{OwnedRoot, RawView};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize};

/// What a root view tells its owner when it moves into or out of a window.
type WindowCallback = Box<dyn Fn(Option<HostWindow>)>;

/// The `NSWindow` a root view is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostWindow(NonNull<c_void>);

impl HostWindow {
    /// The window's address.
    pub fn as_non_null(self) -> NonNull<c_void> {
        self.0
    }

    /// A handle GPUI can open a window into, drawing inside `host_view`.
    pub fn gpui_handle(self, host_view: RawView) -> gpui::ExternalWindowHandle {
        // SAFETY: `self` is a live NSWindow (it was just reported by AppKit)
        // and `host_view` a live NSView inside it.
        unsafe { gpui::ExternalWindowHandle::new(self.0, Some(host_view.as_non_null())) }
    }
}

const CALLBACK_IVAR: &std::ffi::CStr = c"merlinWindowCallback";

fn root_class() -> &'static AnyClass {
    static CLASS: OnceLock<&'static AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        let name = c"MerlinShellRootView";
        let Some(mut builder) = ClassBuilder::new(name, class!(NSView)) else {
            return AnyClass::get(name).expect("MerlinShellRootView is registered");
        };
        builder.add_ivar::<*mut c_void>(CALLBACK_IVAR);
        // SAFETY: Each function's signature matches its selector's.
        unsafe {
            builder.add_method(sel!(viewDidMoveToWindow), view_did_move_to_window as extern "C" fn(_, _));
            builder.add_method(sel!(isOpaque), not_opaque as extern "C" fn(_, _) -> _);
            builder.add_method(sel!(dealloc), dealloc as extern "C" fn(_, _));
        }
        builder.register()
    })
}

fn callback_slot(view: &AnyObject) -> *mut *mut c_void {
    let ivar = view.class().instance_variable(CALLBACK_IVAR).expect("MerlinShellRootView has its callback ivar");
    // SAFETY: The ivar was declared as `*mut c_void` on this class.
    unsafe { ivar.load_ptr::<*mut c_void>(view) }
}

extern "C" fn view_did_move_to_window(this: &AnyObject, _: Sel) {
    // SAFETY: The superclass is NSView, which implements this selector.
    let () = unsafe { msg_send![super(this, class!(NSView)), viewDidMoveToWindow] };
    // SAFETY: `this` is a live view; `window` returns it or nil.
    let window: *mut AnyObject = unsafe { msg_send![this, window] };
    // SAFETY: The slot holds null or the `RefCell<Option<WindowCallback>>` set in `new`.
    let callback = unsafe { (*callback_slot(this)).cast::<RefCell<Option<WindowCallback>>>() };
    // SAFETY: As above; the box lives until dealloc.
    let Some(callback) = (unsafe { callback.as_ref() }) else {
        return;
    };
    // AppKit can call back while the owner is already handling a move.
    let Ok(callback) = callback.try_borrow() else {
        return;
    };
    if let Some(callback) = callback.as_ref() {
        let window = NonNull::new(window.cast::<c_void>()).map(HostWindow);
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| callback(window))).is_err() {
            log::error!("a root view's window callback panicked");
        }
    }
}

extern "C" fn not_opaque(_: &AnyObject, _: Sel) -> objc2::runtime::Bool {
    objc2::runtime::Bool::NO
}

extern "C" fn dealloc(this: &AnyObject, _: Sel) {
    // SAFETY: The slot holds null or the box `new` leaked, freed only here.
    unsafe {
        let slot = callback_slot(this);
        let callback = (*slot).cast::<RefCell<Option<WindowCallback>>>();
        if !callback.is_null() {
            drop(Box::from_raw(callback));
            *slot = std::ptr::null_mut();
        }
        let () = msg_send![super(this, class!(NSView)), dealloc];
    }
}

/// The root view of one browser window.
#[derive(Debug)]
pub struct RootView {
    view: Retained<NSView>,
}

impl RootView {
    /// A transparent view that fills its window, calling `on_window` each time
    /// it moves into a window (`Some`) or out of one (`None`).
    pub fn new(on_window: impl Fn(Option<HostWindow>) + 'static) -> Self {
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1200.0, 800.0));
        // SAFETY: The class is an NSView subclass; initWithFrame: is its initializer.
        let view: Retained<NSView> = unsafe {
            let view: *mut AnyObject = msg_send![root_class(), alloc];
            let view: *mut AnyObject = msg_send![view, initWithFrame: frame];
            Retained::from_raw(view.cast()).expect("a root view")
        };
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        view.setWantsLayer(true);
        let callback: Box<RefCell<Option<WindowCallback>>> = Box::new(RefCell::new(Some(Box::new(on_window))));
        // SAFETY: The slot is this view's own ivar; dealloc frees the box.
        unsafe { *callback_slot(&view) = Box::into_raw(callback).cast() };
        Self { view }
    }

    /// The view, for GPUI and the engine.
    pub fn raw(&self) -> RawView {
        // SAFETY: `self.view` keeps the view alive while `self` lives.
        unsafe { RawView::new(NonNull::from(&*self.view).cast()) }
    }

    /// The window it is in.
    pub fn window(&self) -> Option<HostWindow> {
        // SAFETY: A live view; `window` returns it or nil.
        let window: *mut AnyObject = unsafe { msg_send![&*self.view, window] };
        NonNull::new(window.cast()).map(HostWindow)
    }

    /// A retain for Chromium, which releases it through `release_root`.
    pub fn retained_for_chromium(&self) -> OwnedRoot {
        let retained = Retained::into_raw(self.view.clone());
        // SAFETY: `into_raw` gave up one retain, which the OwnedRoot now owns.
        unsafe { OwnedRoot::from_retained(RawView::new(NonNull::new(retained.cast()).expect("a retained view"))) }
    }

    /// Stops reporting window moves; the view keeps whatever it shows.
    pub fn forget_callback(&self) {
        // SAFETY: The slot holds null or the box set in `new`, alive until dealloc.
        let callback = unsafe { (*callback_slot(&self.view)).cast::<RefCell<Option<WindowCallback>>>() };
        // SAFETY: As above.
        if let Some(callback) = unsafe { callback.as_ref() }
            && let Ok(mut callback) = callback.try_borrow_mut()
        {
            *callback = None;
        }
    }
}

/// Releases the retain `RootView::retained_for_chromium` gave Chromium, and
/// takes the view out of its window.
pub fn release_root(root: OwnedRoot) {
    let view = root.into_retained();
    // SAFETY: `release_root` gives back the +1 retain `create_root` returned.
    let view = unsafe { Retained::<NSView>::from_raw(view.as_ptr().cast()) };
    if let Some(view) = view {
        view.removeFromSuperview();
    }
}

impl RootView {
    /// Tells Chromium the window's interface has drawn, so it shows the window
    /// (`ReactBrowserWindow::HoldUntilDrawn` waits for this notification on the
    /// root view; the name is the React Native one until phase 7's renames).
    pub fn announce_content_appeared(&self) {
        // SAFETY: Posting a notification with a live object on the main thread.
        unsafe {
            let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            let name = objc2_foundation::NSString::from_str("RCTContentDidAppearNotification");
            let () = msg_send![center, postNotificationName: &*name, object: &*self.view];
        }
    }
}

/// Which appearance AppKit draws the shell's own native parts in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    /// The window's, which Chromium sets from macOS's mode.
    #[default]
    System,
    Light,
    Dark,
}

impl RootView {
    /// Puts the root view in `appearance` (`ShellWindowAppearance.swift`).
    ///
    /// The shell draws its own colours, but AppKit still draws native menus
    /// and input-method windows from the view's appearance. Chromium resets
    /// the window's appearance whenever its colour mode changes, so this
    /// sets the view, and `System` clears it to follow the window again.
    pub fn set_appearance(&self, appearance: Appearance) {
        let name = match appearance {
            Appearance::System => None,
            Appearance::Light => Some("NSAppearanceNameAqua"),
            Appearance::Dark => Some("NSAppearanceNameDarkAqua"),
        };
        // SAFETY: `appearanceNamed:` takes a string and returns an
        // autoreleased appearance or nil; `setAppearance:` takes one or nil,
        // on a live view, on the main thread.
        unsafe {
            let wanted: *mut AnyObject = match name {
                Some(name) => {
                    let name = objc2_foundation::NSString::from_str(name);
                    msg_send![class!(NSAppearance), appearanceNamed: &*name]
                }
                None => std::ptr::null_mut(),
            };
            let current: *mut AnyObject = msg_send![&*self.view, appearance];
            if current != wanted {
                let () = msg_send![&*self.view, setAppearance: wanted];
            }
        }
    }
}

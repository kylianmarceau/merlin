//! Routes a Chromium window's input through GPUI.
//!
//! GPUI draws a hosted window's interface over the pages it shows as native
//! views. It decides which of them has keyboard input, and offers itself keys
//! and clicks ahead of a page only where its bindings or content need them
//! (`gpui_macos::hosted_window`). AppKit asks the window, so the window has to
//! ask GPUI: this gives each browser window a subclass of Chromium's own
//! window class, made at run time, whose `sendEvent:`, `keyDown:`,
//! `performKeyEquivalent:` and `makeFirstResponder:` go through GPUI first and
//! then to Chromium's implementation. Chromium's window class and its own
//! overrides (command dispatch, key equivalents, the modal key layer behind
//! the page) are unchanged, and nothing in Chromium needs rebuilding.
//!
//! The subclass hides itself as Key-Value Observing's does: `class` answers
//! Chromium's class.

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_void};
use std::ptr::NonNull;
use std::sync::Mutex;

use gpui_platform::macos_hosted_window as hosted;
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{msg_send, sel};

use crate::root::HostWindow;

const PREFIX: &str = "MerlinGPUIHosted_";

#[link(name = "objc")]
unsafe extern "C" {
    fn object_setClass(object: *mut AnyObject, class: *const AnyClass) -> *const AnyClass;
    fn object_getClass(object: *const AnyObject) -> *const AnyClass;
}

/// Subclasses made so far, by the address of the class they subclass.
fn subclasses() -> &'static Mutex<HashMap<usize, usize>> {
    static SUBCLASSES: std::sync::OnceLock<Mutex<HashMap<usize, usize>>> =
        std::sync::OnceLock::new();
    SUBCLASSES.get_or_init(Default::default)
}

/// Chromium's class: the superclass of the hosting subclass `this` is an instance of.
fn original_class(this: &AnyObject) -> &'static AnyClass {
    // SAFETY: `this` is a live object.
    let mut class = unsafe { object_getClass(this) };
    // SAFETY: Classes are never deallocated; walking superclasses is safe.
    while let Some(current) = unsafe { class.as_ref() } {
        if current.name().to_bytes().starts_with(PREFIX.as_bytes()) {
            return current
                .superclass()
                .expect("a hosting subclass has Chromium's class as superclass");
        }
        class = current.superclass().map_or(std::ptr::null(), |c| c as *const _);
    }
    // Not hosted (can't happen: only hosted windows have these methods).
    this.class()
}

fn non_null(object: &AnyObject) -> NonNull<c_void> {
    NonNull::from(object).cast()
}

extern "C" fn send_event(this: &AnyObject, _: Sel, event: *mut AnyObject) {
    let superclass = original_class(this);
    let Some(event) = NonNull::new(event.cast::<c_void>()) else {
        return;
    };
    // SAFETY: `this` is a live hosted window and `event` a live NSEvent;
    // the closure calls Chromium's implementation exactly as AppKit would.
    unsafe {
        hosted::send_event(non_null(this), event, || {
            let () = msg_send![super(this, superclass), sendEvent: event.as_ptr().cast::<AnyObject>()];
        });
    }
}

extern "C" fn key_down(this: &AnyObject, _: Sel, event: *mut AnyObject) {
    let superclass = original_class(this);
    let Some(event) = NonNull::new(event.cast::<c_void>()) else {
        return;
    };
    // SAFETY: As in `send_event`.
    unsafe {
        hosted::key_down(non_null(this), event, || {
            let () = msg_send![super(this, superclass), keyDown: event.as_ptr().cast::<AnyObject>()];
        });
    }
}

extern "C" fn perform_key_equivalent(this: &AnyObject, _: Sel, event: *mut AnyObject) -> Bool {
    let superclass = original_class(this);
    let Some(event) = NonNull::new(event.cast::<c_void>()) else {
        return Bool::NO;
    };
    // SAFETY: As in `send_event`.
    let handled = unsafe {
        hosted::perform_key_equivalent(non_null(this), event, || {
            let handled: Bool = msg_send![
                super(this, superclass),
                performKeyEquivalent: event.as_ptr().cast::<AnyObject>()
            ];
            handled.as_bool()
        })
    };
    Bool::new(handled)
}

extern "C" fn make_first_responder(this: &AnyObject, _: Sel, responder: *mut AnyObject) -> Bool {
    let superclass = original_class(this);
    let responder = NonNull::new(responder.cast::<c_void>());
    // SAFETY: `this` is a live hosted window and `responder` null or a live
    // responder in it.
    let accepted = unsafe {
        hosted::make_first_responder(non_null(this), responder, || {
            let accepted: Bool = msg_send![
                super(this, superclass),
                makeFirstResponder: responder.map_or(std::ptr::null_mut(), |r| r.as_ptr()).cast::<AnyObject>()
            ];
            accepted.as_bool()
        })
    };
    Bool::new(accepted)
}

extern "C" fn class_of(this: &AnyObject, _: Sel) -> *const AnyClass {
    original_class(this)
}

fn hosting_subclass(original: &'static AnyClass) -> Option<&'static AnyClass> {
    let mut made = subclasses().lock().ok()?;
    let key = original as *const AnyClass as usize;
    if let Some(&class) = made.get(&key) {
        // SAFETY: The value is a registered class, which is never freed.
        return unsafe { (class as *const AnyClass).as_ref() };
    }
    let name = CString::new(format!("{PREFIX}{}", original.name().to_string_lossy())).ok()?;
    let class = match ClassBuilder::new(&name, original) {
        Some(mut builder) => {
            // SAFETY: Each function's signature matches its selector's.
            unsafe {
                builder.add_method(sel!(sendEvent:), send_event as extern "C" fn(_, _, _));
                builder.add_method(sel!(keyDown:), key_down as extern "C" fn(_, _, _));
                builder.add_method(
                    sel!(performKeyEquivalent:),
                    perform_key_equivalent as extern "C" fn(_, _, _) -> _,
                );
                builder.add_method(
                    sel!(makeFirstResponder:),
                    make_first_responder as extern "C" fn(_, _, _) -> _,
                );
                builder.add_method(sel!(class), class_of as extern "C" fn(_, _) -> _);
            }
            builder.register()
        }
        None => AnyClass::get(&name)?,
    };
    made.insert(key, class as *const AnyClass as usize);
    Some(class)
}

/// Whether `window` already routes its input through GPUI.
pub fn routes_through_gpui(window: HostWindow) -> bool {
    // SAFETY: A live window.
    let class = unsafe { object_getClass(window.as_non_null().as_ptr().cast()).as_ref() };
    class.is_some_and(|class| class_name(class).to_bytes().starts_with(PREFIX.as_bytes()))
}

fn class_name(class: &AnyClass) -> &CStr {
    class.name()
}

/// Makes `window` route its input through GPUI, as described above. Call it
/// once GPUI hosts a window in it; calling it again does nothing.
pub fn route_through_gpui(window: HostWindow) -> bool {
    if routes_through_gpui(window) {
        return true;
    }
    let object = window.as_non_null().as_ptr().cast::<AnyObject>();
    // SAFETY: A live window; its class is registered.
    let Some(original) = (unsafe { object_getClass(object).as_ref() }) else {
        return false;
    };
    let Some(subclass) = hosting_subclass(original) else {
        log::error!("couldn't make a GPUI hosting class for {:?}", original.name());
        return false;
    };
    // SAFETY: `subclass` derives from the window's own class and adds only
    // methods, no instance variables, so the object's layout is unchanged.
    unsafe { object_setClass(object, subclass) };
    true
}

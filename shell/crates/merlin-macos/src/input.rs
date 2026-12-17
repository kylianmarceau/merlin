//! Routes a Chromium window's input through GPUI.
//!
//! GPUI draws a hosted window's interface over the pages it shows as native
//! views. It decides which of them has keyboard input, and offers itself keys
//! and clicks ahead of a page only where its bindings or content need them
//! (`gpui_macos::hosted_window`). AppKit asks the window, so the window has to
//! ask GPUI: the first time a browser window is hosted, its class (Chromium's
//! own window class) gets `sendEvent:`, `keyDown:`, `performKeyEquivalent:`
//! and `makeFirstResponder:` that go through GPUI first and then to the
//! implementation the class had. A window GPUI doesn't host goes straight to
//! that implementation. Chromium's overrides (command dispatch, key
//! equivalents, the modal key layer behind the page) are unchanged, and
//! nothing in Chromium needs rebuilding.
//!
//! The methods are replaced in the class rather than by giving each window
//! a subclass: Key-Value Observing gives an observed window a subclass of
//! its own, and a subclass of that breaks KVO's bookkeeping (it crashed on
//! quit, in KVO's setters and its dealloc).

use std::cell::RefCell;
use std::ffi::{c_char, c_void};
use std::ptr::NonNull;

use gpui_platform::macos_hosted_window as hosted;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Method, Sel};
use objc2::{msg_send, sel};

use crate::root::HostWindow;

#[link(name = "objc")]
unsafe extern "C" {
    fn object_getClass(object: *const AnyObject) -> *const AnyClass;
    fn method_getTypeEncoding(method: *const Method) -> *const c_char;
    fn class_replaceMethod(class: *const AnyClass, name: Sel, imp: Imp, types: *const c_char) -> Option<Imp>;
}

/// A window class whose input goes through GPUI, and the implementations
/// it had before.
#[derive(Clone, Copy)]
struct Hooked {
    class: usize,
    send_event: Imp,
    key_down: Imp,
    perform_key_equivalent: Imp,
    make_first_responder: Imp,
}

/// What hears a panic in input handling.
type PanicHandler = Box<dyn Fn(String)>;

thread_local! {
    static HOOKED: RefCell<Vec<Hooked>> = const { RefCell::new(Vec::new()) };
    static ON_PANIC: RefCell<Option<PanicHandler>> = const { RefCell::new(None) };
}

/// Calls `handler` with the message when handling a window's input panics
/// (a GPUI listener failed). The event is dropped; AppKit carries on.
pub fn on_panic(handler: impl Fn(String) + 'static) {
    ON_PANIC.with_borrow_mut(|slot| *slot = Some(Box::new(handler)));
}

/// The message a panic carried.
pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic without a message".to_owned())
}

/// Runs an input hook's body, which must never unwind into AppKit.
fn guarded<R>(fallback: R, body: impl FnOnce() -> R) -> R {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)) {
        Ok(result) => result,
        Err(payload) => {
            let message = panic_message(payload.as_ref());
            log::error!("handling a window's input panicked: {message}");
            ON_PANIC.with_borrow(|handler| {
                if let Some(handler) = handler {
                    handler(message);
                }
            });
            fallback
        }
    }
}

/// The hooked class `this` is (or inherits from), nearest first.
fn hooked_for(this: &AnyObject) -> Option<Hooked> {
    // SAFETY: `this` is a live object.
    let mut class = unsafe { object_getClass(this) };
    HOOKED.with_borrow(|hooked| {
        // SAFETY: Classes are never deallocated; walking superclasses is safe.
        while let Some(current) = unsafe { class.as_ref() } {
            if let Some(found) = hooked.iter().find(|h| h.class == current as *const AnyClass as usize) {
                return Some(*found);
            }
            class = current.superclass().map_or(std::ptr::null(), |c| c as *const _);
        }
        None
    })
}

fn non_null(object: &AnyObject) -> NonNull<c_void> {
    NonNull::from(object).cast()
}

type ObjectFn = unsafe extern "C-unwind" fn(*const AnyObject, Sel, *mut AnyObject);
type BoolFn = unsafe extern "C-unwind" fn(*const AnyObject, Sel, *mut AnyObject) -> Bool;

/// Calls `imp`, the class's own `(void)method:(id)argument`.
///
/// # Safety
/// `imp` implements `sel` with that signature for `this`'s class.
unsafe fn call_void(imp: Imp, this: &AnyObject, sel: Sel, argument: *mut AnyObject) {
    // SAFETY: The caller guarantees the signature.
    let imp: ObjectFn = unsafe { std::mem::transmute::<Imp, ObjectFn>(imp) };
    // SAFETY: As above, with live arguments.
    unsafe { imp(this, sel, argument) }
}

/// Calls `imp`, the class's own `(BOOL)method:(id)argument`.
///
/// # Safety
/// As [`call_void`].
unsafe fn call_bool(imp: Imp, this: &AnyObject, sel: Sel, argument: *mut AnyObject) -> bool {
    // SAFETY: The caller guarantees the signature.
    let imp: BoolFn = unsafe { std::mem::transmute::<Imp, BoolFn>(imp) };
    // SAFETY: As above, with live arguments.
    unsafe { imp(this, sel, argument) }.as_bool()
}

extern "C-unwind" fn send_event(this: &AnyObject, sel: Sel, event: *mut AnyObject) {
    guarded((), || send_event_inner(this, sel, event))
}

fn send_event_inner(this: &AnyObject, sel: Sel, event: *mut AnyObject) {
    let Some(hooked) = hooked_for(this) else { return };
    let Some(event_ptr) = NonNull::new(event.cast::<c_void>()) else { return };
    // SAFETY: `this` is a live window and `event` a live NSEvent; the closure
    // calls the class's own implementation exactly as AppKit would.
    unsafe {
        hosted::send_event(non_null(this), event_ptr, || call_void(hooked.send_event, this, sel, event));
    }
}

extern "C-unwind" fn key_down(this: &AnyObject, sel: Sel, event: *mut AnyObject) {
    guarded((), || key_down_inner(this, sel, event))
}

fn key_down_inner(this: &AnyObject, sel: Sel, event: *mut AnyObject) {
    let Some(hooked) = hooked_for(this) else { return };
    let Some(event_ptr) = NonNull::new(event.cast::<c_void>()) else { return };
    // SAFETY: As in `send_event`.
    unsafe {
        hosted::key_down(non_null(this), event_ptr, || call_void(hooked.key_down, this, sel, event));
    }
}

extern "C-unwind" fn perform_key_equivalent(this: &AnyObject, sel: Sel, event: *mut AnyObject) -> Bool {
    guarded(Bool::NO, || perform_key_equivalent_inner(this, sel, event))
}

fn perform_key_equivalent_inner(this: &AnyObject, sel: Sel, event: *mut AnyObject) -> Bool {
    let Some(hooked) = hooked_for(this) else { return Bool::NO };
    let Some(event_ptr) = NonNull::new(event.cast::<c_void>()) else { return Bool::NO };
    // SAFETY: As in `send_event`.
    let handled = unsafe {
        hosted::perform_key_equivalent(non_null(this), event_ptr, || call_bool(hooked.perform_key_equivalent, this, sel, event))
    };
    Bool::new(handled)
}

extern "C-unwind" fn make_first_responder(this: &AnyObject, sel: Sel, responder: *mut AnyObject) -> Bool {
    guarded(Bool::NO, || make_first_responder_inner(this, sel, responder))
}

fn make_first_responder_inner(this: &AnyObject, sel: Sel, responder: *mut AnyObject) -> Bool {
    let Some(hooked) = hooked_for(this) else { return Bool::NO };
    let responder_ptr = NonNull::new(responder.cast::<c_void>());
    // SAFETY: `this` is a live window and `responder` null or a live
    // responder in it.
    let accepted = unsafe {
        hosted::make_first_responder(non_null(this), responder_ptr, || {
            call_bool(hooked.make_first_responder, this, sel, responder)
        })
    };
    Bool::new(accepted)
}

/// Chromium's class for `window`: `-class`, which answers past any
/// subclass Key-Value Observing made.
fn real_class(window: &AnyObject) -> &'static AnyClass {
    // SAFETY: `-class` takes no arguments and returns a class.
    unsafe { msg_send![window, class] }
}

/// Replaces `sel` in `class` with `imp`, returning what `class` answered
/// with before (its own method or an inherited one).
///
/// # Safety
/// `imp` has the signature of `class`'s `sel`.
unsafe fn replace(class: &AnyClass, sel: Sel, imp: Imp) -> Option<Imp> {
    let method = class.instance_method(sel)?;
    let original = method.implementation();
    // SAFETY: `method` is a live method of `class`; its type encoding
    // describes `imp` too, per the caller.
    unsafe {
        let types = method_getTypeEncoding(method);
        class_replaceMethod(class, sel, imp, types);
    }
    Some(original)
}

/// Whether `window`'s input goes through GPUI.
pub fn routes_through_gpui(window: HostWindow) -> bool {
    // SAFETY: A live window.
    let object = unsafe { window.as_non_null().cast::<AnyObject>().as_ref() };
    hooked_for(object).is_some()
}

/// Makes `window` route its input through GPUI, as described above. Call it
/// once GPUI hosts a window in it; calling it again does nothing.
pub fn route_through_gpui(window: HostWindow) -> bool {
    // SAFETY: A live window.
    let object = unsafe { window.as_non_null().cast::<AnyObject>().as_ref() };
    if routes_through_gpui(window) {
        return true;
    }
    let class = real_class(object);
    let address = class as *const AnyClass as usize;
    // A hooked subclass would find this class's hook through `super` and
    // call itself again.
    let hooked_subclass = HOOKED.with_borrow(|hooked| {
        hooked.iter().any(|h| {
            // SAFETY: Hooked classes are registered classes, never freed.
            let mut current = unsafe { (h.class as *const AnyClass).as_ref() };
            while let Some(c) = current {
                if c as *const AnyClass as usize == address {
                    return true;
                }
                current = c.superclass();
            }
            false
        })
    });
    if hooked_subclass {
        log::error!("{:?} is a superclass of a hooked window class; its input can't go through GPUI", class.name());
        return false;
    }
    let as_imp = |f: *const ()| -> Imp {
        // SAFETY: `f` is one of the functions above, whose signatures match
        // the selectors they replace; Imp is a plain function pointer.
        unsafe { std::mem::transmute::<*const (), Imp>(f) }
    };
    // SAFETY: Each function's signature matches its selector's: an object
    // argument, returning nothing or a BOOL.
    let hooked = unsafe {
        let send = replace(class, sel!(sendEvent:), as_imp(send_event as *const ()));
        let key = replace(class, sel!(keyDown:), as_imp(key_down as *const ()));
        let equivalent = replace(class, sel!(performKeyEquivalent:), as_imp(perform_key_equivalent as *const ()));
        let first = replace(class, sel!(makeFirstResponder:), as_imp(make_first_responder as *const ()));
        match (send, key, equivalent, first) {
            (Some(send_event), Some(key_down), Some(perform_key_equivalent), Some(make_first_responder)) => {
                Hooked { class: address, send_event, key_down, perform_key_equivalent, make_first_responder }
            }
            _ => {
                log::error!("{:?} isn't a window class", class.name());
                return false;
            }
        }
    };
    HOOKED.with_borrow_mut(|all| all.push(hooked));
    true
}

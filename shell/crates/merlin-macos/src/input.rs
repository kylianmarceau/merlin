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

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_char, c_void};
use std::ptr::NonNull;
use std::rc::Rc;
use std::time::Instant;

use gpui_platform::macos_hosted_window as hosted;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Method, Sel};
use objc2::{msg_send, sel};
use objc2_app_kit::{NSEvent, NSEventModifierFlags as Flags, NSEventType, NSView};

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
    static CLICK: Cell<Option<Click>> = const { Cell::new(None) };
    static KEY: Cell<Option<Key>> = const { Cell::new(None) };
    static SHORTCUTS: RefCell<HashMap<NonNull<c_void>, Rc<ShortcutHandler>>> = RefCell::new(HashMap::new());
}

/// Where the mouse was last let go in a window, over a page or not.
#[derive(Clone, Copy)]
struct Click {
    window: NonNull<c_void>,
    at: (f32, f32),
    when: Instant,
}

/// The last letter typed in a window.
#[derive(Clone, Copy)]
struct Key {
    window: NonNull<c_void>,
    letter: char,
    when: Instant,
}

/// Where a window was last clicked, in points from its content's top left,
/// and when. Pages keep their clicks to themselves, so GPUI never sees one.
pub fn last_click(window: HostWindow) -> Option<((f32, f32), Instant)> {
    CLICK.get().filter(|click| click.window == window.as_non_null()).map(|click| (click.at, click.when))
}

fn note_click(window: &AnyObject, event: &NSEvent) {
    if event.r#type() != NSEventType::LeftMouseUp {
        return;
    }
    // SAFETY: `window` is a live NSWindow, whose content view is a view or nil.
    let content: Option<&NSView> = unsafe { msg_send![window, contentView] };
    let Some(content) = content else { return };
    let at = event.locationInWindow();
    let at = (at.x as f32, (content.frame().size.height - at.y) as f32);
    CLICK.set(Some(Click { window: non_null(window), at, when: Instant::now() }));
}

/// The last letter typed in a window, wherever it went, and when: the key
/// that opens a link goes to Chromium's own key layer. Nothing before it is
/// kept, nor anything typed with Command or Control.
pub fn last_key(window: HostWindow) -> Option<(char, Instant)> {
    KEY.get().filter(|key| key.window == window.as_non_null()).map(|key| (key.letter, key.when))
}

fn note_key(window: &AnyObject, event: &NSEvent) {
    if event.r#type() != NSEventType::KeyDown {
        return;
    }
    let plain = !event.modifierFlags().intersects(Flags::Command | Flags::Control);
    let typed = event.charactersIgnoringModifiers().filter(|_| plain).map(|typed| typed.to_string());
    let letter = typed.and_then(|typed| typed.chars().next()).filter(char::is_ascii_alphanumeric);
    KEY.set(letter.map(|letter| Key { window: non_null(window), letter, when: Instant::now() }));
}

/// Window commands that must work across changes of first responder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    NewTab,
    ToggleTabs,
    CommandMenu,
    /// ⌘O, which a compact window takes for "Open in Merlin".
    OpenInMerlin,
    /// ⌘[, ⌘] and ⌘R, which are the page's and Chromium's: only seen here.
    Back,
    Forward,
    Reload,
    /// ⌘Q, which the window takes only to ask first.
    Quit,
    /// Either of its keys came up again.
    QuitUp,
    Cycle {
        forward: bool,
        letter: bool,
    },
    TabUp,
    ControlUp,
    Move {
        forward: bool,
    },
    Commit,
    Cancel,
    /// Escape on its own, which almost always belongs to the page or a field.
    Escape,
}

struct ShortcutHandler {
    dispatch: Box<dyn Fn(Shortcut) -> bool>,
    /// Pair releases with the window that consumed the press. In particular,
    /// an ordinary Tab in a field must still reach that field.
    pressed: RefCell<HashMap<u16, Shortcut>>,
}

/// Removes a window's shortcuts when its GPUI interface goes away.
pub struct Shortcuts {
    window: NonNull<c_void>,
    handler: Rc<ShortcutHandler>,
}

impl std::fmt::Debug for Shortcuts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shortcuts").field("window", &self.window).finish_non_exhaustive()
    }
}

impl Shortcuts {
    pub fn new(window: HostWindow, dispatch: impl Fn(Shortcut) -> bool + 'static) -> Self {
        let window = window.as_non_null();
        let handler = Rc::new(ShortcutHandler { dispatch: Box::new(dispatch), pressed: RefCell::default() });
        SHORTCUTS.with_borrow_mut(|all| all.insert(window, handler.clone()));
        Self { window, handler }
    }
}

impl Drop for Shortcuts {
    fn drop(&mut self) {
        let _ = SHORTCUTS.try_with(|all| {
            let mut all = all.borrow_mut();
            if all.get(&self.window).is_some_and(|handler| Rc::ptr_eq(handler, &self.handler)) {
                all.remove(&self.window);
            }
        });
    }
}

// Use macOS virtual key codes for non-printing keys (Shift-Tab can be
// either a tab or a backtab), and the current layout for letters.
const ESCAPE: u16 = 53;

fn shortcut(code: u16, flags: Flags, letter: impl FnOnce() -> String) -> Option<Shortcut> {
    let modifiers = flags & (Flags::Control | Flags::Command | Flags::Option | Flags::Shift);
    if modifiers == Flags::Command {
        return match letter().to_ascii_lowercase().as_str() {
            "t" => Some(Shortcut::NewTab),
            "s" => Some(Shortcut::ToggleTabs),
            "k" => Some(Shortcut::CommandMenu),
            "o" => Some(Shortcut::OpenInMerlin),
            "[" => Some(Shortcut::Back),
            "]" => Some(Shortcut::Forward),
            "r" => Some(Shortcut::Reload),
            "q" => Some(Shortcut::Quit),
            _ => None,
        };
    }
    if modifiers.is_empty() && code == ESCAPE {
        return Some(Shortcut::Escape);
    }
    if modifiers - Flags::Shift != Flags::Control {
        return None;
    }
    let forward = !modifiers.contains(Flags::Shift);
    match code {
        48 => Some(Shortcut::Cycle { forward, letter: false }),
        ESCAPE => Some(Shortcut::Cancel),
        36 | 76 => Some(Shortcut::Commit),
        123 | 126 => Some(Shortcut::Move { forward: false }),
        124 | 125 => Some(Shortcut::Move { forward: true }),
        _ if letter().eq_ignore_ascii_case("t") => Some(Shortcut::Cycle { forward, letter: true }),
        _ => None,
    }
}

/// AppKit asks performKeyEquivalent: first for shortcuts, but can send a
/// Control key straight through sendEvent:. Handle either path exactly once.
fn route_shortcut(window: &AnyObject, event: &NSEvent, after_responder: bool) -> bool {
    let kind = event.r#type();
    if !matches!(kind, NSEventType::KeyDown | NSEventType::KeyUp | NSEventType::FlagsChanged) {
        return false;
    }
    let Some(handler) = SHORTCUTS.with_borrow(|all| all.get(&non_null(window)).cloned()) else { return false };
    let flags = event.modifierFlags();
    if kind == NSEventType::FlagsChanged {
        // Only a release of the last Control key (left or right) commits.
        if matches!(event.keyCode(), 59 | 62) && !flags.contains(Flags::Control) {
            (handler.dispatch)(Shortcut::ControlUp);
        }
        if !flags.contains(Flags::Command) && handler.pressed.borrow().values().any(|key| *key == Shortcut::Quit) {
            (handler.dispatch)(Shortcut::QuitUp);
        }
        return false; // The page and GPUI must see modifier changes too.
    }
    let code = event.keyCode();
    if kind == NSEventType::KeyUp {
        // AppKit keeps a key-up with ⌘ held to itself, and tells nobody
        // listening for it either. Chromium's application hands it on here.
        let previous = handler.pressed.borrow_mut().remove(&code);
        match previous {
            Some(Shortcut::Cycle { .. }) => (handler.dispatch)(Shortcut::TabUp),
            Some(Shortcut::Quit) => (handler.dispatch)(Shortcut::QuitUp),
            _ => false,
        };
        return previous.is_some();
    }
    if !after_responder {
        // Command key-ups may be handled by the system. Never let a
        // previous press swallow the release of a new, unrelated key.
        handler.pressed.borrow_mut().remove(&code);
    }
    let Some(command) = shortcut(code, flags, || event.charactersIgnoringModifiers().map(|s| s.to_string()).unwrap_or_default())
    else {
        return false;
    };
    // Web editors have first refusal on ⌘K. Chromium handles it when the
    // renderer declines. Shell fields have no such fallback.
    //
    // ⌘S is the window's, as ⌘T is: a page with a use for it, or too busy to
    // answer, would leave the tabs where they are. Only a page in Passthrough
    // hears it first (the handler declines it), and Chromium has the fallback.
    if after_responder != (command == Shortcut::CommandMenu) {
        return false;
    }
    // Held until another app has quit, ⌘Q comes on to this one: that never
    // means to quit it too.
    let suppress_repeat =
        event.isARepeat() && matches!(command, Shortcut::NewTab | Shortcut::ToggleTabs | Shortcut::CommandMenu | Shortcut::Quit);
    if !suppress_repeat && !(handler.dispatch)(command) {
        return false;
    }
    handler.pressed.borrow_mut().insert(code, command);
    true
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
        note_click(this, event_ptr.cast().as_ref());
        note_key(this, event_ptr.cast().as_ref());
        if route_shortcut(this, event_ptr.cast().as_ref(), false) {
            return;
        }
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
        let key = event_ptr.cast().as_ref();
        route_shortcut(this, key, false)
            || hosted::perform_key_equivalent(non_null(this), event_ptr, || {
                call_bool(hooked.perform_key_equivalent, this, sel, event)
            })
            || route_shortcut(this, key, true)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_uses_the_physical_key_but_letters_follow_the_layout() {
        let control = Flags::Control;
        assert_eq!(shortcut(48, control, || unreachable!()), Some(Shortcut::Cycle { forward: true, letter: false }));
        assert_eq!(
            shortcut(48, control | Flags::Shift, || unreachable!()),
            Some(Shortcut::Cycle { forward: false, letter: false })
        );
        assert_eq!(shortcut(2, Flags::Command, || "T".into()), Some(Shortcut::NewTab));
        assert_eq!(shortcut(1, Flags::Command, || "s".into()), Some(Shortcut::ToggleTabs));
        assert_eq!(shortcut(40, Flags::Command, || "k".into()), Some(Shortcut::CommandMenu));
        assert_eq!(shortcut(31, Flags::Command, || "o".into()), Some(Shortcut::OpenInMerlin));
        assert_eq!(shortcut(33, Flags::Command, || "[".into()), Some(Shortcut::Back));
        assert_eq!(shortcut(12, Flags::Command, || "q".into()), Some(Shortcut::Quit));
        assert_eq!(shortcut(12, Flags::Command | Flags::Control, || "q".into()), None, "that locks the screen");
        assert_eq!(shortcut(33, Flags::Command | Flags::Shift, || "[".into()), None, "that one is the last tab");
        assert_eq!(shortcut(17, control, || "t".into()), Some(Shortcut::Cycle { forward: true, letter: true }));
    }

    #[test]
    fn escape_ends_a_drag_or_with_control_the_switcher() {
        assert_eq!(shortcut(ESCAPE, Flags::empty(), || unreachable!()), Some(Shortcut::Escape));
        assert_eq!(shortcut(ESCAPE, Flags::Control, || unreachable!()), Some(Shortcut::Cancel));
    }

    #[test]
    fn ordinary_tab_and_other_shortcuts_pass_through() {
        for flags in [Flags::empty(), Flags::Shift, Flags::Control | Flags::Command, Flags::Control | Flags::Option] {
            assert_eq!(shortcut(48, flags, || "\t".into()), None);
        }
        assert_eq!(shortcut(17, Flags::Command | Flags::Shift, || "t".into()), None);
        assert_eq!(shortcut(17, Flags::Command, || "x".into()), None);
        assert_eq!(shortcut(ESCAPE, Flags::Command, || "\u{1b}".into()), None);
        assert_eq!(shortcut(ESCAPE, Flags::Shift, || "\u{1b}".into()), None);
    }
}

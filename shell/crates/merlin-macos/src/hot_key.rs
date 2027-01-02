//! One shortcut that reaches Merlin from any app (Carbon's hot keys, the
//! only ones macOS gives without asking to watch the keyboard), and hearing
//! the keys for it while a person chooses them.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags as Flags, NSEventType};
use objc2_foundation::NSString;

/// A key by its place on the keyboard, and what is held with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub code: u16,
    pub control: bool,
    pub option: bool,
    pub shift: bool,
    pub command: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct HotKeyId {
    signature: u32,
    id: u32,
}

#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}

type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetEventDispatcherTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: Handler,
        count: usize,
        types: *const EventType,
        data: *mut c_void,
        installed: *mut *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        code: u32,
        modifiers: u32,
        id: HotKeyId,
        target: *mut c_void,
        options: u32,
        key: *mut *mut c_void,
    ) -> i32;
    fn UnregisterEventHotKey(key: *mut c_void) -> i32;
    fn GetEventParameter(
        event: *mut c_void,
        name: u32,
        kind: u32,
        actual_kind: *mut u32,
        size: usize,
        actual_size: *mut usize,
        data: *mut c_void,
    ) -> i32;
}

const fn four(text: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*text)
}

const KEYBOARD: u32 = four(b"keyb");
const PRESSED: u32 = 5;
const DIRECT_OBJECT: u32 = four(b"----");
const HOT_KEY_ID: u32 = four(b"hkid");
const NOT_HANDLED: i32 = -9874;
/// Merlin's own, told from the ones Chromium registers for extensions.
const OURS: HotKeyId = HotKeyId { signature: four(b"MrlC"), id: 1 };

thread_local! {
    static KEY: Cell<*mut c_void> = const { Cell::new(std::ptr::null_mut()) };
    static ON_PRESS: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
    static INSTALLED: Cell<bool> = const { Cell::new(false) };
}

extern "C" fn pressed(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
    let mut id = HotKeyId::default();
    // SAFETY: Carbon passes a live event, whose direct object is copied into
    // `id`, which is as large as the size given.
    let status = unsafe {
        GetEventParameter(
            event,
            DIRECT_OBJECT,
            HOT_KEY_ID,
            std::ptr::null_mut(),
            size_of::<HotKeyId>(),
            std::ptr::null_mut(),
            (&raw mut id).cast(),
        )
    };
    if status != 0 || id != OURS {
        return NOT_HANDLED;
    }
    let act = ON_PRESS.with_borrow(Clone::clone);
    if let Some(act) = act
        && std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| act())).is_err()
    {
        log::error!("the shortcut's action panicked");
    }
    0
}

/// Calls `on_press`, on the main thread, each time `keys` are pressed in any
/// app, in place of any shortcut set before. False when macOS won't give
/// them, as when another app has them.
pub fn listen(keys: Keys, on_press: impl Fn() + 'static) -> bool {
    stop();
    let modifiers = [(keys.command, 0x100), (keys.shift, 0x200), (keys.option, 0x800), (keys.control, 0x1000)];
    let modifiers = modifiers.into_iter().filter(|(held, _)| *held).map(|(_, bit)| bit).sum();
    let mut key = std::ptr::null_mut();
    // SAFETY: The dispatcher's target lives as long as the process. The
    // handler matches Carbon's type, needs no data and is installed once;
    // `types` is read during the call and `key` is written by it.
    let status = unsafe {
        let target = GetEventDispatcherTarget();
        if !INSTALLED.replace(true) {
            let types = EventType { class: KEYBOARD, kind: PRESSED };
            InstallEventHandler(target, pressed, 1, &types, std::ptr::null_mut(), std::ptr::null_mut());
        }
        RegisterEventHotKey(u32::from(keys.code), modifiers, OURS, target, 0, &mut key)
    };
    if status != 0 || key.is_null() {
        log::warn!("macOS didn't give the shortcut: {status}");
        return false;
    }
    KEY.set(key);
    ON_PRESS.set(Some(Rc::new(on_press)));
    true
}

/// Gives the shortcut back.
pub fn stop() {
    let key = KEY.replace(std::ptr::null_mut());
    if !key.is_null() {
        // SAFETY: Registered by `listen` and not given back since.
        unsafe { UnregisterEventHotKey(key) };
    }
    ON_PRESS.set(None);
}

/// What is heard while a shortcut is chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Other keys are held now, and nothing is typed.
    Held(Keys),
    /// A key, and what it types on its own.
    Typed(Keys, String),
}

/// Hears each key pressed in Merlin until dropped, before anything else
/// does and in its place, and which are held.
pub struct Recorder {
    monitor: Retained<AnyObject>,
}

impl std::fmt::Debug for Recorder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recorder").finish_non_exhaustive()
    }
}

impl Recorder {
    pub fn new(heard: impl Fn(Heard) + 'static) -> Option<Self> {
        let heard = move |what| {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| heard(what))).is_err() {
                log::error!("the shortcut recorder panicked");
            }
        };
        let hear = RcBlock::new(move |passed: NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: AppKit passes a live event of a kind asked for below.
            let event = unsafe { passed.as_ref() };
            let flags = event.modifierFlags();
            let keys = Keys {
                code: event.keyCode(),
                control: flags.contains(Flags::Control),
                option: flags.contains(Flags::Option),
                shift: flags.contains(Flags::Shift),
                command: flags.contains(Flags::Command),
            };
            if event.r#type() == NSEventType::FlagsChanged {
                // Everything else that follows what is held has to know too.
                heard(Heard::Held(keys));
                return passed.as_ptr();
            }
            // A key that is held down was heard when it went down.
            if event.isARepeat() {
                return std::ptr::null_mut();
            }
            // SAFETY: Takes modifier flags and returns a string or nil.
            let typed: Option<Retained<NSString>> = unsafe { msg_send![event, charactersByApplyingModifiers: Flags::empty()] };
            heard(Heard::Typed(keys, typed.map(|typed| typed.to_string()).unwrap_or_default()));
            std::ptr::null_mut()
        });
        let kinds = NSEventMask::KeyDown | NSEventMask::FlagsChanged;
        // SAFETY: The block returns the event or null, as AppKit asks, and
        // AppKit keeps its own copy of it.
        let monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(kinds, &hear) }?;
        Some(Self { monitor })
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        // SAFETY: The monitor this added, removed once.
        unsafe { NSEvent::removeMonitor(&self.monitor) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_can_be_taken_and_given_back() {
        // Control-Option-Shift-Command-F20, which no keyboard here has.
        let keys = Keys { code: 90, control: true, option: true, shift: true, command: true };
        assert!(listen(keys, || {}));
        assert!(!KEY.get().is_null());
        // The same again takes the place of the first.
        assert!(listen(keys, || {}));
        stop();
        assert!(KEY.get().is_null());
        stop();
    }
}

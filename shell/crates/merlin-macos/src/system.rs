//! What the shell asks macOS: the accessibility display options the theme
//! follows (reduce motion, reduce transparency, increase contrast), and a
//! call back when they change; and the trackpad's haptic tick.

use std::cell::RefCell;
use std::sync::OnceLock;

use objc2::runtime::{AnyClass, AnyObject, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::NSString;

/// macOS's Accessibility › Display options that change how the shell draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DisplayOptions {
    pub reduce_motion: bool,
    pub reduce_transparency: bool,
    pub increase_contrast: bool,
}

fn workspace() -> *mut AnyObject {
    // SAFETY: `sharedWorkspace` takes no arguments and returns the
    // process's workspace, which lives as long as the process.
    unsafe { msg_send![class!(NSWorkspace), sharedWorkspace] }
}

/// The options as they are now.
pub fn display_options() -> DisplayOptions {
    let workspace = workspace();
    // SAFETY: Each is a BOOL property of NSWorkspace, read on its owner.
    unsafe {
        DisplayOptions {
            reduce_motion: msg_send![workspace, accessibilityDisplayShouldReduceMotion],
            reduce_transparency: msg_send![workspace, accessibilityDisplayShouldReduceTransparency],
            increase_contrast: msg_send![workspace, accessibilityDisplayShouldIncreaseContrast],
        }
    }
}

/// The names of the fonts on this Mac, in the system's order.
pub fn font_families() -> Vec<String> {
    // SAFETY: The shared font manager lives as long as the process, and its
    // families are an array of strings, read here on the main thread.
    unsafe {
        let manager: *mut AnyObject = msg_send![class!(NSFontManager), sharedFontManager];
        let families: objc2::rc::Retained<objc2_foundation::NSArray<NSString>> = msg_send![manager, availableFontFamilies];
        families.iter().map(|name| name.to_string()).filter(|name| !name.starts_with('.')).collect()
    }
}

/// The languages the person reads, their first one first, as System Settings
/// has them ("en-ZA").
pub fn preferred_languages() -> Vec<String> {
    // SAFETY: A class method that returns an array of strings, read here.
    unsafe {
        let languages: objc2::rc::Retained<objc2_foundation::NSArray<NSString>> = msg_send![class!(NSLocale), preferredLanguages];
        languages.iter().map(|language| language.to_string()).collect()
    }
}

type Listener = Box<dyn Fn(DisplayOptions)>;

thread_local! {
    static LISTENERS: RefCell<Vec<Listener>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn options_changed(_: &AnyObject, _: Sel, _: *mut AnyObject) {
    let options = display_options();
    LISTENERS.with_borrow(|listeners| {
        for listener in listeners {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| listener(options))).is_err() {
                log::error!("a display options listener panicked");
            }
        }
    });
}

fn observer_class() -> &'static AnyClass {
    static CLASS: OnceLock<&'static AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        let name = c"MerlinDisplayOptionsObserver";
        let Some(mut builder) = ClassBuilder::new(name, class!(NSObject)) else {
            return AnyClass::get(name).expect("MerlinDisplayOptionsObserver is registered");
        };
        // SAFETY: The function's signature matches `(void)changed:(id)note`.
        unsafe { builder.add_method(sel!(changed:), options_changed as extern "C" fn(_, _, _)) };
        builder.register()
    })
}

/// Calls `listener` on the main thread whenever the options change. Call
/// it on the main thread.
pub fn on_display_options_changed(listener: impl Fn(DisplayOptions) + 'static) {
    static OBSERVER: OnceLock<usize> = OnceLock::new();
    LISTENERS.with_borrow_mut(|listeners| listeners.push(Box::new(listener)));
    OBSERVER.get_or_init(|| {
        // SAFETY: Allocating and initialising an NSObject subclass, then
        // adding it as an observer of the workspace's own notification
        // centre with a selector it implements. The observer is never
        // released, so it outlives every notification.
        unsafe {
            let observer: *mut AnyObject = msg_send![observer_class(), new];
            let center: *mut AnyObject = msg_send![workspace(), notificationCenter];
            let name = NSString::from_str("NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification");
            let () = msg_send![
                center,
                addObserver: observer,
                selector: sel!(changed:),
                name: &*name,
                object: std::ptr::null_mut::<AnyObject>()
            ];
            observer as usize
        }
    });
}

/// A trackpad tick (`haptic` in `Native.tsx`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Haptic {
    Generic,
    /// Something snapped into place: a dragged tab reaching a slot.
    #[default]
    Alignment,
    /// A resize meeting its limit.
    Level,
}

/// Ticks the trackpad now; silent on a mouse.
pub fn haptic(kind: Haptic) {
    // NSHapticFeedbackPattern and NSHapticFeedbackPerformanceTimeNow.
    let pattern: isize = match kind {
        Haptic::Generic => 0,
        Haptic::Alignment => 1,
        Haptic::Level => 2,
    };
    // SAFETY: `defaultPerformer` returns the shared performer; its
    // `performFeedbackPattern:performanceTime:` takes two NSIntegers.
    unsafe {
        let performer: *mut AnyObject = msg_send![class!(NSHapticFeedbackManager), defaultPerformer];
        if !performer.is_null() {
            let () = msg_send![performer, performFeedbackPattern: pattern, performanceTime: 1isize];
        }
    }
}

/// macOS draws Liquid Glass (`LiquidGlass.available` in `ShellGlass.swift`):
/// macOS 26 and later, where `NSGlassEffectView` exists.
pub fn liquid_glass() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| AnyClass::get(c"NSGlassEffectView").is_some())
}

/// The release this app is (`MerlinVersion` in its Info.plist), or `None`
/// for a development build.
pub fn release_version() -> Option<String> {
    info_string("MerlinVersion")
}

/// The app's bundle ID, which a test copy or a development build changes.
pub fn bundle_id() -> Option<String> {
    info_string("CFBundleIdentifier")
}

/// The text Info.plist holds under `key`.
fn info_string(key: &str) -> Option<String> {
    let key = NSString::from_str(key);
    // SAFETY: `mainBundle` returns the process's bundle; reading an
    // Info.plist key returns an object or nil, which is checked to be a
    // string before it is read as one.
    unsafe {
        let bundle: *mut AnyObject = msg_send![class!(NSBundle), mainBundle];
        let value: *mut AnyObject = msg_send![bundle, objectForInfoDictionaryKey: &*key];
        let value = value.as_ref()?;
        let is_string: bool = msg_send![value, isKindOfClass: class!(NSString)];
        if !is_string {
            return None;
        }
        let value = &*(value as *const AnyObject).cast::<NSString>();
        Some(value.to_string()).filter(|v| !v.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_options_can_be_read() {
        // Whatever this Mac is set to, reading must not crash.
        let _ = display_options();
    }
}

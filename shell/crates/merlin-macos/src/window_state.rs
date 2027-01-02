//! A browser window's own facts and its traffic lights (`MerlinWindowState`
//! in `ShellSystem.swift`): whether it is in macOS full screen and in
//! front, which screen edges it meets, whether anything of it shows, and
//! how deep its title bar takes clicks. The traffic lights hide with the
//! tabs, as in Dia, and centre on the toolbar's line; the window takes the
//! front tab's title for the Window menu and Mission Control.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_app_kit::{NSEvent, NSEventMask};
use objc2_foundation::{NSPoint, NSRect, NSString};

use crate::root::HostWindow;

/// What the window says about itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowFacts {
    /// In macOS full screen (not a page's own fullscreen).
    pub full_screen: bool,
    /// The window is in front and Merlin is active.
    pub key: bool,
    /// Some of the window shows and the Mac isn't saving power.
    pub ambient_motion: bool,
    /// The window's left and top edges meet the screen's.
    pub left_edge: bool,
    pub top_edge: bool,
    /// The deepest centre that keeps a traffic light inside the title bar,
    /// where it still takes clicks.
    pub window_buttons_max_center: f64,
}

/// Where the traffic lights go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowButtons {
    pub shown: bool,
    /// Their middle, in points below the top of the content; `None` lets
    /// AppKit place them.
    pub center: Option<f64>,
    /// How far they are moved across: they ride in and out with the sidebar.
    pub shift: f64,
    /// The page covers the window from here on, across and down. They are
    /// drawn over all content, so each fades as the page would cover it.
    pub covered: (f64, f64),
    /// Across, they fade as one group rather than each in turn.
    pub together: bool,
}

impl Default for WindowButtons {
    fn default() -> Self {
        Self { shown: true, center: None, shift: 0.0, covered: (f64::INFINITY, f64::INFINITY), together: false }
    }
}

/// How much shows of something `size` long that starts at `start`, with
/// everything from `covered` on covered.
fn uncovered(start: f64, size: f64, covered: f64) -> f64 {
    ((covered - start) / size.max(1.0)).clamp(0.0, 1.0)
}

type Listener = Box<dyn Fn(WindowFacts)>;

struct Placed {
    button: usize,
    original: NSPoint,
    placed: NSPoint,
}

struct Watch {
    window: *mut AnyObject,
    listener: Listener,
    buttons: WindowButtons,
    title: Option<String>,
    last: Option<WindowFacts>,
    placed: HashMap<isize, Placed>,
    watched_buttons: HashMap<isize, usize>,
}

thread_local! {
    /// Each window's watch, by its observer's address.
    static WATCHES: RefCell<HashMap<usize, Rc<RefCell<Watch>>>> = RefCell::new(HashMap::new());
}

// NSWindowButton: close, miniaturize, zoom.
const BUTTONS: [isize; 3] = [0, 1, 2];
// NSWindowStyleMaskFullScreen.
const FULL_SCREEN: usize = 1 << 14;
// NSWindowOcclusionStateVisible.
const OCCLUSION_VISIBLE: usize = 1 << 1;

fn watch_of(observer: &AnyObject) -> Option<Rc<RefCell<Watch>>> {
    let key = observer as *const AnyObject as usize;
    WATCHES.with_borrow(|watches| watches.get(&key).cloned())
}

extern "C" fn changed(observer: &AnyObject, _: Sel, note: *mut AnyObject) {
    let Some(watch) = watch_of(observer) else { return };
    // SAFETY: `note` is the NSNotification AppKit delivered; `name` is its
    // NSString name.
    let name = unsafe {
        let name: *mut NSString = msg_send![note, name];
        name.as_ref().map(ToString::to_string).unwrap_or_default()
    };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if name == "NSWindowWillEnterFullScreenNotification" {
            apply_buttons(&watch, true);
        } else if name == "NSViewFrameDidChangeNotification" {
            // AppKit retiles the title bar as a group; place them again once it has.
            // SAFETY: Schedules `retile` on this observer for the next turn
            // of the run loop; the observer lives until its watch is dropped,
            // which cancels pending requests first.
            unsafe {
                let () = msg_send![observer, performSelector: sel!(retile:), withObject: std::ptr::null_mut::<AnyObject>(), afterDelay: 0.0f64];
            }
        } else {
            apply_buttons(&watch, false);
            report(&watch);
        }
    }));
    if result.is_err() {
        log::error!("the window watch panicked handling {name}");
    }
}

extern "C" fn retile(observer: &AnyObject, _: Sel, _: *mut AnyObject) {
    if let Some(watch) = watch_of(observer) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| apply_buttons(&watch, false)));
    }
}

fn observer_class() -> &'static AnyClass {
    static CLASS: OnceLock<&'static AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        let name = c"MerlinWindowWatch";
        let Some(mut builder) = ClassBuilder::new(name, class!(NSObject)) else {
            return AnyClass::get(name).expect("MerlinWindowWatch is registered");
        };
        // SAFETY: Both functions match `(void)name:(id)argument`.
        unsafe {
            builder.add_method(sel!(changed:), changed as extern "C" fn(_, _, _));
            builder.add_method(sel!(retile:), retile as extern "C" fn(_, _, _));
        }
        builder.register()
    })
}

fn notification_center() -> *mut AnyObject {
    // SAFETY: `defaultCenter` returns the process's notification centre.
    unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] }
}

fn observe(observer: *mut AnyObject, name: &str, object: *mut AnyObject) {
    let name = NSString::from_str(name);
    // SAFETY: `observer` implements `changed:`, and is removed from the
    // centre before it is released.
    unsafe {
        let () = msg_send![notification_center(), addObserver: observer, selector: sel!(changed:), name: &*name, object: object];
    }
}

/// Watches a browser window until dropped.
#[derive(Debug)]
pub struct WindowWatch {
    observer: *mut AnyObject,
}

impl std::fmt::Debug for Watch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Watch").field("buttons", &self.buttons).finish_non_exhaustive()
    }
}

impl WindowWatch {
    /// Watches `window`, calling `listener` with its facts now and whenever
    /// they change. Call on the main thread.
    pub fn new(window: HostWindow, listener: impl Fn(WindowFacts) + 'static) -> Self {
        let window = window.as_non_null().as_ptr().cast::<AnyObject>();
        // SAFETY: `window` is a live NSWindow; it is retained here and
        // released when the watch drops, so it outlives every use below.
        // The observer is a fresh instance of a class with `changed:`.
        let observer: *mut AnyObject = unsafe {
            let _: *mut AnyObject = msg_send![window, retain];
            msg_send![observer_class(), new]
        };
        let watch = Rc::new(RefCell::new(Watch {
            window,
            listener: Box::new(listener),
            buttons: WindowButtons::default(),
            title: None,
            last: None,
            placed: HashMap::new(),
            watched_buttons: HashMap::new(),
        }));
        WATCHES.with_borrow_mut(|watches| watches.insert(observer as usize, watch.clone()));
        hear_presses();
        for name in [
            "NSWindowWillEnterFullScreenNotification",
            "NSWindowDidEnterFullScreenNotification",
            "NSWindowDidExitFullScreenNotification",
            "NSWindowDidBecomeKeyNotification",
            "NSWindowDidResignKeyNotification",
            "NSWindowDidMoveNotification",
            "NSWindowDidResizeNotification",
            "NSWindowDidChangeScreenNotification",
            "NSWindowDidChangeOcclusionStateNotification",
        ] {
            observe(observer, name, window);
        }
        for name in [
            "NSApplicationDidBecomeActiveNotification",
            "NSApplicationDidResignActiveNotification",
            "NSProcessInfoPowerStateDidChangeNotification",
        ] {
            observe(observer, name, std::ptr::null_mut());
        }
        apply_buttons(&watch, false);
        report(&watch);
        Self { observer }
    }

    /// Shows, hides and places the traffic lights. They never hide or move
    /// in macOS full screen, where they live in the menu bar's drop-down
    /// title bar.
    pub fn set_buttons(&self, buttons: WindowButtons) {
        let Some(watch) = self.watch() else { return };
        if std::mem::replace(&mut watch.borrow_mut().buttons, buttons) == buttons {
            return;
        }
        apply_buttons(&watch, false);
    }

    /// Names the window after its front tab. Chromium names every window
    /// "Merlin" whenever a tab changes, so this is called again each time.
    pub fn set_title(&self, title: Option<&str>) {
        let Some(watch) = self.watch() else { return };
        let window = {
            let mut state = watch.borrow_mut();
            state.title = title.map(str::to_owned);
            state.window
        };
        let Some(title) = title.filter(|t| !t.is_empty()) else { return };
        // SAFETY: `window` is the retained NSWindow; `title` and
        // `setTitle:` take and return NSStrings.
        unsafe {
            let current: *mut NSString = msg_send![window, title];
            if current.as_ref().is_some_and(|c| c.to_string() == title) {
                return;
            }
            let title = NSString::from_str(title);
            let () = msg_send![window, setTitle: &*title];
        }
    }

    /// The window's facts now.
    pub fn facts(&self) -> WindowFacts {
        let window = self.watch().map_or(std::ptr::null_mut(), |watch| watch.borrow().window);
        if window.is_null() {
            return WindowFacts::default();
        }
        facts(window)
    }

    fn watch(&self) -> Option<Rc<RefCell<Watch>>> {
        WATCHES.with_borrow(|watches| watches.get(&(self.observer as usize)).cloned())
    }
}

impl Drop for WindowWatch {
    fn drop(&mut self) {
        let watch = WATCHES.with_borrow_mut(|watches| watches.remove(&(self.observer as usize)));
        // SAFETY: The observer stops hearing notifications and pending
        // `retile:` requests before it is released; the window, retained
        // in `new`, is released once.
        unsafe {
            let () = msg_send![notification_center(), removeObserver: self.observer];
            let () = msg_send![class!(NSObject), cancelPreviousPerformRequestsWithTarget: self.observer];
            let () = msg_send![self.observer, release];
            if let Some(watch) = watch {
                let window = watch.borrow().window;
                let () = msg_send![window, release];
            }
        }
    }
}

thread_local! {
    /// Where on the screen the pointer was last pressed in one of Merlin's
    /// windows, and when.
    static PRESSED: Cell<Option<(NSPoint, Instant)>> = const { Cell::new(None) };
    static HEARS: OnceCell<Option<Retained<AnyObject>>> = const { OnceCell::new() };
}

/// Remembers every press from now on, in a page as anywhere else. They go on
/// to where they were going.
fn hear_presses() {
    HEARS.with(|hears| {
        hears.get_or_init(|| {
            let hear = RcBlock::new(|event: NonNull<NSEvent>| -> *mut NSEvent {
                // SAFETY: The class method reads the pointer's place on the screen.
                let at: NSPoint = unsafe { msg_send![class!(NSEvent), mouseLocation] };
                PRESSED.set(Some((at, Instant::now())));
                event.as_ptr()
            });
            let presses = NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;
            // SAFETY: The block returns the event it was given, as AppKit
            // asks, and AppKit keeps its own copy of it.
            unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(presses, &hear) }
        });
    });
}

/// Hears the pointer move over `window`, until it is dropped.
pub struct PointerWatch {
    monitor: Retained<AnyObject>,
}

impl std::fmt::Debug for PointerWatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PointerWatch").finish_non_exhaustive()
    }
}

impl PointerWatch {
    /// `moved` gets its place as [`pointer`] gives it, while AppKit hands the
    /// move on to the page or whatever it is over, outside GPUI.
    pub fn new(window: HostWindow, moved: impl Fn((f64, f64)) + 'static) -> Option<Self> {
        let hear = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            if let Some(at) = pointer(window)
                && std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| moved(at))).is_err()
            {
                log::error!("following the pointer panicked");
            }
            event.as_ptr()
        });
        let moves = NSEventMask::MouseMoved | NSEventMask::LeftMouseDragged;
        // SAFETY: The block returns the event it was given, as AppKit asks,
        // and AppKit keeps its own copy of it.
        let monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(moves, &hear) }?;
        Some(Self { monitor })
    }
}

impl Drop for PointerWatch {
    fn drop(&mut self) {
        // SAFETY: The monitor this added, removed once.
        unsafe { NSEvent::removeMonitor(&self.monitor) };
    }
}

/// Where in `window` the pointer was last pressed, in points from the top left
/// of its content, and how long ago. `None` if that was outside it.
pub fn pressed(window: HostWindow) -> Option<((f64, f64), Duration)> {
    let (at, when) = PRESSED.get()?;
    let (place, size) = within(window.as_non_null().as_ptr().cast(), at)?;
    let inside = (0.0..=size.0).contains(&place.0) && (0.0..=size.1).contains(&place.1);
    inside.then(|| (place, when.elapsed()))
}

/// Whether a watch still holds `window`. A timer can outlive its window, and
/// the address it kept then points at nothing.
pub(crate) fn watched(window: *mut AnyObject) -> bool {
    WATCHES.with_borrow(|watches| watches.values().any(|watch| watch.try_borrow().is_ok_and(|watch| watch.window == window)))
}

/// Where the pointer is, in points from the top left of `window`'s content,
/// whether or not it is over the window. `None` once the window has closed.
pub fn pointer(window: HostWindow) -> Option<(f64, f64)> {
    // SAFETY: The class method reads the pointer's place on the screen.
    let screen: NSPoint = unsafe { msg_send![class!(NSEvent), mouseLocation] };
    Some(within(window.as_non_null().as_ptr().cast(), screen)?.0)
}

/// A place on the `screen` in points from the top left of `window`'s content,
/// and how large that is.
fn within(window: *mut AnyObject, screen: NSPoint) -> Option<((f64, f64), (f64, f64))> {
    if !watched(window) {
        return None;
    }
    // SAFETY: An NSWindow its watch retains, asked on the main thread.
    unsafe {
        let at: NSPoint = msg_send![window, convertPointFromScreen: screen];
        let content: *mut AnyObject = msg_send![window, contentView];
        let frame: NSRect = if content.is_null() { msg_send![window, frame] } else { msg_send![content, frame] };
        Some(((at.x, frame.size.height - at.y), (frame.size.width, frame.size.height)))
    }
}

/// The window's facts now.
fn facts(window: *mut AnyObject) -> WindowFacts {
    // SAFETY: `window` is a retained NSWindow; each message reads a
    // property of it, its screen, the app or the process.
    unsafe {
        let style: usize = msg_send![window, styleMask];
        let is_key: bool = msg_send![window, isKeyWindow];
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let active: bool = msg_send![app, isActive];
        let occlusion: usize = msg_send![window, occlusionState];
        let info: *mut AnyObject = msg_send![class!(NSProcessInfo), processInfo];
        let low_power: bool = msg_send![info, isLowPowerModeEnabled];
        let mut screen: *mut AnyObject = msg_send![window, screen];
        if screen.is_null() {
            screen = msg_send![class!(NSScreen), mainScreen];
        }
        let visible: NSRect = if screen.is_null() { NSRect::ZERO } else { msg_send![screen, visibleFrame] };
        let frame: NSRect = msg_send![window, frame];
        let slack = 2.0;
        WindowFacts {
            full_screen: style & FULL_SCREEN != 0,
            key: is_key && active,
            ambient_motion: occlusion & OCCLUSION_VISIBLE != 0 && !low_power,
            left_edge: frame.origin.x <= visible.origin.x + slack,
            top_edge: frame.origin.y + frame.size.height >= visible.origin.y + visible.size.height - slack,
            window_buttons_max_center: buttons_max_center(window),
        }
    }
}

/// A button can draw past the title bar, but it stops taking clicks there.
fn buttons_max_center(window: *mut AnyObject) -> f64 {
    // SAFETY: `window` is a retained NSWindow; its content view, close
    // button and the button's superview are views of it, read in place.
    unsafe {
        let content: *mut AnyObject = msg_send![window, contentView];
        let button: *mut AnyObject = msg_send![window, standardWindowButton: 0isize];
        if content.is_null() || button.is_null() {
            return 0.0;
        }
        let titlebar: *mut AnyObject = msg_send![button, superview];
        if titlebar.is_null() {
            return 0.0;
        }
        let bounds: NSRect = msg_send![titlebar, bounds];
        let region: NSRect = msg_send![titlebar, convertRect: bounds, toView: content];
        let content_bounds: NSRect = msg_send![content, bounds];
        let flipped: bool = msg_send![content, isFlipped];
        let bottom = if flipped {
            region.origin.y + region.size.height - content_bounds.origin.y
        } else {
            content_bounds.origin.y + content_bounds.size.height - region.origin.y
        };
        let button_frame: NSRect = msg_send![button, frame];
        (bottom - button_frame.size.height / 2.0).floor().max(0.0)
    }
}

fn report(watch: &Rc<RefCell<Watch>>) {
    let window = watch.borrow().window;
    let facts = facts(window);
    if watch.borrow().last == Some(facts) {
        return;
    }
    watch.borrow_mut().last = Some(facts);
    (watch.borrow().listener)(facts);
}

fn apply_buttons(watch: &Rc<RefCell<Watch>>, restore: bool) {
    let mut state = watch.borrow_mut();
    let window = state.window;
    let observer = WATCHES.with_borrow(|watches| watches.iter().find(|(_, w)| Rc::ptr_eq(w, watch)).map(|(key, _)| *key));
    // SAFETY: `window` is a retained NSWindow; its buttons, their
    // superviews and its content view are read and moved in place on the
    // main thread, as AppKit allows.
    unsafe {
        let content: *mut AnyObject = msg_send![window, contentView];
        if content.is_null() {
            return;
        }
        let style: usize = msg_send![window, styleMask];
        let full_screen = style & FULL_SCREEN != 0;
        let wanted = state.buttons;
        let hide = !wanted.shown && !full_screen;
        // From the first one's near side to the last one's far side.
        let mut group: Option<(f64, f64)> = None;
        if wanted.together {
            for kind in BUTTONS {
                let button: *mut AnyObject = msg_send![window, standardWindowButton: kind];
                if button.is_null() {
                    continue;
                }
                let bounds: NSRect = msg_send![button, bounds];
                let at: NSRect = msg_send![button, convertRect: bounds, toView: content];
                let (near, far) = (at.origin.x, at.origin.x + at.size.width);
                group = Some(group.map_or((near, far), |(start, end)| (start.min(near), end.max(far))));
            }
        }
        for kind in BUTTONS {
            let button: *mut AnyObject = msg_send![window, standardWindowButton: kind];
            if button.is_null() {
                continue;
            }
            let parent: *mut AnyObject = msg_send![button, superview];
            if parent.is_null() {
                continue;
            }
            let hidden: bool = msg_send![button, isHidden];
            if hidden != hide {
                let () = msg_send![button, setHidden: hide];
            }
            let frame: NSRect = msg_send![button, frame];
            let current = frame.origin;
            let original = match state.placed.get(&kind) {
                Some(placed) if placed.button == button as usize && placed.placed == current => placed.original,
                _ => current,
            };
            let set_alpha = |alpha: f64| {
                let now: f64 = msg_send![button, alphaValue];
                if now != alpha {
                    let () = msg_send![button, setAlphaValue: alpha];
                }
            };
            let Some(middle) = wanted.center.filter(|_| !(full_screen || restore || hide)) else {
                state.placed.remove(&kind);
                set_alpha(1.0);
                if original != current {
                    let () = msg_send![button, setFrameOrigin: original];
                }
                continue;
            };
            if let Some(observer) = observer
                && state.watched_buttons.get(&kind) != Some(&(button as usize))
            {
                let () = msg_send![button, setPostsFrameChangedNotifications: true];
                observe(observer as *mut AnyObject, "NSViewFrameDidChangeNotification", button);
                state.watched_buttons.insert(kind, button as usize);
            }
            let bounds: NSRect = msg_send![content, bounds];
            let flipped: bool = msg_send![content, isFlipped];
            let y = if flipped { bounds.origin.y + middle } else { bounds.origin.y + bounds.size.height - middle };
            let center: NSPoint = msg_send![parent, convertPoint: NSPoint::new(0.0, y), fromView: content];
            let origin = NSPoint::new(original.x + wanted.shift, center.y - frame.size.height / 2.0);
            state.placed.insert(kind, Placed { button: button as usize, original, placed: origin });
            if current != origin {
                let () = msg_send![button, setFrameOrigin: origin];
            }
            let left: NSPoint = msg_send![parent, convertPoint: origin, toView: content];
            let (start, size) = group.map_or((left.x, frame.size.width), |(start, end)| (start, end - start));
            let across = uncovered(start - bounds.origin.x, size, wanted.covered.0);
            let down = uncovered(middle - frame.size.height / 2.0, frame.size.height, wanted.covered.1);
            set_alpha(across.min(down));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_fades_as_the_page_covers_it() {
        assert_eq!(uncovered(20.0, 14.0, f64::INFINITY), 1.0);
        assert_eq!(uncovered(20.0, 14.0, 34.0), 1.0);
        assert_eq!(uncovered(20.0, 14.0, 27.0), 0.5);
        assert_eq!(uncovered(20.0, 14.0, 20.0), 0.0);
        assert_eq!(uncovered(20.0, 14.0, 8.0), 0.0);
    }

    #[test]
    fn a_window_is_only_asked_about_while_a_watch_holds_it() {
        // Never sent a message: only its address is compared.
        let window = std::ptr::dangling_mut::<u64>().cast::<AnyObject>();
        assert!(!watched(window));
        let watch = Rc::new(RefCell::new(Watch {
            window,
            listener: Box::new(|_| {}),
            buttons: WindowButtons::default(),
            title: None,
            last: None,
            placed: HashMap::new(),
            watched_buttons: HashMap::new(),
        }));
        WATCHES.with_borrow_mut(|watches| watches.insert(1, watch));
        assert!(watched(window));
        WATCHES.with_borrow_mut(|watches| watches.remove(&1));
        assert!(!watched(window), "the window closed");
    }
}

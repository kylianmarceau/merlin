//! What happens when the interface panics (plan D6). Pages are never
//! touched: Chromium owns them, and every window's interface can be rebuilt
//! from its latest snapshot.
//!
//! - A panic while a window draws shows that window's error boundary
//!   (`InterfaceBoundary.tsx`), whose Reload Interface rebuilds it.
//! - A panic elsewhere (input, a deferred task, an engine event) rebuilds
//!   every window, as the React host reloaded its bridge, at most three
//!   times a minute; past that every window shows its boundary.
//! - FFI entries catch their own panics (`merlin-abi`, `merlin-macos`).

use std::cell::RefCell;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::App;
use merlin_state::recovery::Recoveries;

use crate::gpui_app::{self, Windows};

thread_local! {
    static RECOVERIES: RefCell<Recoveries> = RefCell::new(Recoveries::default());
    static LAST_LOCATION: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Remembers where each panic happened, for the diagnostics, then reports
/// it as Rust does.
pub fn install_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info.location().map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()));
        // `try_with`: a panic while the thread's storage is torn down.
        let _ = LAST_LOCATION.try_with(|last| {
            if let Ok(mut last) = last.try_borrow_mut() {
                *last = location;
            }
        });
        previous(info);
    }));
}

/// Where the last panic happened.
pub fn last_location() -> Option<String> {
    LAST_LOCATION.with_borrow(Clone::clone)
}

/// A panic outside drawing: rebuild every window, or past the limit show
/// every window's boundary.
pub fn failed_outside_drawing(message: String) {
    log::error!("Merlin's interface failed outside drawing: {message}");
    let rebuild = RECOVERIES.with_borrow_mut(|recoveries| recoveries.allow(now_ms()));
    let location = last_location();
    if !gpui_app::booted() {
        return;
    }
    gpui_app::later(move |cx| {
        if rebuild {
            rebuild_every_window(cx);
        } else {
            for_each_window(cx, |view, window, cx| view.fail(message.clone(), location.clone(), window, cx));
        }
    });
}

/// Rebuilds every window's interface from its latest snapshot (the ABI's
/// `reload`, and the recovery above).
pub fn rebuild_every_window(cx: &mut App) {
    for_each_window(cx, |view, window, cx| view.rebuild(window, cx));
}

fn for_each_window(
    cx: &mut App,
    each: impl Fn(
        &mut crate::browser_window::BrowserWindow,
        &mut gpui::Window,
        &mut gpui::Context<crate::browser_window::BrowserWindow>,
    ),
) {
    let windows: Vec<_> = cx.global::<Windows>().0.values().cloned().collect();
    for (handle, view) in windows {
        if let Some(view) = view.upgrade() {
            let _ = handle.update(cx, |_, window, cx| view.update(cx, |view, cx| each(view, window, cx)));
        }
    }
}

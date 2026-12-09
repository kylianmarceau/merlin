//! Safe calls into Chromium's `MerlinEngineAPI`.
//!
//! Every call runs on Chromium's UI thread, which is the thread GPUI runs on,
//! so nothing here is `Send`. The engine owns browser state; these functions
//! only pass JSON and views across.

use std::cell::Cell;
use std::ffi::{CStr, CString, c_char, c_void};
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;

use crate::ffi::MerlinEngineApi;
use crate::view::RawView;

thread_local! {
    static ENGINE: Cell<Option<&'static MerlinEngineApi>> = const { Cell::new(None) };
}

/// Makes `api` the engine every [`Engine`] calls. Done once, at startup.
pub(crate) fn install(api: &'static MerlinEngineApi) {
    ENGINE.with(|engine| engine.set(Some(api)));
}

/// The engine, on Chromium's UI thread. `None` before startup, and in tests.
pub fn engine() -> Option<Engine> {
    ENGINE.with(Cell::get).map(|api| Engine {
        api,
        _main_thread: PhantomData,
    })
}

/// Chromium's engine interface. Copy it freely; it only works on the UI thread.
#[derive(Clone, Copy, Debug)]
pub struct Engine {
    api: &'static MerlinEngineApi,
    _main_thread: PhantomData<*const ()>,
}

/// Text that holds a NUL can't cross the C interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NulInArgument;

impl std::fmt::Display for NulInArgument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("an argument for the engine contains a NUL character")
    }
}

impl std::error::Error for NulInArgument {}

fn c_string(text: &str) -> Result<CString, NulInArgument> {
    CString::new(text).map_err(|_| NulInArgument)
}

impl Engine {
    /// `call(window, method, json)`: the engine's JSON answer.
    pub fn call(&self, window: &str, method: &str, json: &str) -> Result<String, NulInArgument> {
        let (window, method, json) = (c_string(window)?, c_string(method)?, c_string(json)?);
        // SAFETY: The three arguments are valid NUL-terminated strings that live
        // for the call, which happens on the UI thread (`Engine` is not `Send`).
        let answer = unsafe { (self.api.call)(window.as_ptr(), method.as_ptr(), json.as_ptr()) };
        if answer.is_null() {
            return Ok(String::new());
        }
        // SAFETY: The engine returns a NUL-terminated string it allocated, which
        // stays valid until it is given back through `release_string`, below.
        let text = unsafe { CStr::from_ptr(answer) }.to_string_lossy().into_owned();
        // SAFETY: `answer` came from `call` and is released exactly once.
        unsafe { (self.api.release_string)(answer) };
        Ok(text)
    }

    /// Calls `on_event` with each event's JSON until the subscription is dropped.
    pub fn subscribe(&self, on_event: impl FnMut(&str) + 'static) -> Subscription {
        let callback: Box<EventSink> = Box::new(EventSink(Box::new(on_event)));
        let context = Box::into_raw(callback);
        // SAFETY: `deliver` matches `MerlinEventCallback`, and `context` stays
        // valid until `unsubscribe`, which `Subscription::drop` calls before
        // freeing it.
        let id = unsafe { (self.api.subscribe)(deliver, context.cast()) };
        Subscription {
            engine: *self,
            id,
            context,
        }
    }

    /// Puts `tab`'s page view inside `parent`, which must be in the window.
    /// Returns the page's view, or `None` when the engine refuses.
    pub fn attach_page(&self, window: &str, tab: &str, parent: RawView) -> Option<RawView> {
        let (window, tab) = (c_string(window).ok()?, c_string(tab).ok()?);
        // SAFETY: The strings are valid for the call and `parent` is a live
        // `NSView` (the `RawView` contract).
        let page =
            unsafe { (self.api.attach_page)(window.as_ptr(), tab.as_ptr(), parent.as_ptr()) };
        NonNull::new(page).map(RawView::from_non_null)
    }

    /// Takes `tab`'s page view out of `parent`, if it is there.
    pub fn detach_page(&self, window: &str, tab: &str, parent: RawView) {
        let (Ok(window), Ok(tab)) = (c_string(window), c_string(tab)) else {
            return;
        };
        // SAFETY: As in `attach_page`.
        unsafe { (self.api.detach_page)(window.as_ptr(), tab.as_ptr(), parent.as_ptr()) };
    }
}

struct EventSink(Box<dyn FnMut(&str)>);

unsafe extern "C" fn deliver(json: *const c_char, context: *mut c_void) {
    if json.is_null() || context.is_null() {
        return;
    }
    // SAFETY: The engine passes a NUL-terminated string valid for this call.
    let json = unsafe { CStr::from_ptr(json) }.to_string_lossy();
    // SAFETY: `context` is the `EventSink` `subscribe` leaked, alive until the
    // subscription is dropped, and the engine calls back on the UI thread only.
    let sink = unsafe { &mut *context.cast::<EventSink>() };
    // No panic crosses into C (plan, rule 6).
    if catch_unwind(AssertUnwindSafe(|| (sink.0)(&json))).is_err() {
        log::error!("an engine event handler panicked; the event was dropped");
    }
}

/// An engine subscription; dropping it unsubscribes.
#[derive(Debug)]
pub struct Subscription {
    engine: Engine,
    id: u64,
    context: *mut EventSink,
}

impl std::fmt::Debug for EventSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EventSink")
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        // SAFETY: `id` came from `subscribe` and is unsubscribed once.
        unsafe { (self.engine.api.unsubscribe)(self.id) };
        // SAFETY: The engine no longer calls back with `context` after
        // `unsubscribe` returns, so this is the last use of the box.
        drop(unsafe { Box::from_raw(self.context) });
    }
}

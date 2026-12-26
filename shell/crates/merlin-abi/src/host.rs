//! `MerlinShellGetAPI`: the interface Chromium finds in this executable.
//!
//! Chromium calls it on its UI thread for every browser window. The calls
//! go to the [`ShellHost`] the executable installed at startup. A panic in
//! the host is caught here and never unwinds into Chromium (plan, rule 6).

use std::cell::OnceCell;
use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::{self, NonNull};

use crate::ffi::{MerlinShellApi, RouteLinkDone, WebKitDataDone};
use crate::view::RawView;

/// What the executable does for Chromium. Every method runs on the UI thread.
pub trait ShellHost {
    /// A new interface for the browser window `window_id`: a retained view
    /// that fills the window. Chromium releases it with `release_root`.
    fn create_root(&self, window_id: &str) -> Option<OwnedRoot>;
    /// The window is closing: take its interface down.
    fn release_root(&self, root: OwnedRoot);
    /// `ChromeMain` has returned.
    fn shutdown(&self);
    /// Chromium is about to ask for windows: start early if worthwhile.
    fn prewarm(&self);
    /// Remove WebKit pages' data (`MerlinShellAPI.h` describes `json`).
    fn clear_webkit_data(&self, json: &str, done: WebKitDataReply);
    /// Rebuild every window's interface from the browser's state.
    fn reload(&self, reason: &str);
    /// Where a link opens (`MerlinShellAPI.h` describes both).
    fn route_link(&self, json: &str) -> String;
}

/// A root view with the +1 retain Chromium takes over.
#[derive(Debug)]
pub struct OwnedRoot(RawView);

impl OwnedRoot {
    /// # Safety
    ///
    /// `view` must be an `NSView` with a retain this value now owns.
    pub unsafe fn from_retained(view: RawView) -> Self {
        Self(view)
    }

    /// The view, without giving up the retain.
    pub fn view(&self) -> RawView {
        self.0
    }

    /// Gives up the retain: the caller releases it.
    pub fn into_retained(self) -> RawView {
        self.0
    }
}

/// The answer `clear_webkit_data` owes Chromium, given exactly once.
#[derive(Debug)]
pub struct WebKitDataReply {
    done: WebKitDataDone,
    context: *mut c_void,
}

impl WebKitDataReply {
    /// Reports success (`None`) or an error.
    pub fn finish(self, error: Option<&str>) {
        let error = error.map(|error| CString::new(error.replace('\0', " ")).unwrap_or_default());
        let pointer = error.as_ref().map_or(ptr::null(), |error| error.as_ptr());
        // SAFETY: `done` and `context` are what Chromium passed, the error is a
        // valid C string for the call, and `self` is consumed, so it runs once.
        unsafe { (self.done)(pointer, self.context) };
    }
}

thread_local! {
    static HOST: OnceCell<Box<dyn ShellHost>> = const { OnceCell::new() };
}

/// Installs the executable's host. Done once, before `ChromeMain`.
pub(crate) fn install(host: Box<dyn ShellHost>) {
    HOST.with(|slot| {
        if slot.set(host).is_err() {
            log::error!("the shell host was installed twice; keeping the first");
        }
    });
}

/// Runs `body` with the host, containing any panic. `fallback` is returned
/// when there is no host or it panicked.
fn with_host<R>(what: &str, fallback: R, body: impl FnOnce(&dyn ShellHost) -> R) -> R {
    let result = catch_unwind(AssertUnwindSafe(|| HOST.with(|slot| slot.get().map(|host| body(host.as_ref())))));
    match result {
        Ok(Some(value)) => value,
        Ok(None) => {
            log::error!("Chromium called {what} before the shell host was installed");
            fallback
        }
        Err(_) => {
            log::error!("the shell host panicked in {what}");
            fallback
        }
    }
}

/// Reads a C string from Chromium, or `None` for null or invalid UTF-8.
///
/// # Safety
///
/// `text` must be null or a NUL-terminated string valid for `'a`.
unsafe fn text<'a>(text: *const c_char) -> Option<&'a str> {
    if text.is_null() {
        return None;
    }
    // SAFETY: The caller promises a valid NUL-terminated string.
    unsafe { CStr::from_ptr(text) }.to_str().ok()
}

extern "C" fn create_root(window_id: *const c_char) -> *mut c_void {
    // SAFETY: Chromium passes a NUL-terminated window ID, valid for the call.
    let Some(window_id) = (unsafe { text(window_id) }).filter(|id| !id.is_empty()) else {
        return ptr::null_mut();
    };
    with_host("create_root", ptr::null_mut(), |host| {
        host.create_root(window_id).map_or(ptr::null_mut(), |root| root.into_retained().as_ptr())
    })
}

extern "C" fn release_root(root: *mut c_void) {
    let Some(root) = NonNull::new(root) else {
        return;
    };
    // SAFETY: Chromium gives back the retained view `create_root` returned.
    let root = unsafe { OwnedRoot::from_retained(RawView::new(root)) };
    with_host("release_root", (), |host| host.release_root(root));
}

extern "C" fn shutdown() {
    with_host("shutdown", (), |host| host.shutdown());
}

extern "C" fn prewarm() {
    with_host("prewarm", (), |host| host.prewarm());
}

extern "C" fn clear_webkit_data(json: *const c_char, done: Option<WebKitDataDone>, context: *mut c_void) {
    let Some(done) = done else {
        return;
    };
    let reply = WebKitDataReply { done, context };
    // SAFETY: Chromium passes null or a NUL-terminated string valid for the call.
    let Some(json) = (unsafe { text(json) }) else {
        reply.finish(Some("Invalid request"));
        return;
    };
    let reply = std::cell::Cell::new(Some(reply));
    with_host("clear_webkit_data", (), |host| {
        if let Some(reply) = reply.take() {
            host.clear_webkit_data(json, reply);
        }
    });
    // A host that panicked before taking the reply still answers.
    if let Some(reply) = reply.take() {
        reply.finish(Some("Merlin's interface failed"));
    }
}

extern "C" fn reload(reason: *const c_char) {
    // SAFETY: Chromium passes null or a NUL-terminated string valid for the call.
    let reason = unsafe { text(reason) }.filter(|reason| !reason.is_empty()).unwrap_or("requested by the browser");
    with_host("reload", (), |host| host.reload(reason));
}

extern "C" fn route_link(json: *const c_char, done: Option<RouteLinkDone>, context: *mut c_void) {
    let Some(done) = done else {
        return;
    };
    // SAFETY: Chromium passes null or a NUL-terminated string valid for the call.
    let answer = unsafe { text(json) }.map(|json| with_host("route_link", String::new(), |host| host.route_link(json)));
    // Without an answer the link opens as links do.
    let answer = answer.filter(|answer| !answer.is_empty()).unwrap_or_else(|| "{}".to_owned());
    let answer = CString::new(answer).unwrap_or_default();
    // SAFETY: `done` and `context` are what Chromium passed, and the answer is
    // a valid C string for the call.
    unsafe { done(answer.as_ptr(), context) };
}

static API: MerlinShellApi = MerlinShellApi {
    abi_version: 1,
    struct_size: size_of::<MerlinShellApi>() as u32,
    create_root,
    release_root,
    shutdown,
    prewarm,
    clear_webkit_data,
    reload,
    route_link,
};

/// Chromium finds this with `dlsym(RTLD_DEFAULT, "MerlinShellGetAPI")`; the
/// executable exports it (`-exported_symbol`, `merlin-shell/build.rs`).
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "C" fn MerlinShellGetAPI(abi_version: u32) -> *const MerlinShellApi {
    if abi_version == 1 { &API } else { ptr::null() }
}

/// The interface as Chromium sees it, for startup's own `shutdown` call.
pub(crate) fn api() -> &'static MerlinShellApi {
    &API
}

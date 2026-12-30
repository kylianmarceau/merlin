//! WebKit's pages (`shell/native`): the
//! calls the shell makes, the host view a window's page slot shows them in,
//! and WebKit's events.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr::NonNull;

type Listener = extern "C" fn(*const c_char, *const c_char);
type Done = extern "C" fn(*mut c_void, *const c_char);
type LinkLeaves = extern "C" fn(*const c_char, *const c_char, *const c_char) -> bool;

unsafe extern "C" {
    fn merlin_webkit_listen(listener: Option<Listener>);
    fn merlin_webkit_link_leaves(leaves: Option<LinkLeaves>);
    fn merlin_webkit_load(tab: *const c_char, url: *const c_char, ephemeral: bool, data: *const c_char);
    fn merlin_webkit_remove_data(data: *const c_char, context: *mut c_void, done: Done);
    fn merlin_webkit_clear(json: *const c_char, context: *mut c_void, done: Done);
    fn merlin_webkit_command(tab: *const c_char, command: *const c_char);
    fn merlin_webkit_find(tab: *const c_char, text: *const c_char, forward: bool);
    fn merlin_webkit_focus(tab: *const c_char);
    fn merlin_webkit_run(tab: *const c_char, script: *const c_char, context: *mut c_void, done: Done);
    fn merlin_webkit_sleep(tab: *const c_char, url: *const c_char, context: *mut c_void, done: Done);
    fn merlin_webkit_close(tab: *const c_char);
    fn merlin_webkit_private_window(window: *const c_char, open: bool, data: *const c_char);
    fn merlin_webkit_auto_pip(on: bool);
    fn merlin_webkit_host_new() -> *mut c_void;
    fn merlin_webkit_host_show(host: *mut c_void, tab: *const c_char, active: bool);
}

/// Text for C; an interior NUL (never in an id or URL Chromium gives) ends it.
fn c(text: &str) -> CString {
    CString::new(text.split('\0').next().unwrap_or_default()).unwrap_or_default()
}

/// What hears WebKit's events.
type OnEvent = Box<dyn Fn(&str, &str)>;

thread_local! {
    static ON_EVENT: RefCell<Option<OnEvent>> = const { RefCell::new(None) };
}

extern "C" fn heard(name: *const c_char, body: *const c_char) {
    // SAFETY: WebKitBridge.swift passes two NUL-terminated strings that
    // live for the call.
    let (name, body) = unsafe { (CStr::from_ptr(name).to_string_lossy(), CStr::from_ptr(body).to_string_lossy()) };
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ON_EVENT.with(|on| {
            if let Some(on) = on.borrow().as_ref() {
                on(&name, &body);
            }
        })
    }));
}

/// Hears WebKit's events, as a name and a JSON body, on the main thread.
pub fn listen(on_event: impl Fn(&str, &str) + 'static) {
    ON_EVENT.with(|on| *on.borrow_mut() = Some(Box::new(on_event)));
    // SAFETY: `heard` matches the listener type and lives for the process.
    unsafe { merlin_webkit_listen(Some(heard)) };
}

/// Decides a link: the tab, the page it was clicked on and its address.
type Leaves = fn(&str, &str, &str) -> bool;

thread_local! {
    static LEAVES: std::cell::Cell<Option<Leaves>> = const { std::cell::Cell::new(None) };
}

extern "C" fn link_leaves(tab: *const c_char, page: *const c_char, url: *const c_char) -> bool {
    // SAFETY: WebKitBridge.swift passes three NUL-terminated strings that
    // live for the call.
    let [tab, page, url] = unsafe { [tab, page, url].map(|text| CStr::from_ptr(text).to_string_lossy()) };
    std::panic::catch_unwind(|| LEAVES.get().is_some_and(|leaves| leaves(&tab, &page, &url))).unwrap_or(false)
}

/// Asked as a link is clicked, on the main thread: true opens it in a new tab
/// instead of the one it is in.
pub fn ask_where_links_open(leaves: Leaves) {
    LEAVES.set(Some(leaves));
    // SAFETY: `link_leaves` matches the type and lives for the process.
    unsafe { merlin_webkit_link_leaves(Some(link_leaves)) };
}

/// Loads `url` in tab `tab`'s page, making one if needed; `data` is the
/// tab's space data ("" keeps the page's own).
pub fn load(tab: &str, url: &str, ephemeral: bool, data: &str) {
    let (tab, url, data) = (c(tab), c(url), c(data));
    // SAFETY: Three strings that outlive the call, on the main thread.
    unsafe { merlin_webkit_load(tab.as_ptr(), url.as_ptr(), ephemeral, data.as_ptr()) };
}

/// back, forward, reload, reloadFromOrigin or stop, or one of the page
/// controls (WebKitPageTools.swift).
pub fn command(tab: &str, command: &str) {
    let (tab, command) = (c(tab), c(command));
    // SAFETY: Two strings that outlive the call.
    unsafe { merlin_webkit_command(tab.as_ptr(), command.as_ptr()) };
}

/// Looks for `text` in the page; a "find" event answers.
pub fn find(tab: &str, text: &str, forward: bool) {
    let (tab, text) = (c(tab), c(text));
    // SAFETY: Two strings that outlive the call.
    unsafe { merlin_webkit_find(tab.as_ptr(), text.as_ptr(), forward) };
}

pub fn focus(tab: &str) {
    let tab = c(tab);
    // SAFETY: A string that outlives the call.
    unsafe { merlin_webkit_focus(tab.as_ptr()) };
}

pub fn close(tab: &str) {
    let tab = c(tab);
    // SAFETY: A string that outlives the call.
    unsafe { merlin_webkit_close(tab.as_ptr()) };
}

pub fn private_window(window: &str, open: bool, data: &str) {
    let (window, data) = (c(window), c(data));
    // SAFETY: Two strings that outlive the call.
    unsafe { merlin_webkit_private_window(window.as_ptr(), open, data.as_ptr()) };
}

pub fn auto_pip(on: bool) {
    // SAFETY: A plain flag.
    unsafe { merlin_webkit_auto_pip(on) };
}

/// A request's answer, handed back through the C context pointer.
type Answer = Box<dyn FnOnce(String)>;

extern "C" fn answered(context: *mut c_void, text: *const c_char) {
    // SAFETY: `context` is the box `ask` leaked for exactly this one call,
    // and `text` a NUL-terminated string living for it.
    let (answer, text) =
        unsafe { (Box::from_raw(context.cast::<Answer>()), CStr::from_ptr(text).to_string_lossy().into_owned()) };
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| answer(text)));
}

fn ask(call: impl FnOnce(*mut c_void, Done), answer: impl FnOnce(String) + 'static) {
    let context: Box<Answer> = Box::new(Box::new(answer));
    call(Box::into_raw(context).cast(), answered);
}

/// Puts the page to sleep when nothing plays in it; `done` hears whether it slept.
pub fn sleep(tab: &str, url: &str, done: impl FnOnce(bool) + 'static) {
    let (tab, url) = (c(tab), c(url));
    // SAFETY: The strings outlive the call; Swift calls `answered` once with
    // the context it was given.
    ask(
        |context, callback| unsafe { merlin_webkit_sleep(tab.as_ptr(), url.as_ptr(), context, callback) },
        move |a| done(a == "1"),
    );
}

/// Runs Merlin's own `script` in the page, in a world its scripts can't see.
/// `done` hears the text it came to, "" for anything else.
pub fn run(tab: &str, script: &str, done: impl FnOnce(String) + 'static) {
    let (tab, script) = (c(tab), c(script));
    // SAFETY: As in `sleep`.
    ask(|context, callback| unsafe { merlin_webkit_run(tab.as_ptr(), script.as_ptr(), context, callback) }, done);
}

/// A space's data was deleted: its pages close and its store goes. `done`
/// hears an error, or nothing.
pub fn remove_data(data: &str, done: impl FnOnce(Option<String>) + 'static) {
    let data = c(data);
    // SAFETY: As in `sleep`.
    ask(
        |context, callback| unsafe { merlin_webkit_remove_data(data.as_ptr(), context, callback) },
        move |e| done((!e.is_empty()).then_some(e)),
    );
}

/// Clears WebKit's data as Clear Browsing Data asks (`json`, as
/// MerlinShellAPI.h describes it); `done` gets `None` or an error.
pub fn clear(json: &str, done: impl FnOnce(Option<String>) + 'static) {
    let json = c(json);
    // SAFETY: As in `sleep`.
    ask(
        |context, callback| unsafe { merlin_webkit_clear(json.as_ptr(), context, callback) },
        move |e| done((!e.is_empty()).then_some(e)),
    );
}

/// The view a window's page slot shows a WebKit page in.
#[derive(Debug)]
pub struct WebKitHost {
    view: NonNull<c_void>,
}

impl WebKitHost {
    pub fn new() -> Self {
        // SAFETY: Returns a retained NSView, released in `drop`.
        let view = unsafe { merlin_webkit_host_new() };
        Self { view: NonNull::new(view).expect("a WebKit host view") }
    }

    /// Shows tab `tab`'s page ("" for none); the active page takes the keys.
    pub fn show(&self, tab: &str, active: bool) {
        let tab = c(tab);
        // SAFETY: The view is alive while `self` is; the string outlives the call.
        unsafe { merlin_webkit_host_show(self.view.as_ptr(), tab.as_ptr(), active) };
    }

    /// The host in a GPUI window, beneath its content; GPUI decides its frame.
    pub fn native_view(&self, window: &mut gpui::Window, cx: &mut gpui::App) -> anyhow::Result<gpui::NativeView> {
        // SAFETY: A live NSView in no other hierarchy yet: only this call
        // places it, once, for the window that owns `self`.
        unsafe { gpui::NativeView::new(self.view, window, cx) }
    }
}

impl Default for WebKitHost {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for WebKitHost {
    fn drop(&mut self) {
        // SAFETY: Balances the retain `merlin_webkit_host_new` handed over.
        unsafe { objc2::ffi::objc_release(self.view.as_ptr().cast()) };
    }
}

//! First-run setup's macOS side (`setupHost.ts`, through `shell/native`):
//! the default browser, the Dock, the CLI, installed browsers and reading
//! their data. Answers come on the main thread.

use std::ffi::{CStr, CString, c_char, c_void};

type Answer = extern "C" fn(*mut c_void, *const c_char);
type EngineCaller = extern "C" fn(*const c_char, *const c_char, *const c_char, *mut c_void, Answer);

unsafe extern "C" {
    fn merlin_setup_set_engine_caller(caller: EngineCaller);
    fn merlin_setup_is_default_browser() -> bool;
    fn merlin_setup_make_default_browser(context: *mut c_void, answer: Answer);
    fn merlin_setup_check_default_trial();
    fn merlin_setup_in_dock() -> bool;
    fn merlin_setup_add_to_dock(context: *mut c_void, answer: Answer);
    fn merlin_setup_install_cli(context: *mut c_void, answer: Answer);
    fn merlin_setup_installed_apps(ids: *const c_char, context: *mut c_void, answer: Answer);
    fn merlin_setup_import_sources(context: *mut c_void, answer: Answer);
    fn merlin_setup_import_profiles(browser: *const c_char, context: *mut c_void, answer: Answer);
    fn merlin_setup_open_import_access() -> bool;
    fn merlin_setup_import(
        window: *const c_char,
        browser: *const c_char,
        profile: *const c_char,
        categories: *const c_char,
        context: *mut c_void,
        answer: Answer,
    );
    fn merlin_setup_copy_text(text: *const c_char);
}

/// Text for C; an interior NUL ends it.
fn c(text: &str) -> CString {
    CString::new(text.split('\0').next().unwrap_or_default()).unwrap_or_default()
}

type Reply = Box<dyn FnOnce(String)>;

extern "C" fn answered(context: *mut c_void, text: *const c_char) {
    // SAFETY: `context` is the box `ask` leaked for exactly this one answer,
    // and `text` a NUL-terminated string living for the call.
    let (reply, text) = unsafe { (Box::from_raw(context.cast::<Reply>()), CStr::from_ptr(text).to_string_lossy().into_owned()) };
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| reply(text)));
}

fn ask(call: impl FnOnce(*mut c_void, Answer), reply: impl FnOnce(String) + 'static) {
    let context: Box<Reply> = Box::new(Box::new(reply));
    call(Box::into_raw(context).cast(), answered);
}

extern "C" fn call_engine(
    window: *const c_char,
    method: *const c_char,
    json: *const c_char,
    context: *mut c_void,
    answer: Answer,
) {
    let reply = std::panic::catch_unwind(|| {
        // SAFETY: Swift passes three NUL-terminated strings living for the call.
        let (window, method, json) = unsafe {
            (
                CStr::from_ptr(window).to_string_lossy().into_owned(),
                CStr::from_ptr(method).to_string_lossy().into_owned(),
                CStr::from_ptr(json).to_string_lossy().into_owned(),
            )
        };
        merlin_abi::engine()
            .and_then(|engine| engine.call(&window, &method, &json).ok())
            .unwrap_or_else(|| r#"{"ok":false,"error":"The browser engine isn’t running."}"#.to_owned())
    })
    .unwrap_or_else(|_| r#"{"ok":false,"error":"Merlin couldn’t save this batch."}"#.to_owned());
    let reply = c(&reply);
    answer(context, reply.as_ptr());
}

/// Lets the importer reach the engine; call once at startup.
pub fn install() {
    // SAFETY: `call_engine` matches the callback type and lives forever.
    unsafe { merlin_setup_set_engine_caller(call_engine) };
}

pub fn is_default_browser() -> bool {
    // SAFETY: No arguments; reads Launch Services.
    unsafe { merlin_setup_is_default_browser() }
}

/// Asks macOS to make Merlin the browser; `done` hears whether it is.
pub fn make_default_browser(done: impl FnOnce(bool) + 'static) {
    // SAFETY: Swift answers once with the context it was given.
    ask(|context, answer| unsafe { merlin_setup_make_default_browser(context, answer) }, move |a| done(a == "1"));
}

/// The seven-day default-browser trial's check-in, if due.
pub fn check_default_trial() {
    // SAFETY: No arguments; may show a sheet on the key window.
    unsafe { merlin_setup_check_default_trial() };
}

pub fn in_dock() -> bool {
    // SAFETY: No arguments; reads the Dock's preferences.
    unsafe { merlin_setup_in_dock() }
}

/// Keeps Merlin in the Dock: an error, or nothing.
pub fn add_to_dock(done: impl FnOnce(Option<String>) + 'static) {
    // SAFETY: As in `make_default_browser`.
    ask(|context, answer| unsafe { merlin_setup_add_to_dock(context, answer) }, move |a| done((!a.is_empty()).then_some(a)));
}

/// Installs the CLI: its path, or why not.
pub fn install_cli(done: impl FnOnce(Result<String, String>) + 'static) {
    // SAFETY: As in `make_default_browser`.
    ask(|context, answer| unsafe { merlin_setup_install_cli(context, answer) }, move |a| done(field(&a)));
}

/// `{"path"}` or `{"error"}`.
fn field(json: &str) -> Result<String, String> {
    let value: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    match (value.get("path").and_then(|p| p.as_str()), value.get("error").and_then(|e| e.as_str())) {
        (Some(path), _) => Ok(path.to_owned()),
        (None, Some(error)) => Err(error.to_owned()),
        _ => Err("Merlin couldn’t install the command-line tool.".to_owned()),
    }
}

fn strings(json: &str) -> Vec<String> {
    serde_json::from_str(json).unwrap_or_default()
}

/// Of these bundle IDs, the installed ones.
pub fn installed_apps(ids: &[&str], done: impl FnOnce(Vec<String>) + 'static) {
    let ids = c(&serde_json::to_string(ids).unwrap_or_default());
    // SAFETY: `ids` outlives the call; Swift answers once.
    ask(|context, answer| unsafe { merlin_setup_installed_apps(ids.as_ptr(), context, answer) }, move |a| done(strings(&a)));
}

/// Browsers (setup's ids) whose data is on this Mac.
pub fn import_sources(done: impl FnOnce(Vec<String>) + 'static) {
    // SAFETY: As in `make_default_browser`.
    ask(|context, answer| unsafe { merlin_setup_import_sources(context, answer) }, move |a| done(strings(&a)));
}

/// A source profile.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct ImportProfile {
    pub id: String,
    pub name: String,
}

/// A browser's profiles, or why there are none.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub struct ImportProfiles {
    #[serde(default)]
    pub profiles: Vec<ImportProfile>,
    #[serde(default)]
    pub error: Option<String>,
    /// macOS's privacy protection refused the read.
    #[serde(default)]
    pub access: bool,
}

pub fn import_profiles(browser: &str, done: impl FnOnce(ImportProfiles) + 'static) {
    let browser = c(browser);
    // SAFETY: `browser` outlives the call; Swift answers once.
    ask(
        |context, answer| unsafe { merlin_setup_import_profiles(browser.as_ptr(), context, answer) },
        move |a| done(serde_json::from_str(&a).unwrap_or_default()),
    );
}

/// Opens Privacy & Security › Full Disk Access.
pub fn open_import_access() -> bool {
    // SAFETY: No arguments; opens System Settings.
    unsafe { merlin_setup_open_import_access() }
}

/// One category's import.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub struct ImportResult {
    pub category: String,
    #[serde(default)]
    pub count: u64,
    #[serde(default)]
    pub found: Option<u64>,
    #[serde(default)]
    pub skipped: Option<u64>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub access: bool,
}

/// Imports `categories` from a browser profile into `window`'s profile.
pub fn import(window: &str, browser: &str, profile: &str, categories: &[String], done: impl FnOnce(Vec<ImportResult>) + 'static) {
    let (window, browser, profile) = (c(window), c(browser), c(profile));
    let categories = c(&serde_json::to_string(categories).unwrap_or_default());
    // SAFETY: The strings outlive the call (Swift copies them); it answers once.
    ask(
        |context, answer| unsafe {
            merlin_setup_import(window.as_ptr(), browser.as_ptr(), profile.as_ptr(), categories.as_ptr(), context, answer)
        },
        move |a| done(serde_json::from_str(&a).unwrap_or_default()),
    );
}

/// Puts text on the pasteboard.
pub fn copy_text(text: &str) {
    let text = c(text);
    // SAFETY: `text` outlives the call.
    unsafe { merlin_setup_copy_text(text.as_ptr()) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_cli_answer() {
        assert_eq!(field(r#"{"path":"/Users/a/.local/bin/merlin"}"#), Ok("/Users/a/.local/bin/merlin".to_owned()));
        assert_eq!(field(r#"{"error":"Move Merlin"}"#), Err("Move Merlin".to_owned()));
    }

    #[test]
    fn reads_import_results() {
        let results: Vec<ImportResult> = serde_json::from_str(
            r#"[{"category":"history","count":3,"found":4,"skipped":1},{"category":"tabs","count":0,"error":"No","access":true}]"#,
        )
        .unwrap();
        assert_eq!(results[0].found, Some(4));
        assert!(results[1].access);
    }
}

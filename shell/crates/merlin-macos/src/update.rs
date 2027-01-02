//! Updates' macOS side (`platform/shell`'s update functions, through
//! `shell/native/UpdateBridge.swift`): GitHub's release list, and
//! `ShellUpdate`'s installer. Answers come on the main thread.

use std::ffi::{CStr, CString, c_char, c_void};

type Answer = extern "C" fn(*mut c_void, *const c_char);
type Progress = extern "C" fn(*mut c_void, f64);

unsafe extern "C" {
    fn merlin_update_can_install() -> bool;
    fn merlin_update_releases(context: *mut c_void, answer: Answer);
    fn merlin_update_install(
        tag: *const c_char,
        current: *const c_char,
        context: *mut c_void,
        progress: Progress,
        answer: Answer,
    );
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

/// Text for C; an interior NUL ends it.
fn c(text: &str) -> CString {
    CString::new(text.split('\0').next().unwrap_or_default()).unwrap_or_default()
}

/// Whether this copy can replace itself: a signed release, not translocated.
pub fn can_install() -> bool {
    // SAFETY: No arguments; reads the running app's signature.
    unsafe { merlin_update_can_install() }
}

/// GitHub's answer to the release list: its status and body, or why there
/// was none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fetched {
    Answered { status: u16, body: String },
    Failed(String),
}

fn read_fetched(json: &str) -> Fetched {
    let value: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    if let Some(error) = value.get("error").and_then(|e| e.as_str()) {
        return Fetched::Failed(error.to_owned());
    }
    match (value.get("status").and_then(|s| s.as_u64()), value.get("body").and_then(|b| b.as_str())) {
        (Some(status), Some(body)) => Fetched::Answered { status: status as u16, body: body.to_owned() },
        _ => Fetched::Failed("GitHub's answer couldn't be read.".to_owned()),
    }
}

/// Asks GitHub for Merlin's latest releases.
pub fn releases(done: impl FnOnce(Fetched) + 'static) {
    // SAFETY: Swift answers once, on the main thread, with the context it was given.
    ask(|context, answer| unsafe { merlin_update_releases(context, answer) }, move |json| done(read_fetched(&json)));
}

/// What an installation calls back: how much has come, again and again,
/// then why it failed.
struct Install {
    came: Box<dyn Fn(f64)>,
    failed: Box<dyn FnOnce(String)>,
}

extern "C" fn came(context: *mut c_void, share: f64) {
    // SAFETY: `context` is the box `install` leaked; Swift never calls this
    // after `ended`, which takes the box back.
    let install = unsafe { &*context.cast::<Install>() };
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (install.came)(share)));
}

extern "C" fn ended(context: *mut c_void, error: *const c_char) {
    // SAFETY: As for `answered`: the box `install` leaked, for this one answer.
    let (install, error) =
        unsafe { (Box::from_raw(context.cast::<Install>()), CStr::from_ptr(error).to_string_lossy().into_owned()) };
    if !error.is_empty() {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (install.failed)(error)));
    }
}

/// Downloads, checks and installs `tag` over `current`, then quits for the
/// installer. `came` hears how much of it is here, 0 to 1, and `failed` why
/// it couldn't. A successful install ends the process.
pub fn install(tag: &str, current: &str, came_: impl Fn(f64) + 'static, failed: impl FnOnce(String) + 'static) {
    let (tag, current) = (c(tag), c(current));
    let install = Box::new(Install { came: Box::new(came_), failed: Box::new(failed) });
    // SAFETY: Both strings outlive the call, which copies them; Swift hands
    // the context back once, to `ended`.
    unsafe { merlin_update_install(tag.as_ptr(), current.as_ptr(), Box::into_raw(install).cast(), came, ended) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_answers_are_read() {
        assert_eq!(read_fetched(r#"{"status":200,"body":"[]"}"#), Fetched::Answered { status: 200, body: "[]".into() });
        assert_eq!(read_fetched(r#"{"error":"offline"}"#), Fetched::Failed("offline".into()));
        assert!(matches!(read_fetched("nonsense"), Fetched::Failed(_)));
    }
}

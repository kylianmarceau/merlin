//! Translation.swift: the translator's hidden process, the downloads of its
//! models, and the language a text reads as.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};

type Listener = extern "C" fn(*const c_char);

unsafe extern "C" {
    fn merlin_translation_listen(listener: Option<Listener>);
    fn merlin_translation_ask(message: *const c_char, resources: *const c_char, models: *const c_char);
    fn merlin_translation_close();
    fn merlin_translation_fetch(id: *const c_char, url: *const c_char, file: *const c_char);
    fn merlin_translation_fetch_stop();
    fn merlin_translation_language(text: *const c_char, code: *mut c_char, room: isize) -> f64;
}

/// Text for C, up to a NUL.
fn c(text: &str) -> CString {
    CString::new(text.split('\0').next().unwrap_or_default()).unwrap_or_default()
}

type OnAnswer = Box<dyn Fn(&str)>;

thread_local! {
    static ON_ANSWER: RefCell<Option<OnAnswer>> = const { RefCell::new(None) };
}

extern "C" fn heard(json: *const c_char) {
    // SAFETY: Translation.swift passes a NUL-terminated string that lives for
    // the call.
    let json = unsafe { CStr::from_ptr(json).to_string_lossy() };
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ON_ANSWER.with_borrow(|on| {
            if let Some(on) = on {
                on(&json);
            }
        })
    }));
}

/// Hears the translator's answers and the downloads, as JSON on the main
/// thread: `{id, texts}` or `{id, error}`, `{fetch, got}` or
/// `{fetch, status}`, and `{error}` when the translator is gone.
pub fn listen(on_answer: impl Fn(&str) + 'static) {
    ON_ANSWER.set(Some(Box::new(on_answer)));
    // SAFETY: `heard` matches the listener type and lives for the process.
    unsafe { merlin_translation_listen(Some(heard)) };
}

/// Asks the translator, whose own files are in `resources` and its models in
/// `models`.
pub fn ask(message: &str, resources: &str, models: &str) {
    let (message, resources, models) = (c(message), c(resources), c(models));
    // SAFETY: Three strings that outlive the call, on the main thread.
    unsafe { merlin_translation_ask(message.as_ptr(), resources.as_ptr(), models.as_ptr()) };
}

/// Ends the translator's process.
pub fn close() {
    // SAFETY: No arguments; on the main thread.
    unsafe { merlin_translation_close() };
}

/// Fetches `url` to `file`; the answers name `id`.
pub fn fetch(id: &str, url: &str, file: &str) {
    let (id, url, file) = (c(id), c(url), c(file));
    // SAFETY: Three strings that outlive the call, on the main thread.
    unsafe { merlin_translation_fetch(id.as_ptr(), url.as_ptr(), file.as_ptr()) };
}

/// Stops every download, which then say nothing more.
pub fn stop_fetching() {
    // SAFETY: No arguments; on the main thread.
    unsafe { merlin_translation_fetch_stop() };
}

/// The language `text` reads as and how sure macOS is, or `None`.
pub fn language(text: &str) -> Option<(String, f64)> {
    let (text, mut code) = (c(text), [0 as c_char; 32]);
    // SAFETY: A string that outlives the call, and room for `code.len()`
    // bytes, which Swift ends with a NUL when it writes any.
    let sure = unsafe { merlin_translation_language(text.as_ptr(), code.as_mut_ptr(), code.len() as isize) };
    if sure <= 0.0 {
        return None;
    }
    // SAFETY: Written just now, and ended with a NUL.
    let code = unsafe { CStr::from_ptr(code.as_ptr()) };
    Some((code.to_string_lossy().into_owned(), sure))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_tells_languages_apart() {
        let german = language("Die letzten Lampen der Küste brennen noch, aber nicht mehr lange.").expect("a language");
        assert_eq!(german.0, "de");
        assert!(german.1 > 0.9);
        assert_eq!(language(""), None);
    }
}

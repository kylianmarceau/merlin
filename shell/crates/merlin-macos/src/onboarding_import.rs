//! Synchronous reader for a selected browser profile, called off the UI thread.
use std::ffi::{CStr, CString, c_char, c_void};

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Batch {
    pub category: String,
    pub entries: Vec<serde_json::Value>,
}

type Batches = Result<Vec<Batch>, String>;

unsafe extern "C" {
    fn merlin_onboarding_read_import(
        browser: *const c_char,
        profile: *const c_char,
        categories: *const c_char,
        context: *mut c_void,
        emit: extern "C" fn(*mut c_void, *const c_char, bool),
    );
    fn merlin_arc_available() -> bool;
    fn merlin_arc_spaces(context: *mut c_void, emit: extern "C" fn(*mut c_void, *const c_char, bool));
}

extern "C" fn receive(context: *mut c_void, text: *const c_char, failed: bool) {
    // SAFETY: Swift calls back synchronously on the calling thread, with
    // exclusive access to our result and a string valid through the callback.
    let (result, message) = unsafe { (&mut *context.cast::<Batches>(), CStr::from_ptr(text)) };
    if let Ok(batches) = result {
        if failed {
            *result = Err(message.to_string_lossy().into_owned());
        } else if let Ok(batch) = serde_json::from_slice(message.to_bytes()) {
            batches.push(batch);
        } else {
            *result = Err("Merlin couldn’t read the imported data.".into());
        }
    }
}

/// Stage all selected categories before sending any of them to the engine.
pub fn read(browser: &str, profile: &str, categories: &str) -> Batches {
    let c = |s: &str| CString::new(s).map_err(|_| "Check the profile in Import.".to_owned());
    let (browser, profile, categories) = (c(browser)?, c(profile)?, c(categories)?);
    let mut result: Batches = Ok(Vec::new());
    // SAFETY: The strings and result live until the call returns. Neither
    // context nor callback is stored by OnboardingImportBridge.swift.
    unsafe {
        merlin_onboarding_read_import(
            browser.as_ptr(),
            profile.as_ptr(),
            categories.as_ptr(),
            std::ptr::from_mut(&mut result).cast(),
            receive,
        );
    }
    result
}

/// Whether Arc has left spaces on this Mac.
pub fn arc_available() -> bool {
    // SAFETY: It takes nothing and returns a plain value.
    unsafe { merlin_arc_available() }
}

extern "C" fn take(context: *mut c_void, text: *const c_char, failed: bool) {
    // SAFETY: As in [`receive`].
    let (result, text) = unsafe { (&mut *context.cast::<Result<String, String>>(), CStr::from_ptr(text)) };
    let text = text.to_string_lossy().into_owned();
    *result = if failed { Err(text) } else { Ok(text) };
}

/// Arc's spaces as JSON (`merlin_state::arc_spaces`). Reads files: call it
/// off the UI thread.
pub fn arc_spaces() -> Result<String, String> {
    let mut result = Err("Arc’s spaces couldn’t be read.".to_owned());
    // SAFETY: The result lives until the call returns, and Swift keeps
    // neither it nor the callback.
    unsafe { merlin_arc_spaces(std::ptr::from_mut(&mut result).cast(), take) };
    result
}

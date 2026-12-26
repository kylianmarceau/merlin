//! The two C headers in `shell/include`, as Rust declarations.
//!
//! `MerlinEngineAPI.h` is what Chromium's framework exports; `MerlinShellAPI.h`
//! is what this executable exports for Chromium to find with `dlsym`. Fields
//! added within ABI 1 are only read when `struct_size` covers them.

use std::ffi::{c_char, c_int, c_void};

/// `MerlinEventCallback`.
pub type EventCallback = unsafe extern "C" fn(json: *const c_char, context: *mut c_void);

/// `MerlinEngineAPI`, ABI 1.
#[repr(C)]
#[derive(Debug)]
pub struct MerlinEngineApi {
    pub abi_version: u32,
    pub struct_size: u32,
    pub call: unsafe extern "C" fn(window: *const c_char, method: *const c_char, json: *const c_char) -> *mut c_char,
    pub release_string: unsafe extern "C" fn(json: *mut c_char),
    pub subscribe: unsafe extern "C" fn(callback: EventCallback, context: *mut c_void) -> u64,
    pub unsubscribe: unsafe extern "C" fn(subscription: u64),
    pub attach_page: unsafe extern "C" fn(window: *const c_char, tab: *const c_char, parent_nsview: *mut c_void) -> *mut c_void,
    pub detach_page: unsafe extern "C" fn(window: *const c_char, tab: *const c_char, parent_nsview: *mut c_void),
}

/// `MerlinEngineGetAPIFn`.
pub type EngineGetApi = unsafe extern "C" fn(abi_version: u32) -> *const MerlinEngineApi;

/// The callback `route_link` answers.
pub type RouteLinkDone = unsafe extern "C" fn(json: *const c_char, context: *mut c_void);

/// The callback `clear_webkit_data` reports to.
pub type WebKitDataDone = unsafe extern "C" fn(error: *const c_char, context: *mut c_void);

/// `MerlinShellAPI`, ABI 1, with every field added within it.
#[repr(C)]
#[derive(Debug)]
pub struct MerlinShellApi {
    pub abi_version: u32,
    pub struct_size: u32,
    pub create_root: extern "C" fn(window_id: *const c_char) -> *mut c_void,
    pub release_root: extern "C" fn(root_nsview: *mut c_void),
    pub shutdown: extern "C" fn(),
    pub prewarm: extern "C" fn(),
    pub clear_webkit_data: extern "C" fn(json: *const c_char, done: Option<WebKitDataDone>, context: *mut c_void),
    pub reload: extern "C" fn(reason: *const c_char),
    pub route_link: extern "C" fn(json: *const c_char, done: Option<RouteLinkDone>, context: *mut c_void),
}

/// `ChromeMain`.
pub type ChromeMain = unsafe extern "C" fn(argc: c_int, argv: *const *const c_char) -> c_int;

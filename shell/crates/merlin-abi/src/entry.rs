//! The executable's `main`: a line-for-line port of the React Native host's
//! `main.m` (`apps/browser/macos/MerlinShell-macOS`, at the `rn-shell-final`
//! tag).
//!
//! Chromium supplies its allocator shim in `libaperitif.dylib`, which the
//! executable links first (`merlin-shell/build.rs`). `main` calls
//! `AperitifCheckInitialized` before Rust allocates anything, then loads the
//! framework, checks its ABI and hands the process to `ChromeMain`, which owns
//! `NSApplication` and the UI run loop. The host never creates either.

use std::ffi::{CStr, CString, c_char, c_int, c_void};

use crate::ffi::{ChromeMain, EngineGetApi};
use crate::host::ShellHost;

/// The exit code `main.m` uses for a missing or incompatible framework.
pub const EXIT_FRAMEWORK: c_int = 78;
/// The exit code for running out of memory while building arguments.
pub const EXIT_NO_MEMORY: c_int = 71;

const FRAMEWORK: &CStr = c"@executable_path/../Frameworks/Merlin Framework.framework/Merlin Framework";

unsafe extern "C" {
    // Chromium's framework supplies this library. Linking it first registers
    // the allocator's delegating zone before AppKit starts threads.
    fn AperitifCheckInitialized();
    // `ShellUpdate.swift`, in the MerlinNative library (plan, D8).
    fn MerlinRunUpdateInstaller(pid: c_int, stage: *const c_char, current: *const c_char, version: *const c_char) -> c_int;
}

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

/// Defines the executable's `main`, which runs [`run`] with the host
/// `$host` builds. Use it once, in the binary crate, with `#![no_main]`.
#[macro_export]
macro_rules! shell_main {
    ($host:expr) => {
        #[unsafe(no_mangle)]
        extern "C" fn main(argc: ::std::ffi::c_int, argv: *const *const ::std::ffi::c_char) -> ::std::ffi::c_int {
            // SAFETY: `argc` and `argv` are the process's arguments, as the
            // C runtime passes them to `main`.
            unsafe { $crate::entry::run(argc, argv, || ::std::boxed::Box::new($host)) }
        }
    };
}

/// The body of `main`.
///
/// # Safety
///
/// `argv` must hold `argc` NUL-terminated strings, as the C runtime passes
/// them, and this must run on the main thread before anything else.
pub unsafe fn run(argc: c_int, argv: *const *const c_char, host: impl FnOnce() -> Box<dyn ShellHost>) -> c_int {
    // SAFETY: Chromium's library initializes its allocator; it takes no arguments.
    unsafe { AperitifCheckInitialized() };
    // SAFETY: Balanced by the pop below, on this thread.
    let pool = unsafe { objc_autoreleasePoolPush() };
    // SAFETY: The caller's promise about `argc` and `argv` carries over.
    let result = unsafe { run_in_pool(argc, argv, host) };
    // SAFETY: `pool` came from the push above.
    unsafe { objc_autoreleasePoolPop(pool) };
    result
}

/// # Safety
///
/// As [`run`].
unsafe fn run_in_pool(argc: c_int, argv: *const *const c_char, host: impl FnOnce() -> Box<dyn ShellHost>) -> c_int {
    let count = usize::try_from(argc).unwrap_or(0);
    // SAFETY: `argv` holds `argc` pointers to C strings (the caller's promise).
    let args: Vec<*const c_char> = (0..count).map(|i| unsafe { *argv.add(i) }).collect();
    // SAFETY: Each is a NUL-terminated argument that lives for the process.
    let arg = |i: usize| unsafe { CStr::from_ptr(args[i]) };

    if count == 6 && arg(1) == c"--merlin-install-update" {
        let pid = arg(2).to_str().ok().and_then(|pid| pid.parse().ok()).unwrap_or(0);
        // SAFETY: The three paths are the process's own arguments.
        return unsafe { MerlinRunUpdateInstaller(pid, args[3], args[4], args[5]) };
    }

    // Load Chromium before asking Foundation to resolve bundle paths. The
    // framework installs its malloc zone during its load-time initializers.
    // SAFETY: A valid path; the framework's initializers are what we want run.
    let framework = unsafe { libc::dlopen(FRAMEWORK.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL) };
    if framework.is_null() {
        // SAFETY: `dlerror` describes the failed `dlopen` on this thread.
        let error = unsafe { libc::dlerror() };
        let error = if error.is_null() {
            String::from("unknown error")
        } else {
            // SAFETY: `dlerror` returns a NUL-terminated string.
            unsafe { CStr::from_ptr(error) }.to_string_lossy().into_owned()
        };
        eprintln!("Merlin: cannot load the packaged Chromium framework: {error}");
        return EXIT_FRAMEWORK;
    }
    // SAFETY: `framework` is a live handle; the names are valid C strings.
    let chrome_main = unsafe { libc::dlsym(framework, c"ChromeMain".as_ptr()) };
    // SAFETY: As above.
    let get_engine = unsafe { libc::dlsym(framework, c"MerlinEngineGetAPI".as_ptr()) };
    let engine = if get_engine.is_null() {
        None
    } else {
        // SAFETY: The framework exports `MerlinEngineGetAPI` with this signature.
        let get_engine: EngineGetApi = unsafe { std::mem::transmute(get_engine) };
        // SAFETY: Asking for ABI 1 is always allowed; the answer is static or null.
        unsafe { get_engine(1).as_ref() }
    };
    let engine = engine
        .filter(|engine| engine.abi_version == 1 && engine.struct_size as usize >= size_of::<crate::ffi::MerlinEngineApi>());
    let (Some(engine), false) = (engine, chrome_main.is_null()) else {
        eprintln!("Merlin: the packaged Chromium framework does not support the shell ABI. Rebuild it with the shell patches.");
        return EXIT_FRAMEWORK;
    };
    if (1..count).any(|i| arg(i) == c"--merlin-check-framework") {
        println!("Merlin Chromium and shell ABI 1 available");
        return 0;
    }

    let mut arguments = args.clone();
    if arguments.try_reserve(3).is_err() {
        return EXIT_NO_MEMORY;
    }
    // Chromium switches into shell mode on this flag (merlin_shell_bridge_mac.mm,
    // patch 0094).
    arguments.push(c"--merlin-shell".as_ptr());
    // Chromium's stack sampling profiler only feeds usage metrics, which
    // Merlin doesn't send: without it the browser runs no sampling thread at
    // startup and periodically after, and starts none in its helpers.
    // --modal-browser-upstream-defaults keeps Chromium's own choice.
    let upstream = (1..count).any(|i| arg(i) == c"--modal-browser-upstream-defaults");
    if !upstream {
        arguments.push(c"--disable-stack-profiler".as_ptr());
    }

    let features = features_with_addresses_left_alone((1..count).map(arg));
    if let Some(features) = &features {
        arguments.push(features.as_ptr());
    }

    crate::engine::install(engine);
    crate::host::install(host());

    // SAFETY: The framework exports `ChromeMain` with this signature.
    let chrome_main: ChromeMain = unsafe { std::mem::transmute(chrome_main) };
    let argument_count = c_int::try_from(arguments.len()).unwrap_or(c_int::MAX);
    // SAFETY: `arguments` holds valid C strings that outlive the call.
    let result = unsafe { chrome_main(argument_count, arguments.as_ptr()) };
    (crate::host::api().shutdown)();
    // Chromium may retain thread-local framework data until process exit.
    // Don't dlclose its image after ChromeMain returns.
    result
}

/// The `--enable-features` switch that stops Chromium offering to save an
/// address typed into a form, or `None` when the command line names the
/// feature itself. Chromium looks for the offer's window among its own
/// (`address_bubbles_controller.cc`), finds none in Merlin and dereferences
/// null, so submitting an address ended the browser. Saved addresses still
/// fill in. The last `--enable-features` wins, so this one repeats the
/// features the command line enabled.
fn features_with_addresses_left_alone<'a>(args: impl Iterator<Item = &'a CStr>) -> Option<CString> {
    const FEATURE: &[u8] = b"AutofillDisableAddressImport";
    let mut enabled: &[u8] = b"";
    let mut disabled: &[u8] = b"";
    for arg in args.map(CStr::to_bytes) {
        if let Some(list) = arg.strip_prefix(b"--enable-features=") {
            enabled = list;
        } else if let Some(list) = arg.strip_prefix(b"--disable-features=") {
            disabled = list;
        }
    }
    let names = |list: &[u8]| list.split(|&byte| byte == b',').any(|feature| feature.starts_with(FEATURE));
    if names(enabled) || names(disabled) {
        return None;
    }
    let separator: &[u8] = if enabled.is_empty() { b"" } else { b"," };
    CString::new([b"--enable-features=", enabled, separator, FEATURE].concat()).ok()
}

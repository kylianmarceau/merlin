//! Settings' ties to macOS (`ShellSystem.swift`): opening at login, being
//! the default browser, and the save panel for a file Chromium then writes.

use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::NSString;

#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

/// Whether Merlin opens at login (`SMAppService.mainApp.status`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginItem {
    NotRegistered,
    Enabled,
    /// Registered, waiting for the person to allow it in System Settings.
    RequiresApproval,
    NotFound,
}

pub fn login_item() -> LoginItem {
    // SAFETY: `mainAppService` returns the shared service object, whose
    // `status` is an NSInteger.
    let status: isize = unsafe {
        let service: *mut AnyObject = msg_send![class!(SMAppService), mainAppService];
        if service.is_null() {
            return LoginItem::NotFound;
        }
        msg_send![service, status]
    };
    match status {
        1 => LoginItem::Enabled,
        2 => LoginItem::RequiresApproval,
        3 => LoginItem::NotFound,
        _ => LoginItem::NotRegistered,
    }
}

/// Registers or unregisters Merlin as a login item; the error says why not.
pub fn set_login_item(on: bool) -> Result<(), String> {
    autoreleasepool(|_| {
        let mut error: *mut AnyObject = std::ptr::null_mut();
        // SAFETY: The service is the shared one; `register…`/`unregister…`
        // take an NSError out-pointer, which stays valid for the call and
        // holds an autoreleased error (kept alive by this pool) or nil.
        let ok: Bool = unsafe {
            let service: *mut AnyObject = msg_send![class!(SMAppService), mainAppService];
            if service.is_null() {
                return Err("Login items aren't available.".to_owned());
            }
            if on {
                msg_send![service, registerAndReturnError: &mut error]
            } else {
                msg_send![service, unregisterAndReturnError: &mut error]
            }
        };
        if ok.as_bool() {
            return Ok(());
        }
        // SAFETY: `error` is nil or an NSError, whose description is a string.
        let message = unsafe {
            error.as_ref().map(|error| {
                let text: *mut NSString = msg_send![error, localizedDescription];
                text.as_ref().map(|t| t.to_string()).unwrap_or_default()
            })
        };
        Err(message.filter(|m| !m.is_empty()).unwrap_or_else(|| "macOS refused the change.".to_owned()))
    })
}

/// The bundle identifier of the app that opens web links, and Merlin's.
fn handler_and_self() -> (Option<String>, Option<String>) {
    autoreleasepool(|_| {
        let probe = NSString::from_str("https://example.com");
        // SAFETY: Each message goes to a live Foundation or AppKit object
        // with the argument types its method takes; nil results are checked
        // before use and every object lives in this pool.
        unsafe {
            let url: *mut AnyObject = msg_send![class!(NSURL), URLWithString: &*probe];
            let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
            let id = |bundle: *mut AnyObject| -> Option<String> {
                let bundle = bundle.as_ref()?;
                let id: *mut NSString = msg_send![bundle, bundleIdentifier];
                id.as_ref().map(|id| id.to_string())
            };
            let handler = if url.is_null() {
                None
            } else {
                let app: *mut AnyObject = msg_send![workspace, URLForApplicationToOpenURL: url];
                if app.is_null() {
                    None
                } else {
                    let bundle: *mut AnyObject = msg_send![class!(NSBundle), bundleWithURL: app];
                    id(bundle)
                }
            };
            let main: *mut AnyObject = msg_send![class!(NSBundle), mainBundle];
            (handler, id(main))
        }
    })
}

/// Whether web links open in Merlin.
pub fn is_default_browser() -> bool {
    let (handler, me) = handler_and_self();
    handler.is_some() && handler == me
}

/// Asks macOS to make Merlin the browser, for http then https; macOS
/// confirms with the person first. Whether it worked shows in
/// [`is_default_browser`] afterwards.
pub fn make_default_browser() {
    // SAFETY: Class methods returning the shared workspace and the main
    // bundle, and the bundle's URL; nil is checked below.
    let (workspace, app): (*mut AnyObject, *mut AnyObject) = unsafe {
        let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        let main: *mut AnyObject = msg_send![class!(NSBundle), mainBundle];
        (workspace, msg_send![main, bundleURL])
    };
    if workspace.is_null() || app.is_null() {
        return;
    }
    let then = RcBlock::new(move |_error: *mut AnyObject| {
        let https = NSString::from_str("https");
        let done = RcBlock::new(|_error: *mut AnyObject| {});
        // SAFETY: The shared workspace and the app's URL live as long as the
        // process (the main bundle keeps its URL); the block is retained by
        // the workspace until it runs.
        let () = unsafe {
            msg_send![workspace, setDefaultApplicationAtURL: app, toOpenURLsWithScheme: &*https, completionHandler: &*done]
        };
    });
    let http = NSString::from_str("http");
    // SAFETY: As in the block: live workspace and URL, a retained block
    // taking an NSError, and a string scheme.
    let () =
        unsafe { msg_send![workspace, setDefaultApplicationAtURL: app, toOpenURLsWithScheme: &*http, completionHandler: &*then] };
}

/// Asks where to save `name`; the chosen path, or `None` when cancelled.
pub fn choose_save_file(name: &str) -> Option<String> {
    autoreleasepool(|_| {
        let name = NSString::from_str(name);
        // SAFETY: A save panel made, set up and run modally on the main
        // thread (where Settings asks); its URL and path are checked for
        // nil before they are read.
        unsafe {
            let panel: *mut AnyObject = msg_send![class!(NSSavePanel), savePanel];
            let panel = panel.as_ref()?;
            let () = msg_send![panel, setNameFieldStringValue: &*name];
            let () = msg_send![panel, setCanCreateDirectories: true];
            let response: isize = msg_send![panel, runModal];
            if response != 1 {
                return None;
            }
            let url: *mut AnyObject = msg_send![panel, URL];
            let url = url.as_ref()?;
            let path: *mut NSString = msg_send![url, path];
            path.as_ref().map(|p| p.to_string())
        }
    })
}

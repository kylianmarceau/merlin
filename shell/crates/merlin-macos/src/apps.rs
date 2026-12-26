//! The Mac's apps, for the ones links come from.

use objc2::rc::autoreleasepool;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::NSString;

/// An app: its bundle ID and the name it goes by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppName {
    pub id: String,
    pub name: String,
}

/// Apps people open links from, offered when they are installed.
const LIKELY: &[&str] = &[
    "com.apple.mail",
    "com.apple.MobileSMS",
    "com.apple.Notes",
    "com.apple.iCal",
    "com.apple.reminders",
    "com.apple.Terminal",
    "com.tinyspeck.slackmacgap",
    "com.hnc.Discord",
    "com.microsoft.teams2",
    "com.microsoft.Outlook",
    "com.readdle.SparkDesktop",
    "net.whatsapp.WhatsApp",
    "ru.keepcoder.Telegram",
    "org.whispersystems.signal-desktop",
    "us.zoom.xos",
    "notion.id",
    "md.obsidian",
    "com.linear",
    "com.figma.Desktop",
    "com.microsoft.VSCode",
    "com.apple.dt.Xcode",
    "com.googlecode.iterm2",
    "com.culturedcode.ThingsMac",
    "com.raycast.macos",
];

/// An app's name as Finder shows it.
///
/// # Safety
///
/// `url` is a live file URL.
unsafe fn name_at(url: &AnyObject) -> Option<String> {
    // SAFETY: The default file manager and the URL's path, both checked for
    // nil, take part in one call that returns a string.
    unsafe {
        let path: *mut NSString = msg_send![url, path];
        let path = path.as_ref()?;
        let files: *mut AnyObject = msg_send![class!(NSFileManager), defaultManager];
        let name: *mut NSString = msg_send![files, displayNameAtPath: path];
        let name = name.as_ref()?.to_string();
        Some(name.strip_suffix(".app").unwrap_or(&name).to_owned()).filter(|name| !name.is_empty())
    }
}

/// The bundle at `url`, as an app.
///
/// # Safety
///
/// `url` is a live file URL.
unsafe fn app_at(url: &AnyObject) -> Option<AppName> {
    // SAFETY: `bundleWithURL:` and `bundleIdentifier` return nil when they
    // have nothing, which is checked.
    unsafe {
        let bundle: *mut AnyObject = msg_send![class!(NSBundle), bundleWithURL: url];
        let id: *mut NSString = msg_send![bundle.as_ref()?, bundleIdentifier];
        Some(AppName { id: id.as_ref()?.to_string(), name: name_at(url)? })
    }
}

/// The likely apps that are installed and the ones running with windows of
/// their own, by name, without Merlin.
pub fn link_apps() -> Vec<AppName> {
    let mut apps: Vec<AppName> = autoreleasepool(|_| {
        // SAFETY: Messages to the shared workspace, its array of running
        // apps and the main bundle, with the types those methods take; nil
        // results are checked and everything lives in this pool.
        unsafe {
            let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
            let main: *mut AnyObject = msg_send![class!(NSBundle), mainBundle];
            let me: *mut NSString = msg_send![main, bundleIdentifier];
            let me = me.as_ref().map(|id| id.to_string());
            let mut apps: Vec<AppName> = LIKELY
                .iter()
                .filter_map(|id| {
                    let id = NSString::from_str(id);
                    let url: *mut AnyObject = msg_send![workspace, URLForApplicationWithBundleIdentifier: &*id];
                    app_at(url.as_ref()?)
                })
                .collect();
            let running: *mut AnyObject = msg_send![workspace, runningApplications];
            let count: usize = if running.is_null() { 0 } else { msg_send![running, count] };
            for index in 0..count {
                let app: *mut AnyObject = msg_send![running, objectAtIndex: index];
                // Regular: in the Dock, with windows.
                let policy: isize = msg_send![app, activationPolicy];
                let id: *mut NSString = msg_send![app, bundleIdentifier];
                let name: *mut NSString = msg_send![app, localizedName];
                if policy == 0
                    && let (Some(id), Some(name)) = (id.as_ref(), name.as_ref())
                {
                    apps.push(AppName { id: id.to_string(), name: name.to_string() });
                }
            }
            apps.retain(|app| Some(&app.id) != me.as_ref());
            apps
        }
    });
    tidy(&mut apps);
    apps
}

fn tidy(apps: &mut Vec<AppName>) {
    apps.sort_by_key(|app| (app.name.to_lowercase(), app.id.to_lowercase()));
    apps.dedup_by(|a, b| a.id.eq_ignore_ascii_case(&b.id));
}

/// Asks for an app, starting in Applications; `None` when cancelled.
pub fn choose_app() -> Option<AppName> {
    autoreleasepool(|_| {
        let (kind, folder) = (NSString::from_str("com.apple.application-bundle"), NSString::from_str("/Applications"));
        let (prompt, message) = (NSString::from_str("Choose"), NSString::from_str("Choose the app links come from."));
        // SAFETY: An open panel made, set up and run modally on the main
        // thread, where Settings asks; the content type, URLs and result are
        // checked for nil before they are used.
        unsafe {
            let panel: *mut AnyObject = msg_send![class!(NSOpenPanel), openPanel];
            let panel = panel.as_ref()?;
            let kind: *mut AnyObject = msg_send![class!(UTType), typeWithIdentifier: &*kind];
            if !kind.is_null() {
                let kinds: *mut AnyObject = msg_send![class!(NSArray), arrayWithObject: kind];
                let () = msg_send![panel, setAllowedContentTypes: kinds];
            }
            let folder: *mut AnyObject = msg_send![class!(NSURL), fileURLWithPath: &*folder, isDirectory: Bool::YES];
            let () = msg_send![panel, setDirectoryURL: folder];
            let () = msg_send![panel, setPrompt: &*prompt];
            let () = msg_send![panel, setMessage: &*message];
            let () = msg_send![panel, setCanChooseDirectories: Bool::NO];
            let () = msg_send![panel, setAllowsMultipleSelection: Bool::NO];
            let response: isize = msg_send![panel, runModal];
            if response != 1 {
                return None;
            }
            let url: *mut AnyObject = msg_send![panel, URL];
            app_at(url.as_ref()?)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_are_listed_once_by_name() {
        let app = |id: &str, name: &str| AppName { id: id.into(), name: name.into() };
        let mut apps = vec![app("b", "zed"), app("com.a", "Mail"), app("COM.A", "Mail"), app("c", "Chat")];
        tidy(&mut apps);
        assert_eq!(apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Chat", "Mail", "zed"]);
    }

    #[test]
    fn an_installed_app_is_found_by_its_name() {
        let apps = link_apps();
        assert!(apps.iter().any(|app| app.id == "com.apple.Terminal" && !app.name.ends_with(".app")), "{apps:?}");
    }
}

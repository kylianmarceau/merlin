//! The shell's preferences, shared by every window (`state/shellPrefs.ts`,
//! `state/shellPrefsStorage.ts`): loaded from user defaults once, changed
//! for every window at once, and saved with defaults never written.
//! Windows follow changes with `cx.observe_global::<Prefs>`.

#![allow(dead_code, reason = "the window's views call the rest as phase 3 ports them")]

use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, Global};
use merlin_protocol::{Answer, Preferences, Request};
use merlin_state::engines::{PageEngine, SiteEngines};
use merlin_state::favourite_folders::FavouriteFolder;
use merlin_state::prefs::{SimpleKey, keys};
use merlin_state::private_site_prefs::{SitePrefsChange, change_private_site_prefs};
use merlin_state::spaces::Space;
use merlin_state::{PreferenceStore, ShellPrefs};

use crate::engine::Engine;
use crate::platform::UserDefaults;

/// Every window's preferences. Cloning the `Arc` is how a window reads them
/// without holding the app.
#[derive(Debug)]
pub struct Prefs(pub Arc<ShellPrefs>);

impl Global for Prefs {}

/// Chromium shares Control-Tab order and automatic Picture in Picture
/// across spaces. Read both on startup so the first keystroke needs no
/// settings request, then follow Settings' confirmed changes.
struct BrowserPrefs {
    recent_tabs_first: bool,
}

impl Global for BrowserPrefs {}

pub fn load_browser_prefs(engine: &Rc<Engine>, cx: &mut App) {
    if cx.has_global::<BrowserPrefs>() {
        return;
    }
    cx.set_global(BrowserPrefs { recent_tabs_first: true });
    let answer = engine.request(&Request::SettingsGet {}, cx);
    cx.spawn(async move |cx| {
        let answer = answer.await;
        cx.update(|cx| match answer {
            Ok(Answer::Preferences(p)) => follow_browser_prefs(&p, cx),
            _ => {
                // Retry when the next window opens.
                cx.remove_global::<BrowserPrefs>();
            }
        });
    })
    .detach();
}

pub fn follow_browser_prefs(prefs: &Preferences, cx: &mut App) {
    cx.set_global(BrowserPrefs { recent_tabs_first: prefs.ctrl_tab == "recent" });
    crate::webkit::follow_auto_pip(prefs.auto_pip);
}

pub fn recent_tabs_first(cx: &App) -> bool {
    cx.try_global::<BrowserPrefs>().is_none_or(|p| p.recent_tabs_first)
}

/// Reads the saved preferences once, at boot.
pub fn install(cx: &mut App) {
    cx.set_global(Prefs(Arc::new(ShellPrefs::load(&UserDefaults))));
}

/// The preferences as they are now.
pub fn get(cx: &App) -> Arc<ShellPrefs> {
    cx.try_global::<Prefs>().map_or_else(|| Arc::new(ShellPrefs::default()), |prefs| prefs.0.clone())
}

fn change(cx: &mut App, edit: impl FnOnce(&mut ShellPrefs)) {
    let mut next = (*get(cx)).clone();
    edit(&mut next);
    cx.set_global(Prefs(Arc::new(next)));
}

/// Shows a value in every window without saving it, while it is being
/// dragged (the sidebar's width); [`set`] saves it.
pub fn preview(cx: &mut App, edit: impl FnOnce(&mut ShellPrefs)) {
    change(cx, edit);
}

/// Changes one simple preference in every window and saves it.
pub fn set(cx: &mut App, key: SimpleKey, edit: impl FnOnce(&mut ShellPrefs)) {
    change(cx, edit);
    get(cx).save_simple(key, &UserDefaults);
}

pub fn set_protected_video_in_webkit(cx: &mut App, on: bool) {
    change(cx, |prefs| prefs.protected_video_in_webkit = on);
    UserDefaults.write(keys::PROTECTED_VIDEO_IN_WEBKIT, (!on).then_some("off"));
}

/// Remembers which engine shows a site (an origin), or forgets the choice
/// with `None`. A private session's choice stays in this process.
pub fn set_site_engine(cx: &mut App, site: &str, engine: Option<PageEngine>, session: Option<&str>) {
    let mut engines = merlin_state::private_site_prefs::site_prefs(&get(cx), session).site_engines;
    match engine {
        Some(engine) => {
            engines.insert(site.to_owned(), engine);
        }
        None => {
            engines.remove(site);
        }
    }
    set_site_engines(cx, engines, session);
}

pub fn set_site_engines(cx: &mut App, engines: SiteEngines, session: Option<&str>) {
    if let Some(session) = session {
        let change = SitePrefsChange { site_engines: Some(engines), favourite_folders: None };
        self::change(cx, |prefs| prefs.private_sessions = change_private_site_prefs(&prefs.private_sessions, session, change));
        return;
    }
    change(cx, |prefs| prefs.site_engines = engines);
    UserDefaults.write(keys::SITE_ENGINES, get(cx).encode_site_engines().as_deref());
}

/// Saves the favourite folders for every window; none saves nothing.
pub fn set_favourite_folders(cx: &mut App, folders: Vec<FavouriteFolder>, session: Option<&str>) {
    if let Some(session) = session {
        let change = SitePrefsChange { favourite_folders: Some(folders), site_engines: None };
        self::change(cx, |prefs| prefs.private_sessions = change_private_site_prefs(&prefs.private_sessions, session, change));
        return;
    }
    change(cx, |prefs| prefs.favourite_folders = folders);
    UserDefaults.write(keys::FAVOURITE_FOLDERS, get(cx).encode_favourite_folders().as_deref());
}

/// Saves the open and closed spaces for every window.
pub fn set_spaces(cx: &mut App, spaces: Vec<Space>, closed: Option<Vec<Space>>) {
    change(cx, |prefs| {
        prefs.spaces = spaces;
        if let Some(closed) = closed {
            prefs.closed_spaces = closed;
        }
    });
    UserDefaults.write(keys::SPACES, Some(&get(cx).encode_spaces()));
}

/// Follows a change another process (or Chromium) made to a saved key.
pub fn reread(cx: &mut App, key: &str) {
    let raw = UserDefaults.read(key);
    change(cx, |prefs| prefs.reread(key, raw.as_deref()));
}

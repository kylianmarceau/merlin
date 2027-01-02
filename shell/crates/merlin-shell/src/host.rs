//! What Chromium calls (`MerlinShellAPI`): a GPUI interface per window.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use gpui::{App, AppContext as _, WindowBackgroundAppearance, WindowOptions};
use merlin_abi::{OwnedRoot, ShellHost, WebKitDataReply};
use merlin_macos::floating::{self, ScreenPlace};
use merlin_macos::root::{HostWindow, RootView};

use crate::browser_window::BrowserWindow;
use crate::gpui_app::{self, Windows};

/// The shell: one root view per browser window.
pub struct Shell {
    state: Rc<State>,
}

thread_local! {
    /// Each window's root view, by Chromium's window ID.
    static ROOTS: RefCell<HashMap<String, RootView>> = RefCell::new(HashMap::new());
    /// Where the window Chromium is making is to be, and the one that came.
    static EXPECTED: Cell<Option<ScreenPlace>> = const { Cell::new(None) };
    static MADE: RefCell<Option<Made>> = const { RefCell::new(None) };
    /// The one that is to stay unseen though it has drawn.
    static HELD: RefCell<Option<Made>> = const { RefCell::new(None) };
}

/// A browser window made behind something that shows already, which keeps it
/// from being seen until it lies over all of it.
#[derive(Clone, Debug)]
pub struct Made {
    pub id: String,
    host: HostWindow,
}

impl Made {
    pub fn set_seen(&self, seen: bool) {
        HELD.set((!seen).then(|| self.clone()));
        floating::set_seen(self.host, seen);
    }

    pub fn has_keyboard(&self) -> bool {
        floating::has_keyboard(self.host)
    }

    /// Gives it the keyboard.
    pub fn bring_forward(&self) {
        floating::bring_forward(self.host);
    }

    pub fn close(&self) {
        floating::close(self.host);
    }
}

/// Runs `make`, which has Chromium make a window, and puts that one at
/// `place`. Chromium asks for its interface before it shows it, and keeps it
/// unseen until that has drawn, so it never shows anywhere else.
pub fn made_at(place: Option<ScreenPlace>, make: impl FnOnce() -> bool) -> (bool, Option<Made>) {
    EXPECTED.set(place);
    let done = make();
    EXPECTED.set(None);
    (done, MADE.take())
}

/// Tells Chromium that `window_id`'s interface has drawn, so it shows it.
pub fn content_appeared(window_id: &str) {
    ROOTS.with_borrow(|roots| {
        if let Some(root) = roots.get(window_id) {
            root.announce_content_appeared();
        }
    });
    // Chromium has just let it be seen, and nothing has reached the screen yet.
    HELD.with_borrow(|held| {
        if let Some(held) = held.as_ref().filter(|held| held.id == window_id) {
            floating::set_seen(held.host, false);
        }
    });
}

#[derive(Default)]
struct State {
    /// Chromium's event stream, opened with GPUI.
    subscription: RefCell<Option<merlin_abi::Subscription>>,
}

impl Shell {
    pub fn new() -> Self {
        Self { state: Rc::new(State::default()) }
    }
}

impl State {
    /// The root view of `window_id` is in `window`: show the interface there.
    fn window_ready(self: &Rc<Self>, window_id: &str, host: HostWindow) {
        let Some(view) = ROOTS.with_borrow(|roots| roots.get(window_id).map(RootView::raw)) else {
            return;
        };
        let window_id = window_id.to_owned();
        let compact = EXPECTED.take().map(|place| {
            floating::put(host, place);
            MADE.set(Some(Made { id: window_id.clone(), host }));
        });
        let open = move |cx: &mut App| open_window(window_id, host, view, compact.is_some(), cx);
        if gpui_app::booted() {
            gpui_app::later(open);
        } else {
            // Subscribe before the first window reads its snapshot, so no
            // change between the two is lost.
            if let Some(engine) = merlin_abi::engine() {
                *self.subscription.borrow_mut() = Some(engine.subscribe(gpui_app::receive));
            }
            gpui_app::boot(open);
        }
    }
}

fn open_window(window_id: String, host: HostWindow, view: merlin_abi::RawView, compact: bool, cx: &mut App) {
    if cx.global::<Windows>().0.contains_key(&window_id) {
        return;
    }
    let options = WindowOptions {
        host_window: Some(host.gpui_handle(view)),
        window_background: WindowBackgroundAppearance::Transparent,
        focus: false,
        show: false,
        ..Default::default()
    };
    let id = window_id.clone();
    let opened = cx.open_window(options, move |window, cx| {
        cx.new(|cx| {
            let view = BrowserWindow::new(id, host, window, cx);
            view.model.update(cx, |model, _| model.compact = compact);
            view
        })
    });
    match opened {
        Ok(handle) => {
            merlin_macos::input::route_through_gpui(host);
            let entity = handle.entity(cx).map(|entity| entity.downgrade());
            if let Ok(entity) = entity {
                cx.global_mut::<Windows>().0.insert(window_id, (handle.into(), entity));
            }
        }
        Err(error) => log::error!("couldn't open the interface of window {window_id}: {error:#}"),
    }
}

impl ShellHost for Shell {
    fn create_root(&self, window_id: &str) -> Option<OwnedRoot> {
        crate::trace::mark("root-start");
        let state: Weak<State> = Rc::downgrade(&self.state);
        let id = window_id.to_owned();
        let root = RootView::new(move |window| {
            if let (Some(window), Some(state)) = (window, state.upgrade()) {
                state.window_ready(&id, window);
            }
        });
        let retained = root.retained_for_chromium();
        if let Some(old) = ROOTS.with_borrow_mut(|roots| roots.insert(window_id.to_owned(), root)) {
            old.forget_callback();
        }
        crate::trace::mark("root-created");
        Some(retained)
    }

    fn release_root(&self, root: OwnedRoot) {
        let released = root.view();
        let window_id = ROOTS.with_borrow_mut(|roots| {
            let id = roots.iter().find(|(_, view)| view.raw() == released).map(|(id, _)| id.clone());
            if let Some(view) = id.as_ref().and_then(|id| roots.remove(id)) {
                view.forget_callback();
            }
            id
        });
        merlin_macos::root::release_root(root);
        if let Some(window_id) = window_id.filter(|_| gpui_app::booted()) {
            gpui_app::later(move |cx| {
                crate::webkit::detach(&window_id, cx);
                crate::pinned_links::forget(&window_id);
                let Some((handle, _)) = cx.global_mut::<Windows>().0.remove(&window_id) else {
                    return;
                };
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            });
        }
    }

    fn shutdown(&self) {
        self.state.subscription.borrow_mut().take();
    }

    fn prewarm(&self) {
        // Off, as in the React host unless MERLIN_PREWARM=1: starting early
        // delayed the first page without showing the window sooner. GPUI
        // starts with the first window.
    }

    fn clear_webkit_data(&self, json: &str, done: WebKitDataReply) {
        merlin_macos::webkit::clear(json, move |error| done.finish(error.as_deref()));
    }

    /// Links can come before the first window, so this reads what is saved
    /// rather than what the windows share.
    fn route_link(&self, json: &str) -> String {
        let question: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
        let word = |key: &str| question.get(key).and_then(serde_json::Value::as_str).unwrap_or_default();
        let prefs = merlin_state::ShellPrefs::load(&crate::platform::UserDefaults);
        let routing = merlin_state::link_rules::Routing {
            rules: &prefs.link_rules,
            rest: prefs.external_links,
            inside: prefs.link_rules_inside,
            spaces: &prefs.spaces,
            leaves_pin: crate::pinned_links::leaves(word("tab"), word("page"), word("url")),
        };
        merlin_state::link_rules::route(&question, &routing).to_string()
    }

    fn reload(&self, reason: &str) {
        log::info!("reloading Merlin's interface: {reason}");
        if gpui_app::booted() {
            gpui_app::later(crate::recovery::rebuild_every_window);
        }
    }
}

/// Puts every window's root view in `appearance`, so AppKit draws native
/// menus and input-method windows to match the shell.
pub fn set_root_appearance(appearance: merlin_macos::root::Appearance) {
    ROOTS.with_borrow(|roots| {
        for root in roots.values() {
            root.set_appearance(appearance);
        }
    });
}

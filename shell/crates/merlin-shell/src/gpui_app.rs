//! GPUI, attached to Chromium's run loop.
//!
//! Chromium owns `NSApplication` and the UI run loop; GPUI is started with
//! the first window's interface and never runs a loop of its own. Chromium
//! calls into the shell (`create_root`, engine events) from its own stack,
//! which can be inside GPUI's own event handling when a GPUI click made the
//! call that led there. GPUI's app state can't be entered twice, so every
//! such call is deferred to the next turn of the run loop with [`later`].

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::mem::ManuallyDrop;

use gpui::{AnyWindowHandle, App, ApplicationHandle, AsyncApp, ForegroundExecutor, Global, WeakEntity};
use merlin_protocol::EngineEvent;

use crate::browser_window::BrowserWindow;

struct Gpui {
    _handle: ApplicationHandle,
    app: AsyncApp,
    executor: ForegroundExecutor,
}

thread_local! {
    // Never dropped: a panic while the thread's storage is torn down at exit
    // aborts, which reported a normal quit as a crash.
    static GPUI: ManuallyDrop<OnceCell<Gpui>> = const { ManuallyDrop::new(OnceCell::new()) };
    static EVENTS: RefCell<EventQueue> = RefCell::new(EventQueue::default());
}

/// Whether GPUI has started.
pub fn booted() -> bool {
    GPUI.with(|gpui| gpui.get().is_some())
}

/// Starts GPUI, attached to the running `NSApplication`, and runs
/// `on_launch` in it at once. Does nothing once started.
pub fn boot(on_launch: impl FnOnce(&mut App) + 'static) {
    if booted() {
        return;
    }
    crate::trace::mark("gpui-start");
    // A test instance runs in the background, behind whatever else is on
    // screen; its windows draw anyway, as the React shell's did, so the
    // e2e suite can see them draw and fail.
    if std::env::args().any(|arg| arg == "--merlin-test-shell-api") {
        gpui::frame_tap::set_draw_hidden_windows(true);
    }
    let handle = gpui_platform::attached_macos_application().run_embedded(|cx| {
        if std::env::var_os("MERLIN_STARTUP_TRACE").is_some() {
            gpui::frame_tap::on_first_present(|| crate::trace::mark("first-present-callback"));
            let first_key = std::sync::Once::new();
            cx.observe_keystrokes(move |_, _, _| first_key.call_once(|| crate::trace::mark("first-shell-key"))).detach();
        }
        crate::recovery::install_hook();
        merlin_macos::input::on_panic(crate::recovery::failed_outside_drawing);
        gpui::on_handler_panic(|payload| {
            crate::recovery::failed_outside_drawing(merlin_macos::input::panic_message(payload.as_ref()));
        });
        merlin_ui::field::bind_keys(cx);
        merlin_ui::icon::install_symbols(crate::platform::draw_symbol, cx);
        merlin_ui::menu::install_menus(crate::platform::show_menu, cx);
        merlin_ui::feel::install_ticks(crate::platform::tick_trackpad, cx);
        cx.set_global(Windows::default());
        crate::prefs::install(cx);
        crate::look::install(cx);
        crate::app_icon::restore();
        crate::webkit::install(cx);
        crate::updates::install_global(cx);
        crate::compact::install(cx);
        crate::notices::install(cx);
        on_launch(cx);
        if let Some(path) = std::env::var_os("MERLIN_GPUI_STATE") {
            match std::env::var_os("MERLIN_GPUI_STATE_REQUEST") {
                Some(pipe) => write_state_on_request(path.into(), pipe.into(), cx),
                None => write_state_every_second(path.into(), cx),
            }
        }
        if std::env::var_os("MERLIN_GPUI_GALLERY").is_some_and(|v| v == "1") {
            open_gallery(cx);
        }
    });
    let app = handle.to_async();
    let executor = app.foreground_executor().clone();
    GPUI.with(|gpui| {
        let _ = gpui.set(Gpui { _handle: handle, app, executor });
    });
    crate::trace::mark("gpui-started");
}

/// A window of every primitive in light and dark, for comparing them with
/// the React shell's (`MERLIN_GPUI_GALLERY=1`).
fn open_gallery(cx: &mut App) {
    let options = gpui::WindowOptions {
        titlebar: Some(gpui::TitlebarOptions { title: Some("Merlin Gallery".into()), ..Default::default() }),
        ..Default::default()
    };
    if let Err(error) = cx.open_window(options, |_, cx| gpui::AppContext::new(cx, merlin_ui::gallery::Gallery::new)) {
        log::error!("the gallery didn't open: {error:#}");
    }
}

/// Runs `work` in GPUI on the next turn of the run loop. A panic in it
/// recovers as one outside drawing does ([`crate::recovery`]).
pub fn later(work: impl FnOnce(&mut App) + 'static) {
    GPUI.with(|gpui| {
        let Some(gpui) = gpui.get() else {
            log::error!("GPUI work was dropped: GPUI hasn't started");
            return;
        };
        let app = gpui.app.clone();
        gpui.executor.spawn(async move { app.update(work) }).detach();
    });
}

/// The browser windows GPUI shows, by Chromium's window ID.
#[derive(Default)]
pub struct Windows(pub HashMap<String, (AnyWindowHandle, WeakEntity<BrowserWindow>)>);

impl Global for Windows {}

/// Engine events waiting for the next turn, with each window's snapshots
/// coalesced to the latest (at most one a frame reaches the interface).
#[derive(Default)]
struct EventQueue {
    events: Vec<EngineEvent>,
    scheduled: bool,
}

/// Takes an engine event's JSON from Chromium's callback.
pub fn receive(json: &str) {
    let event = match EngineEvent::from_browser_json(json) {
        Ok(event) => event,
        Err(error) => {
            log::warn!("an engine event didn't parse: {error}");
            return;
        }
    };
    if let EngineEvent::WindowClosing { window_id } = &event {
        // On the next turn there is no browser left to tell.
        crate::library::window_closes(window_id);
        return;
    }
    let schedule = EVENTS.with_borrow_mut(|queue| {
        // Only a full snapshot can replace its predecessors. A tab update
        // depends on the preceding delivery even if they arrive together.
        if let EngineEvent::Snapshot { snapshot } = &event
            && snapshot.tab_update.is_none()
        {
            queue.events.retain(
                |queued| !matches!(queued, EngineEvent::Snapshot { snapshot: old } if old.window_id == snapshot.window_id),
            );
        }
        queue.events.push(event);
        !std::mem::replace(&mut queue.scheduled, true)
    });
    if schedule {
        later(deliver);
    }
}

fn deliver(cx: &mut App) {
    let events = EVENTS.with_borrow_mut(|queue| {
        queue.scheduled = false;
        std::mem::take(&mut queue.events)
    });
    for event in events {
        // The compact window's field belongs to no browser window.
        if event.window_id().is_empty() {
            crate::compact::receive(event, cx);
            continue;
        }
        let Some((handle, view)) = cx.global::<Windows>().0.get(event.window_id()).cloned() else {
            continue;
        };
        let Some(view) = view.upgrade() else {
            continue;
        };
        let _ = handle.update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.handle_event(event, window, cx));
        });
    }
}

/// `MERLIN_GPUI_STATE_REQUEST=<named pipe>` beside `MERLIN_GPUI_STATE`:
/// the account is written each time something writes to the pipe, and the
/// app is not woken otherwise, so a benchmark reads it as it is when nothing
/// wakes it.
fn write_state_on_request(path: std::path::PathBuf, pipe: std::path::PathBuf, cx: &mut App) {
    let (requests, mut requested) = futures::channel::mpsc::unbounded::<()>();
    let reader = std::thread::Builder::new().name("gpui-state-requests".into()).spawn(move || {
        use std::io::Read;
        // Opening a named pipe blocks until a writer opens it; its end of
        // file comes when the writer closes it.
        while let Ok(mut file) = std::fs::File::open(&pipe) {
            let mut sink = Vec::new();
            if file.read_to_end(&mut sink).is_err() || requests.unbounded_send(()).is_err() {
                return;
            }
        }
    });
    if let Err(error) = reader {
        log::error!("GPUI's state requests can't be read: {error}");
        return;
    }
    cx.spawn(async move |cx| {
        use futures::StreamExt;
        while requested.next().await.is_some() {
            write_state(&path, cx.update(|cx| cx.debug_state()));
        }
    })
    .detach();
}

fn write_state(path: &std::path::Path, state: serde_json::Value) {
    let text = serde_json::to_string_pretty(&state).unwrap_or_default();
    let temporary = path.with_extension("tmp");
    if std::fs::write(&temporary, text).is_ok() {
        std::fs::rename(&temporary, path).ok();
    }
}

/// `MERLIN_GPUI_STATE=<file>`: GPUI's own account of its windows (their
/// frames, drawables and presents), written once a second, so a benchmark
/// can say why a window holds the memory it does.
fn write_state_every_second(path: std::path::PathBuf, cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(merlin_theme::motion::duration::STATE_REPORT).await;
            write_state(&path, cx.update(|cx| cx.debug_state()));
        }
    })
    .detach();
}

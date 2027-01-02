//! Tabs the shell shows in WebKit (`state/webkit.ts`): the rules in
//! `merlin_state::webkit_model` run against Chromium's snapshots and the
//! native WebKit pages (`merlin_macos::webkit`). One record per tab for the
//! whole app; each window draws its own tabs' records over its snapshot.
//! Chromium keeps owning the tabs; a record only says what WebKit shows.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{App, Context, Entity, Global, WeakEntity};
use merlin_macos::webkit as native;
use merlin_protocol::calls::{Call, EngineOverlay};
use merlin_protocol::types::FindState;
use merlin_protocol::validate::Answer;
use merlin_protocol::vocabulary::TabCapture;
use merlin_protocol::{Request, Snapshot};
use merlin_state::engines::{PageEngine, site_of};
use merlin_state::private_site_prefs::private_session;
use merlin_state::webkit_model::{
    BackgroundAge, LEAVE_TIMEOUT_MS, Leave, OverlayCache, Step, WebKitTab, back_leaves_webkit, can_sleep_page, decide_visible,
    engine_overlay, icon_key, overlay_snapshot, routing, stays_in_webkit,
};

use merlin_ui::menu::{MenuItem, show_menu};

use crate::model::WindowModel;
use crate::prefs;

/// The pages, shared with each window's snapshot overlay.
type Pages = Rc<RefCell<HashMap<String, Arc<WebKitTab>>>>;

/// A closed tab's page goes once no window has had the tab for this long
/// (a tab moving between windows leaves one first).
const CLOSED_TAB_GRACE: Duration = merlin_theme::motion::duration::CLOSED_TAB_GRACE;
/// Chromium may send nothing more while the shell waits on it.
const RECHECK_SLACK_MS: f64 = 100.0;

#[derive(Default)]
struct WebKit {
    pages: Pages,
    windows: HashMap<String, WeakEntity<WindowModel>>,
    /// What Chromium was last told each WebKit tab shows, and its window.
    told: HashMap<String, (String, String, String)>,
    /// Restored tabs whose WebKit page now loads in Chromium.
    declined: HashSet<String>,
    pending_sleep: HashSet<String>,
    background: HashMap<String, BackgroundAge>,
    trimming: bool,
    /// Each private window's registered space data.
    private: HashMap<String, String>,
    refresh_queued: bool,
    prune_queued: bool,
    awaiting_owner: HashSet<String>,
}

impl Global for WebKit {}

/// The tab's WebKit record, if it shows WebKit.
pub fn tab(tab_id: &str, cx: &App) -> Option<Arc<WebKitTab>> {
    cx.try_global::<WebKit>()?.pages.borrow().get(tab_id).cloned()
}

/// Listens to WebKit's pages. Call once, when GPUI starts.
pub fn install(cx: &mut App) {
    cx.set_global(WebKit::default());
    native::listen(|name, body| {
        let (name, body) = (name.to_owned(), body.to_owned());
        crate::gpui_app::later(move |cx| on_page_event(&name, &body, cx));
    });
    native::ask_where_links_open(crate::pinned_links::leaves);
}

/// Connects a window: its snapshot shows its WebKit tabs, and its tabs
/// move to WebKit when they reach a WebKit site.
pub fn attach(model: &mut WindowModel, cx: &mut Context<WindowModel>) {
    let shared = cx.global::<WebKit>().pages.clone();
    let cache = RefCell::new(OverlayCache::default());
    model.store_mut().set_overlay(Box::new(move |snapshot| {
        overlay_snapshot(snapshot, &shared.borrow(), &mut cache.borrow_mut()).map_or_else(|| snapshot.clone(), Arc::new)
    }));
    let window_id = model.window_id().to_owned();
    let me = cx.entity().downgrade();
    cx.global_mut::<WebKit>().windows.insert(window_id, me);
}

/// A window closed: its private session lets go, and its tabs' pages close
/// unless another window has them.
pub fn detach(window_id: &str, cx: &mut App) {
    if !cx.has_global::<WebKit>() {
        return;
    }
    let state = cx.global_mut::<WebKit>();
    state.windows.remove(window_id);
    if let Some(data) = state.private.remove(window_id) {
        native::private_window(window_id, false, &data);
    }
    prune_later(cx);
}

/// Tells WebKit's pages Settings › General › Automatic Picture in Picture;
/// `None`: not offered here.
pub fn follow_auto_pip(on: Option<bool>) {
    if let Some(on) = on {
        native::auto_pip(on);
    }
}

/// The space data a window's WebKit pages keep their sign-ins in.
fn webkit_data(snapshot: &Snapshot) -> String {
    let data = if snapshot.private { snapshot.private_data.clone() } else { snapshot.data.clone() };
    data.filter(|d| !d.is_empty()).unwrap_or_else(|| "Default".to_owned())
}

fn set(tab_id: &str, record: WebKitTab, cx: &mut App) {
    let pages = &cx.global::<WebKit>().pages;
    if pages.borrow().get(tab_id).is_some_and(|old| **old == record) {
        return;
    }
    pages.borrow_mut().insert(tab_id.to_owned(), Arc::new(record));
    changed(cx);
}

fn patch(tab_id: &str, change: impl FnOnce(&mut WebKitTab), cx: &mut App) {
    let Some(mut record) = tab(tab_id, cx).map(|r| (*r).clone()) else { return };
    change(&mut record);
    set(tab_id, record, cx);
}

/// The tab shows Chromium's page again; WebKit's page and its media stop.
fn remove(tab_id: &str, cx: &mut App) {
    if cx.global::<WebKit>().pages.borrow_mut().remove(tab_id).is_none() {
        return;
    }
    cx.global_mut::<WebKit>().background.remove(tab_id);
    cx.global_mut::<WebKit>().awaiting_owner.remove(tab_id);
    native::close(tab_id);
    changed(cx);
}

/// The pages changed: every window shows them, after the current update.
fn changed(cx: &mut App) {
    if std::mem::replace(&mut cx.global_mut::<WebKit>().refresh_queued, true) {
        return;
    }
    cx.defer(|cx| {
        cx.global_mut::<WebKit>().refresh_queued = false;
        let windows: Vec<Entity<WindowModel>> = cx.global::<WebKit>().windows.values().filter_map(WeakEntity::upgrade).collect();
        for model in windows {
            model.update(cx, |model, cx| {
                model.refresh_overlay(&prefs::get(cx), cx);
                show_icons(model, cx);
            });
        }
        tell_chromium(cx);
    });
}

/// WebKit's icons, under the favicon keys its tabs show.
fn show_icons(model: &mut WindowModel, cx: &mut Context<WindowModel>) {
    let pages = cx.global::<WebKit>().pages.clone();
    for wk in pages.borrow().values() {
        if wk.window_id != model.window_id() {
            continue;
        }
        if let (Some(key), Some(icon)) = (&wk.favicon_key, &wk.favicon)
            && !model.state().favicons.contains_key(key)
        {
            model.remember_favicon(key, icon, cx);
        }
    }
}

/// Tells Chromium what each WebKit tab shows, so bookmarks, workspaces,
/// browserctl and session restore use WebKit's page rather than its own
/// hidden one; and when a tab shows Chromium's page again.
fn tell_chromium(cx: &mut App) {
    let mut calls: Vec<(String, String, Option<EngineOverlay>)> = Vec::new();
    {
        let state = cx.global_mut::<WebKit>();
        let all = state.pages.borrow();
        for (tab_id, wk) in all.iter() {
            let Some((url, title)) = engine_overlay(Some(wk)) else { continue };
            if state.told.get(tab_id).is_some_and(|(u, t, w)| u == url && t == title && *w == wk.window_id)
                || !state.windows.contains_key(&wk.window_id)
            {
                continue;
            }
            state.told.insert(tab_id.clone(), (url.to_owned(), title.to_owned(), wk.window_id.clone()));
            let overlay = EngineOverlay { engine: "webkit".to_owned(), url: url.to_owned(), title: title.to_owned() };
            calls.push((wk.window_id.clone(), tab_id.clone(), Some(overlay)));
        }
        let gone: Vec<String> = state.told.keys().filter(|id| !all.contains_key(*id)).cloned().collect();
        for tab_id in gone {
            if let Some((_, _, window_id)) = state.told.remove(&tab_id) {
                calls.push((window_id, tab_id, None));
            }
        }
    }
    for (window_id, tab_id, overlay) in calls {
        // The tab may have closed; then there is nothing to tell.
        let _ = with_window(&window_id, cx, |model, _| model.engine().call(&Call::TabsSetEngineOverlay { tab_id, overlay }));
    }
}

fn with_window<R>(
    window_id: &str,
    cx: &mut App,
    work: impl FnOnce(&mut WindowModel, &mut Context<WindowModel>) -> R,
) -> Option<R> {
    let model = cx.global::<WebKit>().windows.get(window_id)?.upgrade()?;
    Some(model.update(cx, work))
}

/// Keeps a private window's WebKit session alive while it is open.
fn follow_private_window(model: &WindowModel, snapshot: &Snapshot, cx: &mut App) {
    let window_id = model.window_id();
    if !snapshot.private || cx.global::<WebKit>().private.contains_key(window_id) {
        return;
    }
    let data = webkit_data(snapshot);
    native::private_window(window_id, true, &data);
    cx.global_mut::<WebKit>().private.insert(window_id.to_owned(), data);
}

/// Applies the rules to every tab in the window's latest Chromium snapshot.
pub fn reconcile(model: &mut WindowModel, cx: &mut Context<WindowModel>) {
    if cx.try_global::<WebKit>().is_none() {
        return;
    }
    let Some(snapshot) = model.state().engine_snapshot.clone() else { return };
    follow_private_window(model, &snapshot, cx);
    let prefs = prefs::get(cx);
    if cx.global::<WebKit>().pages.borrow().is_empty() && model.chromium_routes.all_chromium(&snapshot, &prefs) {
        return;
    }
    let engine_of = routing(&snapshot, &prefs);
    let window_id = model.window_id().to_owned();
    let now = crate::settings::now_ms();
    let observed = Instant::now();
    let active_split =
        snapshot.tabs.iter().find(|t| Some(&t.id) == snapshot.active_tab_id.as_ref()).and_then(|t| t.split.clone());
    let data = webkit_data(&snapshot);
    for tab in &snapshot.tabs {
        if tab.shared_from.is_some() {
            continue;
        }
        let wk = tab_record(&tab.id, cx);
        if let Some(wk) = &wk
            && wk.window_id != window_id
        {
            let id = window_id.clone();
            patch(&tab.id, |r| r.window_id = id, cx);
        }
        let visible = Some(&tab.id) == snapshot.active_tab_id.as_ref() || (active_split.is_some() && active_split == tab.split);
        if wk.is_some() {
            let state = cx.global_mut::<WebKit>();
            if !state.awaiting_owner.is_empty() {
                state.awaiting_owner.remove(&tab.id);
            }
            let ages = &mut state.background;
            if let Some(age) = ages.get_mut(&tab.id) {
                age.observe(visible, observed);
            } else {
                ages.entry(tab.id.clone()).or_default().observe(visible, observed);
            }
        }
        if let Some(wk) = &wk
            && (wk.asleep || (wk.deferred && wk.base.as_deref() == Some(tab.url.as_str())))
        {
            if visible {
                if engine_of(&wk.url) == PageEngine::Webkit {
                    patch(
                        &tab.id,
                        |r| {
                            r.asleep = false;
                            r.deferred = false;
                            r.loading = true;
                        },
                        cx,
                    );
                    native::load(&tab.id, &wk.url, snapshot.private, &data);
                } else {
                    remove(&tab.id, cx);
                    let _ = model.engine().call(&Call::NavigationOpen { tab_id: tab.id.clone(), text: wk.url.clone() });
                }
            }
            continue;
        }
        if tab.pinned && tab.discarded == Some(true) && !visible {
            // Keep the address and icon in the pin while the page is gone.
            if wk.is_some() {
                patch(
                    &tab.id,
                    |r| {
                        r.asleep = true;
                        r.loading = false;
                        r.crashed = false;
                        r.can_go_back = false;
                        r.can_go_forward = false;
                    },
                    cx,
                );
                native::close(&tab.id);
            }
            continue;
        }
        let step = decide_visible(tab, wk.as_deref(), visible, &engine_of, now);
        match step {
            Step::None => {}
            Step::Defer => {
                set(
                    &tab.id,
                    WebKitTab {
                        url: tab.url.clone(),
                        title: tab.title.clone(),
                        deferred: true,
                        window_id: window_id.clone(),
                        ..Default::default()
                    },
                    cx,
                );
            }
            Step::Open(url) => {
                set(
                    &tab.id,
                    WebKitTab {
                        url: url.clone(),
                        title: wk.as_ref().filter(|w| w.deferred).map(|w| w.title.clone()).unwrap_or_default(),
                        loading: true,
                        window_id: window_id.clone(),
                        leaving_since: now,
                        ..Default::default()
                    },
                    cx,
                );
                // The space data's own WebKit store: its sign-ins are its own here too.
                native::load(&tab.id, &url, snapshot.private, &data);
                leave(&tab.id, cx);
            }
            Step::Settle(base) => {
                let opened = tab.opened.unwrap_or(0);
                patch(&tab.id, |r| (r.base, r.base_opened) = (Some(base), opened), cx);
            }
            Step::Leave(how) => {
                let tries = wk.as_ref().map_or(0, |w| w.leave_tries) + 1;
                patch(
                    &tab.id,
                    |r| {
                        r.leaving_since = now;
                        r.leave_tries = tries;
                    },
                    cx,
                );
                let tab_id = tab.id.clone();
                let _ = model.engine().call(&match how {
                    Leave::Back => Call::NavigationBack { tab_id },
                    Leave::Stop => Call::NavigationStop { tab_id },
                    Leave::Blank => Call::NavigationOpen { tab_id, text: "about:blank".to_owned() },
                });
                recheck_later(cx);
            }
            Step::Follow(url) => {
                native::load(&tab.id, &url, snapshot.private, &data);
                patch(
                    &tab.id,
                    |r| {
                        r.url = url;
                        r.deferred = false;
                        r.detour = false;
                        r.base = None;
                        r.leaving_since = now;
                        r.leave_tries = 0;
                    },
                    cx,
                );
                leave(&tab.id, cx);
            }
            Step::Close => remove(&tab.id, cx),
            Step::Migrate(url) => {
                remove(&tab.id, cx);
                if url != tab.url {
                    let _ = model.engine().call(&Call::NavigationOpen { tab_id: tab.id.clone(), text: url });
                }
            }
            Step::Restore { url, title } => {
                // It shows in WebKit again, over the page Chromium restored
                // behind it, which it needn't leave.
                set(
                    &tab.id,
                    WebKitTab {
                        url: url.clone(),
                        title,
                        deferred: !visible,
                        loading: visible,
                        window_id: window_id.clone(),
                        base: Some(tab.url.clone()),
                        base_opened: tab.opened.unwrap_or(0),
                        leaving_since: now,
                        ..Default::default()
                    },
                    cx,
                );
                if visible {
                    native::load(&tab.id, &url, snapshot.private, &data);
                }
            }
            Step::Decline(url) => {
                if cx.global_mut::<WebKit>().declined.insert(tab.id.clone()) {
                    let tab_id = tab.id.clone();
                    let _ = model.engine().call(&Call::TabsSetEngineOverlay { tab_id: tab_id.clone(), overlay: None });
                    let _ = model.engine().call(&Call::NavigationOpen { tab_id: tab_id.clone(), text: url });
                    cx.global_mut::<WebKit>().declined.remove(&tab_id);
                }
            }
        }
    }
    prune_later(cx);
}

fn tab_record(tab_id: &str, cx: &App) -> Option<Arc<WebKitTab>> {
    tab(tab_id, cx)
}

/// Starts moving Chromium's own tab off the site: a navigation not yet
/// committed just stops; one committed goes back once it has loaded, or to
/// a blank page in a tab that has none (`decide`'s Leave). That page waits
/// behind WebKit's, and Back on WebKit's first page shows it.
fn leave(tab_id: &str, cx: &mut App) {
    let Some(window_id) = tab(tab_id, cx).map(|wk| wk.window_id.clone()) else { return };
    let tab_id = tab_id.to_owned();
    // After this update: reading the snapshot runs the rules again.
    cx.defer(move |cx| {
        let _ = with_window(&window_id, cx, |model, cx| {
            let _ = model.engine().call(&Call::NavigationStop { tab_id });
            model.read_snapshot(cx);
        });
        recheck_later(cx);
    });
}

/// Looks again once a leave could have timed out.
fn recheck_later(cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis((LEAVE_TIMEOUT_MS + RECHECK_SLACK_MS) as u64)).await;
        cx.update(|cx| {
            let windows: Vec<Entity<WindowModel>> =
                cx.global::<WebKit>().windows.values().filter_map(WeakEntity::upgrade).collect();
            for model in windows {
                model.update(cx, reconcile);
            }
        });
    })
    .detach();
}

/// Closes the pages of tabs no window has any more.
fn prune_later(cx: &mut App) {
    if cx.global::<WebKit>().pages.borrow().is_empty() || std::mem::replace(&mut cx.global_mut::<WebKit>().prune_queued, true) {
        return;
    }
    cx.spawn(async move |cx| {
        cx.background_executor().timer(CLOSED_TAB_GRACE).await;
        cx.update(|cx| {
            cx.global_mut::<WebKit>().prune_queued = false;
            let state = cx.global::<WebKit>();
            let mut orphaned: HashSet<String> = state.pages.borrow().keys().cloned().collect();
            for model in state.windows.values().filter_map(WeakEntity::upgrade) {
                if orphaned.is_empty() {
                    break;
                }
                if let Some(snapshot) = &model.read(cx).state().engine_snapshot {
                    // Hidden windows defer peer updates. Only the owning
                    // window can keep a page alive after the transfer grace.
                    for tab in &snapshot.tabs {
                        if tab.shared_from.is_none() {
                            orphaned.remove(&tab.id);
                        }
                    }
                }
            }
            // A transfer can start just before this timer fires. Give
            // newly missing owners a full grace interval to reappear.
            let previous = std::mem::take(&mut cx.global_mut::<WebKit>().awaiting_owner);
            for tab_id in orphaned {
                if previous.contains(&tab_id) {
                    remove(&tab_id, cx);
                } else {
                    cx.global_mut::<WebKit>().awaiting_owner.insert(tab_id);
                }
            }
            if !cx.global::<WebKit>().awaiting_owner.is_empty() {
                prune_later(cx);
            }
        });
    })
    .detach();
}

/// Recheck guards just before asking WebKit, since another page may have
/// taken time to answer. Ineligible tabs do not start an asynchronous check.
fn sleep_target(tab_id: &str, cx: &App) -> Option<(Entity<WindowModel>, Arc<WebKitTab>)> {
    let wk = tab(tab_id, cx)?;
    let state = cx.global::<WebKit>();
    if wk.base.is_none() || wk.deferred || wk.asleep || state.pending_sleep.contains(tab_id) {
        return None;
    }
    let model = state.windows.get(&wk.window_id)?.upgrade()?;
    let snapshot = model.read(cx).state().engine_snapshot.as_ref()?;
    let chromium = snapshot.tabs.iter().find(|t| t.id == tab_id)?;
    can_sleep_page(chromium, snapshot.active_tab_id.as_deref(), &wk.url, wk.loading).then_some((model, wk))
}

/// Puts a background WebKit tab's page to sleep, when nothing plays in it.
fn sleep_tab(
    tab_id: &str,
    (model, wk): (Entity<WindowModel>, Arc<WebKitTab>),
    cx: &mut App,
    done: impl FnOnce(bool, &mut App) + 'static,
) {
    cx.global_mut::<WebKit>().pending_sleep.insert(tab_id.to_owned());
    let id = tab_id.to_owned();
    native::sleep(tab_id, &wk.url, move |slept| {
        crate::gpui_app::later(move |cx| {
            cx.global_mut::<WebKit>().pending_sleep.remove(&id);
            if slept && tab(&id, cx).is_some() {
                patch(
                    &id,
                    |r| {
                        r.asleep = true;
                        r.loading = false;
                    },
                    cx,
                );
                // Selection may have changed while WebKit checked playback.
                model.update(cx, reconcile);
            }
            done(slept, cx);
        });
    });
}

/// Under memory pressure, Memory Saver puts background WebKit pages to
/// sleep: one, or three when it is critical.
fn trim(critical: bool, cx: &mut App) {
    let state = cx.global::<WebKit>();
    if state.trimming || state.pages.borrow().is_empty() {
        return;
    }
    let now = Instant::now();
    let mut candidates = Vec::new();
    let mut first = None;
    {
        let pages = state.pages.borrow();
        for model in state.windows.values().filter_map(WeakEntity::upgrade) {
            first.get_or_insert_with(|| model.clone());
            let Some(snapshot) = &model.read(cx).state().engine_snapshot else { continue };
            for tab in &snapshot.tabs {
                let Some(wk) = pages.get(&tab.id) else { continue };
                if wk.deferred
                    || wk.asleep
                    || wk.base.is_none()
                    || !can_sleep_page(tab, snapshot.active_tab_id.as_deref(), &wk.url, wk.loading)
                {
                    continue;
                }
                if let Some(since) = state.background.get(&tab.id).and_then(|age| age.eligible_since(now, critical)) {
                    candidates.push((since, tab.id.clone()));
                }
            }
        }
    }
    let Some(model) = first else { return };
    if candidates.is_empty() {
        return;
    }
    candidates.sort_unstable();
    cx.global_mut::<WebKit>().trimming = true;
    // Memory Saver is Chromium's setting.
    let answer = model.read(cx).engine().clone().request(&Request::SettingsGet {}, cx);
    cx.spawn(async move |cx| {
        let answer = answer.await;
        cx.update(|cx| match answer {
            Ok(Answer::Preferences(p)) if p.memory_saver => {
                trim_next(candidates.into_iter(), if critical { 3 } else { 1 }, critical, cx)
            }
            _ => cx.global_mut::<WebKit>().trimming = false,
        });
    })
    .detach();
}

fn trim_next(mut candidates: std::vec::IntoIter<(Instant, String)>, remaining: usize, critical: bool, cx: &mut App) {
    if remaining != 0 {
        while let Some((since, next)) = candidates.next() {
            // A reactivation during an earlier asynchronous check invalidates
            // this candidate even if the user has left it again.
            let age = cx.global::<WebKit>().background.get(&next);
            if age.and_then(|a| a.eligible_since(Instant::now(), critical)) != Some(since) {
                continue;
            }
            let Some(target) = sleep_target(&next, cx) else { continue };
            return sleep_tab(&next, target, cx, move |slept, cx| {
                trim_next(candidates, if slept { remaining - 1 } else { remaining }, critical, cx)
            });
        }
    }
    cx.global_mut::<WebKit>().trimming = false;
}

/// A WebKit event's body (`pageState`, `openTab` and the rest).
#[derive(Default)]
struct Event {
    tab_id: String,
    url: String,
    title: String,
    loading: bool,
    can_go_back: bool,
    can_go_forward: bool,
    crashed: bool,
    color: Option<String>,
    surface: Option<String>,
    favicon: Option<String>,
    download: bool,
    retry: bool,
    peek: bool,
    group_link: bool,
    clicked: bool,
    down: bool,
    command: String,
    message: String,
    critical: bool,
    zoom: f64,
    secure: bool,
    muted: bool,
    media: bool,
    capture: Option<TabCapture>,
    text: String,
    matches: f64,
    ordinal: f64,
}

impl Event {
    fn parse(body: &str) -> Option<Self> {
        let body: serde_json::Value = serde_json::from_str(body).ok()?;
        let text = |key: &str| body.get(key).and_then(|v| v.as_str()).unwrap_or_default().to_owned();
        let maybe = |key: &str| body.get(key).and_then(|v| v.as_str()).map(str::to_owned);
        let flag = |key: &str| body.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
        let number = |key: &str| body.get(key).and_then(|v| v.as_f64()).unwrap_or_default();
        Some(Self {
            tab_id: text("tabId"),
            url: text("url"),
            title: text("title"),
            loading: flag("loading"),
            can_go_back: flag("canGoBack"),
            can_go_forward: flag("canGoForward"),
            crashed: flag("crashed"),
            color: maybe("color"),
            surface: maybe("surface"),
            favicon: maybe("favicon"),
            download: flag("download"),
            retry: flag("retry"),
            peek: flag("peek"),
            group_link: flag("groupLink"),
            clicked: flag("clicked"),
            down: flag("down"),
            command: text("command"),
            message: text("message"),
            critical: flag("critical"),
            zoom: number("zoom"),
            secure: flag("secure"),
            muted: flag("muted"),
            media: flag("media"),
            capture: TabCapture::parse(&text("capture")),
            text: text("text"),
            matches: number("matches"),
            ordinal: number("ordinal"),
        })
    }
}

fn on_page_event(name: &str, body: &str, cx: &mut App) {
    let Some(event) = Event::parse(body) else { return };
    if name == "memoryPressure" {
        return trim(event.critical, cx);
    }
    let tab_id = event.tab_id.clone();
    let Some(wk) = tab(&tab_id, cx) else { return };
    if wk.asleep || wk.deferred {
        return;
    }
    let window_id = wk.window_id.clone();
    match name {
        "pageState" => {
            let key = event.favicon.as_ref().map(|icon| {
                if Some(icon) == wk.favicon.as_ref()
                    && let Some(key) = &wk.favicon_key
                {
                    key.clone()
                } else {
                    icon_key(icon)
                }
            });
            let moved = !event.url.is_empty() && event.url != wk.url;
            let detour = if moved { on_detour(&wk, &event, cx) } else { wk.detour };
            patch(
                &tab_id,
                |r| {
                    if moved {
                        r.download_url = None;
                    }
                    r.detour = detour;
                    // Its matches went with the page.
                    if event.loading && !r.loading {
                        r.find = None;
                    }
                    if !event.url.is_empty() {
                        r.url = event.url;
                    }
                    r.title = event.title;
                    r.loading = event.loading;
                    r.can_go_back = event.can_go_back;
                    r.can_go_forward = event.can_go_forward;
                    r.crashed = event.crashed;
                    r.color = event.color;
                    r.surface = event.surface;
                    r.zoom = event.zoom;
                    r.secure = event.secure;
                    r.muted = event.muted;
                    r.media = event.media;
                    r.capture = event.capture;
                    r.favicon = event.favicon;
                    r.favicon_key = key;
                },
                cx,
            );
        }
        "openTab" => {
            if event.download {
                let url = (event.retry && site_of(&event.url).is_some()).then(|| event.url.clone());
                let message = if url.is_some() {
                    "Choose Retry Download in Chromium from the site menu. Chromium uses its own sign-in."
                } else {
                    "Open the site in Chromium from the site menu, then start the download there."
                };
                patch(&tab_id, |r| r.download_url = url, cx);
                let _ = with_window(&window_id, cx, |model, cx| model.show_message(message, false, cx));
            } else if event.peek || event.group_link {
                let call = if event.peek {
                    Call::TabsCreate { url: Some(event.url), opener: None, peek: Some(true), background: None }
                } else {
                    Call::TabsCreate { url: Some(event.url), opener: Some(tab_id), peek: None, background: None }
                };
                let _ = with_window(&window_id, cx, |model, cx| model.run(call, cx));
            } else {
                let _ = with_window(&window_id, cx, |model, cx| model.new_tab(Some(event.url), cx));
            }
        }
        "find" => patch(
            &tab_id,
            |r| {
                if let Some(find) = &mut r.find {
                    (find.text, find.matches, find.ordinal) = (event.text, event.matches, event.ordinal);
                }
            },
            cx,
        ),
        "linkHover" => {
            let address = merlin_state::format::display_address(&event.url);
            let _ = with_window(&window_id, cx, |model, cx| model.point_at_link(&tab_id, &address, cx));
        }
        "toolbarDirection" => patch(&tab_id, |r| r.toolbar_hidden = Some(event.down), cx),
        "pageKey" => {
            run_page_command(&tab_id, &event.command, cx);
        }
        "reopenTab" => {
            let _ = with_window(&window_id, cx, |model, cx| {
                if model.snapshot().and_then(|s| s.active_tab_id.as_deref()) == Some(tab_id.as_str()) {
                    model.run(Call::ModalCommand { text: "tabrestore".to_owned() }, cx);
                }
            });
        }
        "pageError" => {
            let _ = with_window(&window_id, cx, |model, cx| model.show_message(&event.message, true, cx));
        }
        _ => {}
    }
}

/// Whether the page went to a site of Chromium's that it is expected back from.
fn on_detour(wk: &WebKitTab, event: &Event, cx: &App) -> bool {
    let Some(model) = cx.global::<WebKit>().windows.get(&wk.window_id).and_then(WeakEntity::upgrade) else { return wk.detour };
    let Some(snapshot) = model.read(cx).state().engine_snapshot.clone() else { return wk.detour };
    routing(&snapshot, &prefs::get(cx))(&event.url) != PageEngine::Webkit && stays_in_webkit(wk, &event.url, event.clicked)
}

/// Back, Forward, Reload and Stop on a WebKit tab. False when the tab
/// isn't one, so the caller asks Chromium instead.
pub fn run_page_command(tab_id: &str, command: &str, cx: &mut App) -> bool {
    let Some(wk) = tab(tab_id, cx) else { return false };
    if command == "back" && !wk.can_go_back {
        // WebKit's first page: Back shows the page Chromium has behind it.
        if back_leaves_webkit(&wk) {
            remove(tab_id, cx);
        }
        return true;
    }
    if command == "forward" && !wk.can_go_forward {
        return true;
    }
    native::command(tab_id, command);
    true
}

/// One of the page controls on a WebKit tab, by its name in
/// WebKitPageTools.swift. False when the tab isn't one.
pub fn run_tool(tab_id: &str, tool: &str, cx: &App) -> bool {
    let there = tab(tab_id, cx).is_some_and(|wk| !wk.asleep && !wk.deferred);
    if there {
        native::command(tab_id, tool);
    }
    there
}

/// Merlin's find bar over a WebKit tab. False when the tab isn't one.
pub fn find(tab_id: &str, asked: FindAsk<'_>, cx: &mut App) -> bool {
    let Some(wk) = tab(tab_id, cx) else { return false };
    match asked {
        FindAsk::Open => {
            // Asked for again, it takes the keyboard with its words chosen.
            let last = wk.find.clone().unwrap_or(FindState {
                visible: true,
                text: String::new(),
                matches: 0.0,
                ordinal: 0.0,
                focus: 0.0,
                hops: 0.0,
                place: None,
            });
            patch(tab_id, |r| r.find = Some(FindState { focus: last.focus + 1.0, ..last }), cx);
        }
        FindAsk::Look { text, forward } => native::find(tab_id, text, forward),
        FindAsk::Close => {
            native::command(tab_id, "findClose");
            patch(tab_id, |r| r.find = None, cx);
            native::focus(tab_id);
        }
    }
    true
}

/// What the find bar asks for.
#[derive(Clone, Copy, Debug)]
pub enum FindAsk<'a> {
    Open,
    Look { text: &'a str, forward: bool },
    Close,
}

/// An address typed or chosen for a WebKit tab: a WebKit site loads in its
/// page; anything else leaves WebKit, and the caller asks Chromium. True
/// when WebKit took it.
pub fn navigate(model: &WindowModel, tab_id: &str, url: Option<&str>, cx: &mut App) -> bool {
    if tab(tab_id, cx).is_none() {
        return false;
    }
    let Some(snapshot) = model.state().engine_snapshot.clone() else { return false };
    if let Some(url) = url
        && routing(&snapshot, &prefs::get(cx))(url) == PageEngine::Webkit
    {
        native::load(tab_id, url, snapshot.private, &webkit_data(&snapshot));
        native::focus(tab_id);
        let url = url.to_owned();
        patch(tab_id, |r| (r.url, r.detour) = (url, false), cx);
        return true;
    }
    remove(tab_id, cx);
    false
}

/// Keys go to the tab's WebKit page again, after a field or a panel.
pub fn focus(tab_id: &str, cx: &App) -> bool {
    if tab(tab_id, cx).is_none_or(|wk| wk.asleep || wk.deferred) {
        return false;
    }
    native::focus(tab_id);
    true
}

/// A space's data was deleted: its WebKit pages close and its store goes.
pub fn remove_data(data: &str, done: impl FnOnce(Option<String>) + 'static) {
    native::remove_data(data, done);
}

/// Moves a site to `engine` in this window's session; the change reaches
/// every tab on the site in every window (the preference watch). False
/// when the address has no site.
pub fn move_site(model: &WindowModel, url: &str, engine: PageEngine, cx: &mut App) -> bool {
    let Some(site) = site_of(url) else { return false };
    let session = private_session(model.state().engine_snapshot.as_deref());
    // A page away signing in goes where the person now says, too.
    let here: Vec<String> = cx
        .try_global::<WebKit>()
        .map(|state| {
            state
                .pages
                .borrow()
                .iter()
                .filter(|(_, wk)| wk.detour && site_of(&wk.url).as_ref() == Some(&site))
                .map(|(id, _)| id.clone())
                .collect()
        })
        .unwrap_or_default();
    for tab_id in here {
        patch(&tab_id, |r| r.detour = false, cx);
    }
    prefs::set_site_engine(cx, &site, Some(engine), session.as_deref());
    true
}

/// The address's button on a WebKit tab: what WebKit is for, and the way
/// back to Chromium.
pub fn engine_menu(model: &mut WindowModel, cx: &mut Context<WindowModel>) {
    let Some(shown) = model.active_tab().cloned() else { return };
    let Some(wk) = tab(&shown.id, cx) else { return };
    let download = wk.download_url.clone();
    let mut items = vec![
        MenuItem::action("about", "Shown in WebKit, which plays protected video").symbol("safari").enabled(false),
        MenuItem::action("signins", "WebKit keeps its own sign-ins").enabled(false),
        MenuItem::Separator,
        MenuItem::action("site", "Site Controls…"),
    ];
    if download.is_some() {
        items.push(MenuItem::action("retry", "Retry Download in Chromium"));
    }
    items.push(MenuItem::action("chromium", "Open Site in Chromium"));
    let this = cx.weak_entity();
    show_menu(
        items,
        move |choice, cx| {
            let _ = this.update(cx, |model, cx| {
                // The tab may have moved on while the menu was open.
                let still = model.active_tab().is_some_and(|t| t.id == shown.id)
                    && tab(&shown.id, cx).is_some_and(|wk| wk.url == shown.url);
                if !still {
                    return;
                }
                match choice.as_deref() {
                    Some("site") => {
                        model.run(Call::SiteInfo {}, cx);
                    }
                    Some("retry") => {
                        let now = tab(&shown.id, cx).and_then(|wk| wk.download_url.clone());
                        if let Some(url) = download.filter(|d| now.as_ref() == Some(d)) {
                            model.run(Call::DownloadsRetryWebKit { tab_id: shown.id.clone(), url }, cx);
                        }
                    }
                    Some("chromium") => {
                        move_site(model, &shown.url, PageEngine::Chromium, cx);
                    }
                    _ => {}
                }
            });
        },
        cx,
    );
}

/// The tab menu's Sleep on a WebKit tab; false when the tab isn't one.
/// Something playing, or protected content, keeps it awake, with a notice.
pub fn sleep_from_menu(tab_id: &str, cx: &mut App) -> bool {
    let Some(window_id) = tab(tab_id, cx).map(|wk| wk.window_id.clone()) else { return false };
    let tab_id = tab_id.to_owned();
    // After this update: the rules read the window's model.
    cx.defer(move |cx| {
        let done = move |slept: bool, cx: &mut App| {
            if !slept {
                let _ = with_window(&window_id, cx, |model, cx| {
                    model.show_message("This tab is in use or has protected content.", false, cx);
                });
            }
        };
        match sleep_target(&tab_id, cx) {
            Some(target) => sleep_tab(&tab_id, target, cx, done),
            None => done(false, cx),
        }
    });
    true
}

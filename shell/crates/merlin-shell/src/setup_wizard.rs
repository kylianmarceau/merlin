//! First-run setup (`onboarding/SetupWizard.tsx`, `SetupJourney.tsx`): one
//! scroll document that starts with the film, then a chapter page for each
//! question asked so far. Answers stay drafts until Continue applies them;
//! Back keeps the drafts of the question it leaves. The camera's station
//! follows the scroll, and pages fade and drift as they pass (React's
//! fallback for the native page dissolve, which can't read GPUI's pages).

use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, AsyncApp, Context, Entity, FocusHandle, FontWeight, NativeView, ScrollHandle, SharedString, Task,
    WeakEntity, Window, div, point, prelude::*, px,
};
use merlin_macos::film::{Film, FilmEvent};
use merlin_protocol::calls::WelcomeNext;
use merlin_protocol::vocabulary::{AppearanceAccent, AppearanceMode, PreferenceKey};
use merlin_protocol::{Answer, Call, Preferences, Request};
use merlin_state::prefs::SimpleKey;
use merlin_state::setup::{
    BROWSERS, CHAPTERS, Move, Progress, Screen, SetupCode, SetupPatch, Stop, TabsPlace, browser, browser_preset, chapter_curve,
    film_opacity, make_setup_code, next_screen, read_progress, read_setup_code, route, travel_station, travel_time,
};
use merlin_state::workspace_theme::WorkspaceTheme;
use merlin_theme::motion::duration;
use merlin_theme::tokens::setup_ink::{self, SetupInk};
use merlin_theme::tokens::{font, geometry, setup_geometry as g, setup_layout as l, snowfield_art as art, space};
use merlin_ui::field::{Field, FieldEvent, TextField};
use merlin_ui::icon::{IconWeight, icon_ink};
use merlin_ui::style::{TextVariant, color, pt, theme};
use serde_json::Value;

use crate::model::WindowModel;
use crate::setup_pages::{Importer, Place, System, Values, import_links, import_page, page, selection_detail};
use crate::setup_parts::{circle, ink_text, on_press, primary, quiet, secondary, text_button};
use crate::setup_preview::{CLI_SUMMARY, Shape, mock_window, stage, summary, terminal};

const SNOWFIELD: &[u8] = include_bytes!("../../../../apps/browser/src/components/onboarding/silver-mist.jpg");
const WORDMARK: &[u8] = include_bytes!("../../../../apps/browser/src/components/onboarding/merlin-wordmark.png");
const POSTER: &[u8] = include_bytes!("../../../../apps/browser/src/components/onboarding/flight-poster.jpg");

/// The e2e suite reads the journey's place through its accessible value.
const SCROLL_PROBE: &str = "MERLIN_E2E_SETUP_SCROLL";

/// A question's answers not yet applied.
#[derive(Clone, Debug, Default)]
struct Draft {
    patch: SetupPatch,
    theme: Option<Option<WorkspaceTheme>>,
    mode: Option<AppearanceMode>,
    accent: Option<AppearanceAccent>,
    layout: Option<TabsPlace>,
    startup: Option<&'static str>,
    search: Option<String>,
    blocking_enabled: Option<bool>,
    blocking_automatic: Option<bool>,
    icon: Option<String>,
    favorites: Option<Vec<String>>,
}

/// A chapter in the scroll document.
#[derive(Clone, Debug)]
struct Entry {
    screen: Screen,
    title: String,
    detail: String,
}

impl Entry {
    fn new(screen: Screen) -> Self {
        let (title, detail) = screen.heading();
        Self { screen, title: title.to_owned(), detail: detail.to_owned() }
    }
}

/// A trip to a chapter, made once its page has been laid out.
#[derive(Clone, Copy, Debug)]
struct Arrival {
    screen: Screen,
    distance: f64,
    /// Frames to wait for the page's layout.
    wait: u8,
}

pub struct SetupWizard {
    model: Entity<WindowModel>,
    /// Asks the welcome to leave the intro for setup.
    on_enter: Rc<dyn Fn(&mut App)>,
    focus: FocusHandle,
    opening: bool,
    film: Option<Film>,
    film_view: Option<NativeView>,
    film_ended: bool,
    film_in_view: Option<(bool, bool)>,
    muted: bool,
    entered: bool,
    progress: Progress,
    entries: Vec<Entry>,
    leaving: Option<Screen>,
    arrival: Option<Arrival>,
    scroll: ScrollHandle,
    tween: Option<Task<()>>,
    draft: Draft,
    drafts: HashMap<Screen, Draft>,
    preferences: Option<Preferences>,
    system: System,
    host_options: bool,
    customize: bool,
    code_entry: bool,
    code: Entity<TextField>,
    code_review: Option<SetupCode>,
    wants_cli: bool,
    installed: bool,
    found: Vec<&'static str>,
    importer: Importer,
    import_serial: u64,
    error: String,
    notice: String,
    busy: bool,
    /// The welcome had saved a source when setup opened.
    had_source: bool,
    /// The film starts at the next render, which has the window.
    wants_film: bool,
    glass_available: bool,
    _subscriptions: Vec<gpui::Subscription>,
}

impl SetupWizard {
    /// Setup for a window; `first_run` starts it with the film.
    pub fn new(
        model: Entity<WindowModel>,
        first_run: bool,
        on_enter: Rc<dyn Fn(&mut App)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let reduce = theme(cx).reduce_motion;
        let saved = model.read(cx).snapshot().and_then(|s| s.welcome_progress.clone());
        let progress = read_progress(saved.as_ref());
        let had_source = saved.as_ref().is_some_and(|p| p.source.as_deref().is_some_and(|s| !s.is_empty()));
        let code = cx.new(|cx| TextField::new("MERLIN1:…", cx).with_label("Merlin setup code"));
        let subscription = cx.subscribe(&code, |this: &mut Self, _, event: &FieldEvent, cx| {
            if matches!(event, FieldEvent::Changed) {
                this.code_review = None;
                cx.notify();
            }
        });
        let mut this = Self {
            model,
            on_enter,
            focus: cx.focus_handle(),
            opening: first_run && !reduce,
            film: None,
            film_view: None,
            film_ended: false,
            film_in_view: None,
            muted: false,
            entered: !first_run,
            entries: vec![Entry::new(progress.screen)],
            progress,
            leaving: None,
            arrival: None,
            scroll: ScrollHandle::new(),
            tween: None,
            draft: Draft::default(),
            drafts: HashMap::new(),
            preferences: None,
            system: System::default(),
            host_options: false,
            customize: false,
            code_entry: false,
            code,
            code_review: None,
            wants_cli: true,
            installed: false,
            found: Vec::new(),
            importer: Importer::default(),
            import_serial: 0,
            error: String::new(),
            notice: String::new(),
            busy: false,
            had_source,
            wants_film: false,
            glass_available: window.liquid_glass_available(),
            _subscriptions: vec![subscription],
        };
        if this.opening {
            this.start_film(window, cx);
        }
        this.find_browsers(cx);
        this.load_preferences(cx);
        this.screen_opened(cx);
        window.focus(&this.focus, cx);
        this
    }

    fn start_film(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        let film = Film::new(move |event| {
            let me = me.clone();
            crate::gpui_app::later(move |cx| {
                let _ = me.update(cx, |this, cx| this.film_event(event, cx));
            });
        });
        self.film_view = film.native_view(window, cx).ok();
        self.film = Some(film);
    }

    fn film_event(&mut self, event: FilmEvent, cx: &mut Context<Self>) {
        match event {
            FilmEvent::Finished => {
                self.film_ended = true;
                self.enter(cx);
            }
            FilmEvent::Continue => {
                let height = self.viewport_height();
                self.go_to(height, 1.0, cx);
            }
            FilmEvent::ToggleMute => self.muted = !self.muted,
        }
        cx.notify();
    }

    /// The intro is over: setup becomes the place a restart comes back to.
    fn enter(&mut self, cx: &mut Context<Self>) {
        if !self.entered {
            self.entered = true;
            let on_enter = self.on_enter.clone();
            cx.defer(move |cx| on_enter(cx));
        }
    }

    fn engine(&self, cx: &App) -> Rc<crate::engine::Engine> {
        self.model.read(cx).engine().clone()
    }

    fn screen(&self) -> Screen {
        self.progress.screen
    }

    /// The film's view is in the window, over the document.
    fn film_covers(&self) -> bool {
        self.opening && self.film_view.is_some() && self.offset() < self.viewport_height()
    }

    fn viewport_height(&self) -> f64 {
        f64::from(f32::from(self.scroll.bounds().size.height)).max(1.0)
    }

    fn offset(&self) -> f64 {
        -f64::from(f32::from(self.scroll.offset().y))
    }

    fn set_offset(&self, y: f64) {
        self.scroll.set_offset(point(px(0.0), px(-(y as f32))));
    }

    /// Glides the document to `to`; a wheel stops it.
    fn go_to(&mut self, to: f64, distance: f64, cx: &mut Context<Self>) {
        self.tween = None;
        let from = self.offset();
        if theme(cx).reduce_motion || (from - to).abs() < 2.0 {
            self.set_offset(to);
            self.leaving = None;
            cx.notify();
            return;
        }
        let travel = Duration::from_secs_f64(travel_time(duration::CHAPTER_SCROLL.as_secs_f64() * 1000.0, distance) / 1000.0);
        let start = Instant::now();
        self.tween = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(duration::FRAME).await;
                let t = (start.elapsed().as_secs_f64() / travel.as_secs_f64()).min(1.0);
                let done = this
                    .update(cx, |this, cx| {
                        this.set_offset(from + (to - from) * chapter_curve(t));
                        if t >= 1.0 {
                            this.leaving = None;
                        }
                        cx.notify();
                    })
                    .is_err();
                if done || t >= 1.0 {
                    break;
                }
            }
        }));
    }

    /// Where a chapter's page starts in the document, from the last layout.
    fn page_top(&self, screen: Screen) -> Option<f64> {
        let shown = self.entries.iter().position(|e| e.screen == screen)?;
        let index = shown + usize::from(self.opening);
        let bounds = self.scroll.bounds_for_item(index)?;
        Some(f64::from(f32::from(bounds.top() - self.scroll.bounds().top())))
    }

    fn find_browsers(&mut self, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        let bundles: Vec<&str> = BROWSERS.iter().map(|b| b.bundle).collect();
        let found = Rc::new(std::cell::RefCell::new((None::<Vec<String>>, None::<Vec<String>>)));
        let settle = {
            let found = found.clone();
            move |cx: &mut App| {
                let (Some(apps), Some(data)) = found.borrow().clone() else { return };
                let _ = me.update(cx, |this, cx| {
                    this.found = BROWSERS
                        .iter()
                        .filter(|b| apps.iter().any(|a| a == b.bundle) || data.iter().any(|d| d == b.id))
                        .map(|b| b.id)
                        .collect();
                    this.reset_importer(cx);
                    cx.notify();
                });
            }
        };
        let (apps_done, data_done) = (settle.clone(), settle);
        let (apps_found, data_found) = (found.clone(), found);
        merlin_macos::setup::installed_apps(&bundles, move |apps| {
            apps_found.borrow_mut().0 = Some(apps);
            crate::gpui_app::later(apps_done);
        });
        merlin_macos::setup::import_sources(move |data| {
            data_found.borrow_mut().1 = Some(data);
            crate::gpui_app::later(data_done);
        });
    }

    fn load_preferences(&mut self, cx: &mut Context<Self>) {
        let request = self.engine(cx).request(&Request::SettingsGet {}, cx);
        cx.spawn(async move |this, cx| {
            if let Ok(Answer::Preferences(prefs)) = request.await {
                let _ = this.update(cx, |this, cx| {
                    this.preferences = Some(*prefs);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// A question opened: what it needs from macOS.
    fn screen_opened(&mut self, cx: &mut Context<Self>) {
        if self.screen() == Screen::System {
            self.system.already_default = merlin_macos::setup::is_default_browser();
            self.system.already_docked = merlin_macos::setup::in_dock();
            self.system.already_login = matches!(
                merlin_macos::services::login_item(),
                merlin_macos::services::LoginItem::Enabled | merlin_macos::services::LoginItem::RequiresApproval
            );
            self.host_options = true;
        }
        self.load_preferences(cx);
    }

    // The answers a page changes.

    pub fn set_option(&mut self, key: SimpleKey, value: Value) {
        self.draft.patch.set(key, value);
    }

    pub fn set_theme(&mut self, theme: Option<WorkspaceTheme>) {
        self.draft.theme = Some(theme);
    }

    pub fn set_mode(&mut self, mode: AppearanceMode) {
        self.draft.mode = Some(mode);
    }

    pub fn set_accent(&mut self, accent: AppearanceAccent) {
        self.draft.accent = Some(accent);
    }

    pub fn set_layout(&mut self, layout: TabsPlace) {
        self.draft.layout = Some(layout);
    }

    pub fn set_startup(&mut self, startup: &'static str) {
        self.draft.startup = Some(startup);
    }

    pub fn set_search(&mut self, id: &str) {
        self.draft.search = Some(id.to_owned());
    }

    pub fn set_blocking(&mut self, enabled: Option<bool>, automatic: Option<bool>) {
        if enabled.is_some() {
            self.draft.blocking_enabled = enabled;
        }
        if automatic.is_some() {
            self.draft.blocking_automatic = automatic;
        }
    }

    pub fn set_icon(&mut self, id: &str) {
        self.draft.icon = Some(id.to_owned());
    }

    pub fn set_frame(&mut self, frame: f64) {
        self.draft.patch.set(SimpleKey::borderless_mode, Value::Bool(false));
        self.draft.patch.set(SimpleKey::page_frame, Value::from(frame as i64));
    }

    pub fn set_system(&mut self, edit: impl FnOnce(&mut System)) {
        edit(&mut self.system);
    }

    pub fn toggle_favorite(&mut self, id: &str) {
        let mut list = self.draft.favorites.clone().unwrap_or_else(|| self.progress.favorites.clone());
        if let Some(at) = list.iter().position(|f| f == id) {
            list.remove(at);
        } else {
            list.push(id.to_owned());
        }
        self.draft.favorites = Some(list);
    }

    pub fn set_source(&mut self, id: &str) {
        self.progress.source = id.to_owned();
    }

    pub fn set_customize(&mut self, on: bool) {
        self.customize = on;
    }

    pub fn select_cli(&mut self, on: bool) {
        self.wants_cli = on;
    }

    /// The setup code's field, focused as it appears.
    pub fn code_field(wizard: &WeakEntity<Self>, ink: &SetupInk, cx: &mut App) -> AnyElement {
        let Some(field) = wizard.upgrade().map(|w| w.read(cx).code.clone()) else { return div().into_any_element() };
        div()
            .rounded(pt(merlin_theme::tokens::radius::CARD))
            .bg(color(ink.card))
            .border(pt(geometry::HAIRLINE))
            .border_color(color(ink.tile_border))
            .child(Field::new(field).min_height(l::FIELD).mono(true))
            .into_any_element()
    }

    // The values pages draw from.

    fn values(&self, window: &Window, cx: &App) -> Values {
        let mut shell = (*crate::prefs::get(cx)).clone();
        self.draft.patch.apply(&mut shell);
        if let Some(theme) = &self.draft.theme {
            shell.workspace_theme = theme.clone();
        }
        let snapshot = self.model.read(cx).snapshot().cloned();
        let appearance = snapshot.as_ref().map(|s| s.appearance);
        let layout = self.draft.layout.unwrap_or_else(|| {
            if snapshot.as_ref().is_some_and(|s| s.modal.tab_layout == Some(merlin_protocol::TabLayout::Top)) {
                TabsPlace::Top
            } else {
                TabsPlace::Side
            }
        });
        let prefs = self.preferences.as_ref();
        let search = self
            .draft
            .search
            .clone()
            .or_else(|| prefs.and_then(|p| p.engines.iter().find(|e| e.id == p.engine)).and_then(|e| e.setup_key.clone()));
        Values {
            progress: self.progress.clone(),
            shell,
            mode: self.draft.mode.or(appearance.as_ref().map(|a| a.mode)).unwrap_or(AppearanceMode::System),
            accent: self.draft.accent.or(appearance.as_ref().map(|a| a.accent)).unwrap_or(AppearanceAccent::Ocean),
            layout,
            startup: self
                .draft
                .startup
                .map(str::to_owned)
                .or_else(|| prefs.map(|p| p.startup.clone()))
                .unwrap_or_else(|| "last".into()),
            search,
            managed_search: prefs.is_some_and(|p| p.engine_managed),
            blocking: (
                self.draft.blocking_enabled.or(prefs.map(|p| p.adblock.enabled)).unwrap_or(true),
                self.draft.blocking_automatic.or(prefs.map(|p| p.adblock.automatic)).unwrap_or(false),
            ),
            blocking_available: prefs.is_some_and(|p| p.adblock.available),
            glass_available: window.liquid_glass_available(),
            favorites: self.draft.favorites.clone().unwrap_or_else(|| self.progress.favorites.clone()),
            icon: self.draft.icon.clone(),
            system: self.system,
            host_options: self.host_options,
            code_entry: self.code_entry,
            code_review: self.code_review.clone(),
            installed: self.installed,
            wants_cli: self.wants_cli,
            found: self.found.clone(),
            customize: self.progress.source == "fresh" || self.customize,
            busy: self.busy,
        }
    }

    fn importable(&self) -> Option<&'static merlin_state::setup::Browser> {
        browser(&self.progress.source).filter(|b| self.found.contains(&b.id))
    }

    // The import question.

    fn reset_importer(&mut self, cx: &mut Context<Self>) {
        let wanted = self.importable().map(|b| (b.id, b.name));
        if self.importer.browser == wanted {
            return;
        }
        self.importer = Importer { browser: wanted, categories: vec!["bookmarks", "history", "tabs"], ..Importer::default() };
        self.check_import(cx);
    }

    pub fn check_import(&mut self, cx: &mut Context<Self>) {
        let Some((id, _)) = self.importer.browser else { return };
        self.import_serial += 1;
        let serial = self.import_serial;
        self.importer.profiles = None;
        self.importer.results.clear();
        self.importer.error.clear();
        let me = cx.entity().downgrade();
        merlin_macos::setup::import_profiles(id, move |reply| {
            crate::gpui_app::later(move |cx| {
                let _ = me.update(cx, |this, cx| {
                    if this.import_serial != serial {
                        return;
                    }
                    let previous = this.importer.profile.clone();
                    this.importer.profile = if reply.profiles.iter().any(|p| p.id == previous) {
                        previous
                    } else {
                        reply.profiles.first().map(|p| p.id.clone()).unwrap_or_default()
                    };
                    this.importer.listing_error = reply.error;
                    this.importer.listing_access = reply.access;
                    this.importer.profiles = Some(reply.profiles);
                    cx.notify();
                });
            });
        });
    }

    pub fn choose_profile(&mut self, id: &str) {
        self.importer.profile = id.to_owned();
        self.importer.results.clear();
    }

    pub fn toggle_import_category(&mut self, id: &'static str, on: bool) {
        self.importer.categories.retain(|c| *c != id);
        if on {
            self.importer.categories.push(id);
        }
    }

    pub fn open_import_access(&mut self, _cx: &mut Context<Self>) {
        if !merlin_macos::setup::open_import_access() {
            self.importer.error = "Open System Settings › Privacy & Security › Full Disk Access.".to_owned();
        }
    }

    /// Chromium's own importer for what setup can't read: passwords, or a bookmarks file.
    pub fn import_tool(&mut self, category: &str, cx: &mut Context<Self>) {
        let window = self.model.read(cx).snapshot().map(|s| s.window_id.clone()).unwrap_or_default();
        let args = serde_json::json!({ "category": category }).to_string();
        let reply = merlin_abi::engine().and_then(|e| e.call(&window, "setup.openImportTool", &args).ok()).unwrap_or_default();
        let parsed: Value = serde_json::from_str(&reply).unwrap_or_default();
        if parsed.get("ok") != Some(&Value::Bool(true)) {
            self.importer.error = parsed
                .get("error")
                .and_then(Value::as_str)
                .filter(|e| !e.is_empty())
                .unwrap_or("Merlin couldn’t open the file importer.")
                .to_owned();
        }
    }

    fn run_import(&mut self, only: Option<Vec<String>>, cx: &mut Context<Self>) {
        let Some((id, name)) = self.importer.browser else { return };
        if self.importer.profile.is_empty() {
            return;
        }
        let chosen: Vec<String> = only.unwrap_or_else(|| self.importer.categories.iter().map(|c| (*c).to_owned()).collect());
        self.importer.busy = true;
        self.importer.error.clear();
        let window = self.model.read(cx).snapshot().map(|s| s.window_id.clone()).unwrap_or_default();
        let me = cx.entity().downgrade();
        let profile = self.importer.profile.clone();
        merlin_macos::setup::import(&window, id, &profile, &chosen.clone(), move |results| {
            crate::gpui_app::later(move |cx| {
                let _ = me.update(cx, |this, cx| {
                    let bookmarks =
                        results.iter().any(|r| r.category == "bookmarks" && r.error.is_none() && r.found.unwrap_or(r.count) > 0);
                    this.importer.results.retain(|r| !chosen.contains(&r.category));
                    this.importer.results.extend(results);
                    if bookmarks {
                        this.place_imported_bar(name, cx);
                    } else {
                        this.importer.busy = false;
                    }
                    cx.notify();
                });
            });
        });
        cx.notify();
    }

    /// When Merlin's own Bookmarks Bar is still empty, the source's bar
    /// moves onto it, as Chrome does on a first import (`placeImportedBar`).
    fn place_imported_bar(&mut self, browser_name: &'static str, cx: &mut Context<Self>) {
        let engine = self.engine(cx);
        cx.spawn(async move |this, cx| {
            let place = place_bar(&engine, browser_name, cx).await.unwrap_or(Place::Other);
            let _ = this.update(cx, |this, cx| {
                this.importer.place = Some(place);
                this.importer.busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    // Moving through setup.

    fn perform(
        &mut self,
        cx: &mut Context<Self>,
        work: impl AsyncFnOnce(WeakEntity<Self>, &mut AsyncApp) -> Result<(), String> + 'static,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error.clear();
        self.notice.clear();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let outcome = work(this.clone(), cx).await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                if let Err(error) = outcome {
                    this.error = error;
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn advance(&mut self, movement: Move, cx: &mut Context<Self>) {
        if movement == Move::Back && self.code_entry {
            self.code_entry = false;
            self.code_review = None;
            cx.notify();
            return;
        }
        let glass = self.glass_available;
        self.perform(cx, async move |this, cx| {
            let (engine, screen, draft, mut selected, customize, preferences, system, wants_cli, installed) = this
                .update(cx, |w, cx| {
                    (
                        w.engine(cx),
                        w.screen(),
                        w.draft.clone(),
                        w.progress.clone(),
                        w.customize,
                        w.preferences.clone(),
                        w.system,
                        w.wants_cli,
                        w.installed,
                    )
                })
                .map_err(|e| e.to_string())?;
            let managed = preferences.as_ref().is_some_and(|p| p.engine_managed);
            if screen == Screen::Source && movement != Move::Back {
                if movement == Move::Skip {
                    selected.source.clear();
                    selected.custom = true;
                } else {
                    selected.custom = selected.source == "fresh" || customize;
                }
                if !selected.source.is_empty() && selected.source != "fresh" {
                    let preset = browser_preset(&selected.source);
                    cx.update(|cx| save_patch(&preset.shell, cx));
                    set_preference(&engine, PreferenceKey::Tabs, Value::from(preset.layout.as_str()), &this, cx).await?;
                    set_preference(&engine, PreferenceKey::Startup, Value::from("last"), &this, cx).await?;
                    if !managed {
                        set_engine(&engine, preset.engine, &this, cx).await?;
                    }
                }
            }
            if movement == Move::Next && screen != Screen::Source {
                if let Some(layout) = draft.layout {
                    set_preference(&engine, PreferenceKey::Tabs, Value::from(layout.as_str()), &this, cx).await?;
                }
                if let Some(startup) = draft.startup {
                    set_preference(&engine, PreferenceKey::Startup, Value::from(startup), &this, cx).await?;
                }
                if let Some(search) = &draft.search {
                    set_engine(&engine, search, &this, cx).await?;
                }
                if let Some(on) = draft.blocking_enabled {
                    set_preference(&engine, PreferenceKey::Adblock, Value::Bool(on), &this, cx).await?;
                }
                if let Some(on) = draft.blocking_automatic {
                    set_preference(&engine, PreferenceKey::AdblockUpdates, Value::Bool(on), &this, cx).await?;
                }
                cx.update(|cx| {
                    save_patch(&draft.patch, cx);
                    if let Some(theme) = draft.theme.clone() {
                        crate::prefs::set(cx, SimpleKey::workspace_theme, |p| p.workspace_theme = theme);
                    }
                });
                if draft.mode.is_some() || draft.accent.is_some() {
                    let ok = this
                        .update(cx, |w, cx| {
                            let Some(mut look) = w.model.read(cx).snapshot().map(|s| s.appearance) else { return false };
                            if let Some(mode) = draft.mode {
                                look.mode = mode;
                            }
                            if let Some(accent) = draft.accent {
                                look.accent = accent;
                            }
                            w.model.read(cx).engine().call(&Call::AppearanceSet(look)).is_ok()
                        })
                        .unwrap_or(false);
                    if !ok {
                        return Err("Merlin couldn’t save this appearance.".to_owned());
                    }
                }
                if let Some(icon) = &draft.icon {
                    crate::app_icon::set(icon);
                }
                if screen == Screen::Favorites {
                    selected.favorites = draft.favorites.clone().unwrap_or_else(|| selected.favorites.clone());
                }
                if screen == Screen::System {
                    if system.default || system.trial {
                        let (send, made) = futures::channel::oneshot::channel();
                        cx.update(|_| {
                            merlin_macos::setup::make_default_browser(move |ok| {
                                let _ = send.send(ok);
                            })
                        });
                        if !made.await.unwrap_or(false) {
                            return Err("macOS didn’t make Merlin the default. You can try again or skip this group.".to_owned());
                        }
                    }
                    if system.trial {
                        let due = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis() as u64 + 7 * 86_400_000)
                            .unwrap_or_default();
                        merlin_macos::defaults::write("defaultBrowserCheckIn", Some(&due.to_string()));
                    }
                    if system.dock {
                        let (send, added) = futures::channel::oneshot::channel();
                        cx.update(|_| {
                            merlin_macos::setup::add_to_dock(move |error| {
                                let _ = send.send(error);
                            })
                        });
                        if let Some(error) = added.await.unwrap_or(None) {
                            return Err(error);
                        }
                    }
                    if system.login && merlin_macos::services::set_login_item(true).is_err() {
                        return Err("macOS didn’t add Merlin to Login Items.".to_owned());
                    }
                }
                if screen == Screen::Cli && wants_cli && !installed {
                    let (send, done) = futures::channel::oneshot::channel();
                    cx.update(|_| {
                        merlin_macos::setup::install_cli(move |result| {
                            let _ = send.send(result);
                        })
                    });
                    done.await.unwrap_or_else(|_| Err("Merlin couldn’t install the command-line tool.".to_owned()))?;
                    let _ = this.update(cx, |w, _| {
                        w.installed = true;
                        w.notice =
                            "Installed at ~/.local/bin/merlin. If your shell can’t find it, add ~/.local/bin to PATH.".to_owned();
                    });
                    return Ok(());
                }
            }
            let next = this
                .update(cx, |w, cx| {
                    if movement == Move::Back {
                        w.drafts.insert(screen, w.draft.clone());
                    } else {
                        w.drafts.remove(&screen);
                    }
                    let layout = w.values_layout(cx);
                    let importable = w.importable().is_some() && selected.source == w.progress.source && movement != Move::Skip;
                    let path = route(&selected, layout, glass, importable);
                    Progress { screen: next_screen(screen, &path, movement), ..selected.clone() }
                })
                .map_err(|e| e.to_string())?;
            this.update(cx, |w, cx| w.change_screen(next, movement == Move::Skip, cx)).map_err(|e| e.to_string())?
        });
    }

    fn values_layout(&self, cx: &App) -> TabsPlace {
        self.draft.layout.unwrap_or_else(|| {
            if self.model.read(cx).snapshot().is_some_and(|s| s.modal.tab_layout == Some(merlin_protocol::TabLayout::Top)) {
                TabsPlace::Top
            } else {
                TabsPlace::Side
            }
        })
    }

    /// Saves the place and opens the next question.
    fn change_screen(&mut self, next: Progress, skipped: bool, cx: &mut Context<Self>) -> Result<(), String> {
        let call = Call::WelcomeAdvance { next: WelcomeNext::Setup, progress: Some(next.to_welcome()) };
        if self.model.read(cx).engine().call(&call).is_err() {
            return Err("Merlin couldn’t save your place.".to_owned());
        }
        let screen = self.screen();
        let forward = next.screen > screen;
        let detail = if skipped {
            "Skipped this group.".to_owned()
        } else {
            // Read now, while this question's drafts still apply.
            String::new()
        };
        let detail = if detail.is_empty() {
            // The window has no `Window` here; the preview's glass doesn't change the words.
            let values = self.values_without_window(cx);
            selection_detail(screen, &values)
        } else {
            detail
        };
        if forward {
            self.entries.retain(|e| e.screen <= screen);
        }
        for entry in &mut self.entries {
            if entry.screen == screen {
                entry.detail = detail.clone();
            }
        }
        if !self.entries.iter().any(|e| e.screen == next.screen) {
            self.entries.push(Entry::new(next.screen));
        }
        self.entries.sort_by_key(|e| e.screen);
        let draft = self.drafts.get(&next.screen).cloned().unwrap_or_default();
        let distance = (next.screen.station() as f64 - screen.station() as f64).abs();
        self.leaving = Some(screen);
        self.arrival = Some(Arrival { screen: next.screen, distance, wait: 1 });
        self.progress = next;
        self.draft = draft;
        self.code_entry = false;
        self.code_review = None;
        self.reset_importer(cx);
        self.screen_opened(cx);
        cx.notify();
        Ok(())
    }

    fn values_without_window(&self, cx: &App) -> Values {
        // `values` reads only Liquid Glass from the window.
        let mut shell = (*crate::prefs::get(cx)).clone();
        self.draft.patch.apply(&mut shell);
        if let Some(theme) = &self.draft.theme {
            shell.workspace_theme = theme.clone();
        }
        let appearance = self.model.read(cx).snapshot().map(|s| s.appearance);
        let prefs = self.preferences.as_ref();
        Values {
            progress: self.progress.clone(),
            shell,
            mode: self.draft.mode.or(appearance.as_ref().map(|a| a.mode)).unwrap_or(AppearanceMode::System),
            accent: self.draft.accent.or(appearance.as_ref().map(|a| a.accent)).unwrap_or(AppearanceAccent::Ocean),
            layout: self.values_layout(cx),
            startup: self
                .draft
                .startup
                .map(str::to_owned)
                .or_else(|| prefs.map(|p| p.startup.clone()))
                .unwrap_or_else(|| "last".into()),
            search: self
                .draft
                .search
                .clone()
                .or_else(|| prefs.and_then(|p| p.engines.iter().find(|e| e.id == p.engine)).and_then(|e| e.setup_key.clone())),
            managed_search: prefs.is_some_and(|p| p.engine_managed),
            blocking: (
                self.draft.blocking_enabled.or(prefs.map(|p| p.adblock.enabled)).unwrap_or(true),
                self.draft.blocking_automatic.or(prefs.map(|p| p.adblock.automatic)).unwrap_or(false),
            ),
            blocking_available: prefs.is_some_and(|p| p.adblock.available),
            glass_available: self.glass_available,
            favorites: self.draft.favorites.clone().unwrap_or_else(|| self.progress.favorites.clone()),
            icon: self.draft.icon.clone(),
            system: self.system,
            host_options: self.host_options,
            code_entry: self.code_entry,
            code_review: self.code_review.clone(),
            installed: self.installed,
            wants_cli: self.wants_cli,
            found: self.found.clone(),
            customize: self.progress.source == "fresh" || self.customize,
            busy: self.busy,
        }
    }

    /// Opens an earlier question again, keeping this one's drafts.
    fn edit(&mut self, screen: Screen, cx: &mut Context<Self>) {
        let current = self.screen();
        self.drafts.insert(current, self.draft.clone());
        let next = Progress { screen, ..self.progress.clone() };
        if let Err(error) = self.change_screen(next, false, cx) {
            self.error = error;
        }
    }

    fn review_code(&mut self, cx: &mut Context<Self>) {
        let text = self.code.read(cx).text().to_owned();
        match read_setup_code(&text) {
            Some(code) => self.code_review = Some(code),
            None => self.error = "This isn’t a valid Merlin setup code.".to_owned(),
        }
        cx.notify();
    }

    fn apply_code(&mut self, cx: &mut Context<Self>) {
        let Some(code) = self.code_review.clone() else { return };
        self.perform(cx, async move |this, cx| {
            let (engine, preferences) =
                this.update(cx, |w, cx| (w.engine(cx), w.preferences.clone())).map_err(|e| e.to_string())?;
            cx.update(|cx| {
                save_patch(&code.shell, cx);
                let theme = code.theme.clone();
                crate::prefs::set(cx, SimpleKey::workspace_theme, |p| p.workspace_theme = theme);
            });
            set_preference(&engine, PreferenceKey::Tabs, Value::from(code.layout.as_str()), &this, cx).await?;
            set_preference(&engine, PreferenceKey::Startup, Value::from(code.startup.clone()), &this, cx).await?;
            if let Some(search) = &code.engine
                && !preferences.as_ref().is_some_and(|p| p.engine_managed)
            {
                set_engine(&engine, search, &this, cx).await?;
            }
            if let Some(blocking) = code.blocking
                && preferences.as_ref().is_some_and(|p| p.adblock.available)
            {
                set_preference(&engine, PreferenceKey::Adblock, Value::Bool(blocking.enabled), &this, cx).await?;
                set_preference(&engine, PreferenceKey::AdblockUpdates, Value::Bool(blocking.automatic), &this, cx).await?;
            }
            let ok = this
                .update(cx, |w, cx| {
                    let Some(mut look) = w.model.read(cx).snapshot().map(|s| s.appearance) else { return false };
                    look.mode = code.mode;
                    look.accent = code.accent;
                    w.model.read(cx).engine().call(&Call::AppearanceSet(look)).is_ok()
                })
                .unwrap_or(false);
            if !ok {
                return Err("Merlin couldn’t apply this appearance.".to_owned());
            }
            let next =
                Progress { screen: Screen::Layout, source: String::new(), custom: true, favorites: code.favorites.clone() };
            this.update(cx, |w, cx| w.change_screen(next, false, cx)).map_err(|e| e.to_string())?
        });
    }

    fn copy_code(&mut self, cx: &mut Context<Self>) {
        let values = self.values_without_window(cx);
        let prefs = values.shell.clone();
        let code = SetupCode {
            layout: values.layout,
            startup: values.startup.clone(),
            mode: values.mode,
            accent: values.accent,
            engine: values.search.clone().filter(|s| !s.is_empty()),
            blocking: values
                .blocking_available
                .then_some(merlin_state::setup::Blocking { enabled: values.blocking.0, automatic: values.blocking.1 }),
            favorites: values.favorites.clone(),
            theme: prefs.workspace_theme.clone(),
            shell: SetupPatch::default(),
        };
        merlin_macos::setup::copy_text(&make_setup_code(&code, &crate::prefs::get(cx)));
        self.notice = "Setup code copied. Paste it on another Mac during setup.".to_owned();
        cx.notify();
    }

    fn start_browsing(&mut self, cx: &mut Context<Self>) {
        self.leave_for(WelcomeNext::Browse, "Merlin couldn’t close setup.", cx);
    }

    fn take_tour(&mut self, cx: &mut Context<Self>) {
        self.leave_for(WelcomeNext::Tutorial, "Merlin couldn’t open the field guide.", cx);
    }

    fn leave_for(&mut self, next: WelcomeNext, failure: &'static str, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.error.clear();
        if self.model.read(cx).engine().call(&Call::WelcomeAdvance { next, progress: None }).is_err() {
            self.error = failure.to_owned();
        }
        cx.notify();
    }
}

/// Saves setup's answers to Merlin's own preferences.
fn save_patch(patch: &SetupPatch, cx: &mut App) {
    for (key, value) in &patch.0 {
        let one = SetupPatch(vec![(*key, value.clone())]);
        crate::prefs::set(cx, *key, |p| one.apply(p));
    }
}

async fn ask(engine: &Rc<crate::engine::Engine>, request: Request, cx: &mut AsyncApp) -> Result<Answer, String> {
    let future = cx.update(|cx| engine.request(&request, cx));
    future.await.map_err(|e| e.0)
}

async fn set_preference(
    engine: &Rc<crate::engine::Engine>,
    key: PreferenceKey,
    value: Value,
    this: &WeakEntity<SetupWizard>,
    cx: &mut AsyncApp,
) -> Result<(), String> {
    if let Answer::Preferences(prefs) = ask(engine, Request::SettingsSet { key, value }, cx).await? {
        let _ = this.update(cx, |w, _| w.preferences = Some(*prefs));
    }
    Ok(())
}

/// Chromium refuses to make the current default search engine the default
/// again, so only a change is sent.
async fn set_engine(
    engine: &Rc<crate::engine::Engine>,
    key: &str,
    this: &WeakEntity<SetupWizard>,
    cx: &mut AsyncApp,
) -> Result<(), String> {
    let Answer::Preferences(now) = ask(engine, Request::SettingsGet {}, cx).await? else { return Ok(()) };
    let current = now.engines.iter().find(|e| e.id == now.engine).and_then(|e| e.setup_key.clone());
    let managed = now.engine_managed;
    let _ = this.update(cx, |w, _| w.preferences = Some((*now).clone()));
    if managed || current.as_deref() == Some(key) {
        return Ok(());
    }
    set_preference(engine, PreferenceKey::Engine, Value::from(key), this, cx).await
}

async fn folder(
    engine: &Rc<crate::engine::Engine>,
    id: Option<String>,
    cx: &mut AsyncApp,
) -> Result<merlin_protocol::BookmarkView, String> {
    match ask(engine, Request::BookmarksFolder { folder_id: id }, cx).await? {
        Answer::Bookmarks(view) => Ok(view),
        _ => Err("bookmarks.folder answered something else".to_owned()),
    }
}

async fn place_bar(engine: &Rc<crate::engine::Engine>, browser_name: &str, cx: &mut AsyncApp) -> Result<Place, String> {
    let root = folder(engine, None, cx).await?;
    let folders: Vec<_> = root.items.iter().filter(|i| i.folder).collect();
    let (Some(bar), Some(other)) = (folders.first(), folders.get(1)) else { return Ok(Place::Other) };
    if !folder(engine, Some(bar.id.clone()), cx).await?.items.is_empty() {
        return Ok(Place::Other);
    }
    let imported = format!("Imported from {browser_name}");
    let others = folder(engine, Some(other.id.clone()), cx).await?;
    let Some(holder) = others.items.iter().find(|i| i.folder && i.title == imported) else { return Ok(Place::Other) };
    let inside = folder(engine, Some(holder.id.clone()), cx).await?;
    let Some(source_bar) = inside.items.iter().find(|i| i.folder && i.title == "Bookmarks Bar") else { return Ok(Place::Other) };
    let items = folder(engine, Some(source_bar.id.clone()), cx).await?.items;
    for (index, item) in items.iter().enumerate() {
        ask(engine, Request::BookmarksMove { id: item.id.clone(), parent_id: bar.id.clone(), index: index as i64 }, cx).await?;
    }
    ask(engine, Request::BookmarksRemove { id: source_bar.id.clone() }, cx).await?;
    if inside.items.len() == 1 {
        ask(engine, Request::BookmarksRemove { id: holder.id.clone() }, cx).await?;
    }
    Ok(Place::Bar)
}

/// The page's measurements for a window `width` × `height` (`SetupJourney`).
struct Layout {
    compact: bool,
    gutter: f32,
    column_gap: f32,
    frame: f32,
    stage_width: f32,
    stage_height: f32,
    hang: f32,
}

impl Layout {
    fn new(width: f32, height: f32) -> Self {
        let compact = width < g::COMPACT_WIDTH;
        let gutter = (width * l::GUTTER_SHARE).clamp(l::GUTTER_MIN, l::GUTTER_MAX);
        let column_gap = (width * l::GAP_SHARE).clamp(l::GAP_MIN, l::GAP_MAX);
        let frame = l::FRAME.min(width - gutter * 2.0).max(0.0);
        let stage_width = l::STAGE_MAX.min(frame - l::COLUMN - column_gap).max(0.0);
        let stage_height = if compact { l::COMPACT_STAGE } else { stage_width / g::MOCK_ASPECT };
        let hang = l::TOP_MIN.max((height - l::BLOCK.max(stage_height + l::HEADER_GAP * 2.0)) / 2.0);
        Self { compact, gutter, column_gap, frame, stage_width, stage_height, hang }
    }
}

fn snowfield(cx: &mut App) -> AnyElement {
    match merlin_ui::artwork::picture("setup-snowfield", SNOWFIELD, None, cx) {
        Some(image) => {
            gpui::img(gpui::ImageSource::Render(image)).size_full().object_fit(gpui::ObjectFit::Fill).into_any_element()
        }
        None => div().size_full().into_any_element(),
    }
}

impl SetupWizard {
    /// Nine short segments, one a chapter: done ones filled, the current
    /// one as far as its questions go.
    fn rail(&self, step: (usize, usize), ink: &SetupInk) -> AnyElement {
        let chapter = self.screen().chapter();
        let segments = CHAPTERS.iter().enumerate().map(|(index, _)| {
            let filled = if index + 1 < chapter {
                1.0
            } else if index + 1 == chapter {
                (step.0 + 1) as f32 / step.1.max(1) as f32
            } else {
                0.0
            };
            div()
                .w(pt(l::RAIL_SEGMENT))
                .h(pt(l::RAIL))
                .rounded(pt(l::RAIL / 2.0))
                .overflow_hidden()
                .bg(color(ink.progress_track))
                .child(div().h_full().w(pt(l::RAIL_SEGMENT * filled)).bg(color(ink.progress_fill)))
        });
        let name = CHAPTERS[chapter - 1];
        div()
            .id("setup-rail")
            .role(gpui::Role::Label)
            .aria_label(SharedString::from(format!("Step {chapter} of {}, {name}", CHAPTERS.len())))
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(l::RAIL_LABEL_GAP))
            .child(div().flex().flex_row().gap(pt(l::RAIL_GAP)).children(segments))
            .child(ink_text(name, TextVariant::Label, ink.steps).font_weight(FontWeight(font::weight::SEMIBOLD)))
            .into_any_element()
    }

    fn status(&self, ink: &SetupInk, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let error = if self.error.is_empty() { self.importer.error.clone() } else { self.error.clone() };
        if error.is_empty() && self.notice.is_empty() {
            return None;
        }
        let bad = !error.is_empty();
        let tone = if bad { ink.danger } else { ink.success };
        Some(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(pt(space::SM))
                .child(icon_ink(
                    if bad { "exclamationmark.triangle" } else { "checkmark" },
                    tone,
                    geometry::ICON_SMALL,
                    IconWeight::Semibold,
                    window,
                    cx,
                ))
                .child(merlin_ui::style::spoken(
                    ink_text(SharedString::from(if bad { error } else { self.notice.clone() }), TextVariant::Label, tone)
                        .flex_1(),
                    "setup-status",
                    SharedString::from(if bad { self.error.clone() } else { self.notice.clone() }),
                ))
                .into_any_element(),
        )
    }

    /// The question's actions and the quiet links under them.
    fn actions(
        &mut self,
        values: &Values,
        ink: &SetupInk,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Vec<AnyElement>, Vec<AnyElement>) {
        let me = cx.entity().downgrade();
        let call = |f: fn(&mut Self, &mut Context<Self>)| {
            let me = me.clone();
            on_press(move |_, cx| {
                let _ = me.update(cx, f);
            })
        };
        let busy = self.busy || self.importer.busy;
        let back = circle("Back", "chevron.left", busy, ink, call(|w, cx| w.advance(Move::Back, cx)), window, cx);
        let skip = || call(|w, cx| w.advance(Move::Skip, cx));
        let screen = self.screen();
        let mut actions = Vec::new();
        let mut links = Vec::new();
        if self.code_entry {
            actions.push(back);
            let typed = !self.code.read(cx).text().trim().is_empty();
            if self.code_review.is_some() {
                actions.push(primary("Apply setup code", self.busy, ink, call(|w, cx| w.apply_code(cx)), window, cx));
            } else {
                actions.push(primary("Review code", self.busy || !typed, ink, call(|w, cx| w.review_code(cx)), window, cx));
            }
        } else if screen == Screen::Import {
            let ready = self.importer.ready();
            actions.push(back);
            if self.importer.ran() {
                actions.push(primary("Continue", busy, ink, call(|w, cx| w.advance(Move::Next, cx)), window, cx));
                if !self.importer.failed().is_empty() {
                    actions.push(secondary(
                        "Try again",
                        None,
                        self.importer.busy,
                        ink,
                        call(|w, cx| {
                            let failed = w.importer.failed();
                            w.run_import(Some(failed), cx);
                        }),
                        window,
                        cx,
                    ));
                }
            } else {
                let label = if self.importer.busy { "Importing…" } else { "Import" };
                actions.push(primary(
                    label,
                    busy || !ready || self.importer.categories.is_empty(),
                    ink,
                    call(|w, cx| w.run_import(None, cx)),
                    window,
                    cx,
                ));
                actions.push(quiet("Skip", busy, ink, skip(), window, cx));
            }
            if ready {
                links = import_links(&self.importer, &me, ink, window, cx);
            }
        } else if screen == Screen::Finish {
            actions.push(back);
            actions.push(primary("Start browsing", self.busy, ink, call(|w, cx| w.start_browsing(cx)), window, cx));
            actions.push(secondary("Take the Tour", None, self.busy, ink, call(|w, cx| w.take_tour(cx)), window, cx));
            links.push(text_button(
                "Copy a setup code for another Mac",
                Some("doc.on.doc"),
                self.busy,
                ink,
                call(|w, cx| w.copy_code(cx)),
                window,
                cx,
            ));
        } else {
            if screen != Screen::Source {
                actions.push(back);
            }
            let n = values.favorites.len();
            let label = if screen == Screen::Cli && self.wants_cli && !self.installed {
                "Install".to_owned()
            } else if screen == Screen::Favorites && n > 0 {
                format!("Pin {n} {}", if n == 1 { "site" } else { "sites" })
            } else {
                "Continue".to_owned()
            };
            let disabled = self.busy
                || (screen == Screen::Source && self.progress.source.is_empty())
                || (screen == Screen::System && !self.host_options);
            actions.push(primary(label, disabled, ink, call(|w, cx| w.advance(Move::Next, cx)), window, cx));
            actions.push(quiet("Skip", busy, ink, skip(), window, cx));
            if screen == Screen::Source {
                let first = self.entries.len() == 1 && !self.had_source;
                let label = if first { "Start browsing with defaults" } else { "Start browsing" };
                actions.push(secondary(label, None, self.busy, ink, call(|w, cx| w.start_browsing(cx)), window, cx));
                links.push(text_button(
                    "Use a setup code",
                    Some("doc.on.doc"),
                    false,
                    ink,
                    call(|w, cx| {
                        w.error.clear();
                        w.code_entry = true;
                        cx.notify();
                    }),
                    window,
                    cx,
                ));
                if !theme(cx).reduce_motion {
                    links.push(text_button(
                        "Replay intro",
                        Some("play"),
                        false,
                        ink,
                        call(|w, cx| w.replay_intro(cx)),
                        window,
                        cx,
                    ));
                }
            }
        }
        (actions, links)
    }

    fn replay_intro(&mut self, cx: &mut Context<Self>) {
        self.opening = true;
        self.film_ended = false;
        self.film_in_view = None;
        if let Some(film) = &self.film {
            film.set(false, false);
        }
        // A new take: the old film lets go of its view.
        self.film = None;
        self.film_view = None;
        self.wants_film = true;
        self.set_offset(0.0);
        cx.notify();
    }

    fn preview(&self, values: &Values, layout: &Layout, ink: &SetupInk, window: &mut Window, cx: &mut App) -> AnyElement {
        let width = if layout.compact { layout.frame } else { layout.stage_width };
        let height = layout.stage_height;
        if self.screen() == Screen::Cli {
            return stage(CLI_SUMMARY.to_owned(), terminal(values.installed, width, ink), width, height);
        }
        let system_dark =
            window.appearance() == gpui::WindowAppearance::Dark || window.appearance() == gpui::WindowAppearance::VibrantDark;
        let dark = match values.mode {
            AppearanceMode::Dark => true,
            AppearanceMode::Light => false,
            AppearanceMode::System => system_dark,
        };
        let preset =
            (self.screen() == Screen::Source).then(|| browser(&self.progress.source).map(|b| browser_preset(b.id))).flatten();
        let side = preset.as_ref().map_or(values.sidebar(), |p| p.layout == TabsPlace::Side);
        let pick = |key: SimpleKey| {
            preset
                .as_ref()
                .and_then(|p| p.shell.get(key).cloned())
                .unwrap_or_else(|| merlin_state::setup::current(&values.shell, key))
        };
        let address = pick(SimpleKey::address_bar);
        let toolbar = pick(SimpleKey::toolbar_color);
        let shape = Shape {
            top: !side,
            address_in_sidebar: side && address.as_str() == Some("sidebar"),
            dark,
            site_color: !matches!(toolbar.as_str(), Some("workspace" | "white")),
            frame: if values.shell.borderless_mode { 0.0 } else { values.shell.page_frame as f32 },
            accent: values.accent,
            theme: values.shell.workspace_theme.clone(),
            favorites: values.favorites.clone(),
        };
        let mode = if dark { AppearanceMode::Dark } else { AppearanceMode::Light };
        let fit = g::MOCK_MAX_WIDTH.min(width).min(height * g::MOCK_ASPECT).max(0.0);
        let label = summary(&shape, if values.mode == AppearanceMode::System { mode } else { values.mode });
        stage(label, mock_window(&shape, fit, ink, window, cx), width, height)
    }

    /// The current question: rail, heading, answers, actions; the preview beside it.
    fn body(
        &mut self,
        values: &Values,
        layout: &Layout,
        ink: &SetupInk,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let me = cx.entity().downgrade();
        let screen = self.screen();
        let route_now = route(&self.progress, values.layout, values.glass_available, self.importable().is_some());
        let question: Vec<Screen> = route_now.iter().copied().filter(|s| s.chapter() == screen.chapter()).collect();
        let step = (question.iter().position(|s| *s == screen).unwrap_or(0), question.len());
        let import_name = self.importer.browser.map_or("your browser", |(_, name)| name);
        let (title, detail) = if self.code_entry {
            (
                "Bring your Merlin setup".to_owned(),
                if self.code_review.is_some() {
                    "Check what it changes, then apply it."
                } else {
                    "Paste a code copied from Merlin on another Mac."
                }
                .to_owned(),
            )
        } else if screen == Screen::Import {
            (format!("Bring your {import_name} things along"), screen.heading().1.to_owned())
        } else {
            (screen.heading().0.to_owned(), screen.heading().1.to_owned())
        };
        let compact = layout.compact;
        let (size, line) = if compact { (l::COMPACT_TITLE, l::COMPACT_TITLE_LINE) } else { (l::TITLE, l::TITLE_LINE) };
        let answers = if screen == Screen::Import && !self.code_entry {
            import_page(&self.importer, &me, ink, window, cx)
        } else {
            page(screen, values, &me, ink, window, cx)
        };
        let (actions, links) = self.actions(values, ink, window, cx);
        let status = self.status(ink, window, cx);
        let mut preview = Some(self.preview(values, layout, ink, window, cx));
        let rail = self.rail(step, ink);
        let column = div()
            .flex()
            .flex_col()
            .when(compact, |d| d.w_full().max_w(pt(l::COMPACT_COLUMN)))
            .when(!compact, |d| d.w(pt(l::COLUMN)))
            .child(rail)
            .child(
                div()
                    .id("setup-title")
                    .role(gpui::Role::Heading)
                    .aria_label(SharedString::from(title.clone()))
                    .mt(pt(l::HEADER_GAP))
                    .text_size(pt(size))
                    .line_height(pt(line))
                    .font_weight(FontWeight(font::weight::SEMIBOLD))
                    .text_color(color(ink.title))
                    .child(SharedString::from(title)),
            )
            .child(
                div()
                    .mt(pt(l::TITLE_GAP))
                    .text_size(pt(l::BODY))
                    .line_height(pt(l::BODY_LINE))
                    .text_color(color(ink.subtitle))
                    .child(SharedString::from(detail)),
            )
            .when(compact, |d| d.child(div().mt(pt(l::ANSWERS_GAP)).children(preview.take())))
            .child(div().mt(pt(l::ANSWERS_GAP)).flex().flex_col().gap(pt(l::OPTION_GAP)).children(answers))
            .when_some(status, |d, status| d.child(div().mt(pt(l::OPTION_GAP * 2.0)).child(status)))
            .child(div().mt(pt(l::ACTIONS_GAP)).flex().flex_row().flex_wrap().items_center().gap(pt(space::SM)).children(actions))
            .when(!links.is_empty(), |d| {
                d.child(
                    div()
                        .mt(pt(l::OPTION_GAP * 2.0))
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_x(pt(l::LINK_GAP))
                        .children(links),
                )
            });
        let row = div()
            .w(pt(layout.frame))
            .flex()
            .flex_row()
            .items_start()
            .gap(pt(layout.column_gap))
            .when(compact, |d| d.justify_center())
            .when(!compact, |d| d.justify_between())
            .child(column);
        match preview {
            Some(preview) => row.child(div().mt(pt(font::line::LABEL + l::HEADER_GAP)).child(preview)).into_any_element(),
            None => row.into_any_element(),
        }
    }

    /// An earlier or later chapter: what was chosen, and a way back to it.
    fn summary(
        &self,
        entry: &Entry,
        before: bool,
        layout: &Layout,
        ink: &SetupInk,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let me = cx.entity().downgrade();
        let target = entry.screen;
        let action = if before {
            text_button(
                "Change this answer",
                Some("pencil"),
                self.busy,
                ink,
                on_press(move |_, cx| {
                    let _ = me.update(cx, |w, cx| w.edit(target, cx));
                }),
                window,
                cx,
            )
        } else {
            let current = self.screen();
            text_button(
                "Back to the current question",
                Some("arrow.down"),
                false,
                ink,
                on_press(move |_, cx| {
                    let _ = me.update(cx, |w, cx| {
                        let y = w.page_top(current).unwrap_or(0.0);
                        w.go_to(y, 1.0, cx);
                    });
                }),
                window,
                cx,
            )
        };
        div()
            .w(pt(layout.frame))
            .flex()
            .flex_col()
            .items_start()
            .child(
                div()
                    .when(layout.compact, |d| d.w_full())
                    .when(!layout.compact, |d| d.w(pt(l::COLUMN)))
                    .flex()
                    .flex_col()
                    .gap(pt(l::TITLE_GAP))
                    .child(
                        ink_text(CHAPTERS[entry.screen.chapter() - 1], TextVariant::Label, ink.steps)
                            .font_weight(FontWeight(font::weight::SEMIBOLD)),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("setup-summary-{}", entry.screen.as_str())))
                            .role(gpui::Role::Heading)
                            .aria_label(SharedString::from(entry.title.clone()))
                            .text_size(pt(l::SUMMARY_TITLE))
                            .line_height(pt(l::SUMMARY_LINE))
                            .font_weight(FontWeight(font::weight::SEMIBOLD))
                            .text_color(color(ink.title))
                            .child(SharedString::from(entry.title.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(pt(space::SM))
                            .when(before, |d| {
                                d.child(icon_ink("checkmark", ink.success, geometry::ICON_SMALL, IconWeight::Bold, window, cx))
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(pt(l::BODY))
                                    .line_height(pt(l::BODY_LINE))
                                    .text_color(color(ink.subtitle))
                                    .child(SharedString::from(entry.detail.clone())),
                            ),
                    )
                    .child(action),
            )
            .into_any_element()
    }
}

impl gpui::Focusable for SetupWizard {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SetupWizard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ink = setup_ink::LIGHT;
        let reduce = theme(cx).reduce_motion;
        self.glass_available = window.liquid_glass_available();
        if self.wants_film {
            self.wants_film = false;
            self.start_film(window, cx);
        }
        let viewport = window.viewport_size();
        let (width, height) = (f32::from(viewport.width), f32::from(viewport.height));
        let h = f64::from(height).max(1.0);
        let layout = Layout::new(width, height);
        let y = self.offset();
        // The film plays while it is the place in view.
        let at_opening = self.opening && y < h * 0.97;
        if self.opening && !at_opening {
            self.enter(cx);
        }
        // The poster is drawn only under the film's page: once that has
        // scrolled away it goes, CPU and GPU copies (about 13 MB).
        if !(self.opening && y < h) {
            merlin_ui::artwork::forget("setup-flight-poster", window, cx);
        }
        if let Some(film) = &self.film {
            let wanted = (at_opening, at_opening && !self.muted);
            if self.film_in_view != Some(wanted) {
                self.film_in_view = Some(wanted);
                film.set(wanted.0, wanted.1);
            }
        }
        // A new chapter is laid out first, then travelled to.
        if let Some(mut arrival) = self.arrival {
            if arrival.wait > 0 {
                arrival.wait -= 1;
                self.arrival = Some(arrival);
                window.request_animation_frame();
            } else {
                self.arrival = None;
                if let Some(top) = self.page_top(arrival.screen) {
                    self.go_to(top, arrival.distance, cx);
                } else {
                    self.leaving = None;
                }
            }
        }
        let values = self.values(window, cx);
        let screen = self.screen();
        let active_index = self.entries.iter().position(|e| e.screen == screen).unwrap_or(0);
        let displayed = if self.leaving.is_some() || self.arrival.is_some() { self.entries.len() } else { active_index + 1 };
        let film_page = usize::from(self.opening);
        // Where each page starts, from the last layout, else a window apart.
        let mut stops: Vec<Stop> = if self.opening { vec![Stop { y: 0.0, station: 0.0 }] } else { vec![] };
        let mut tops = Vec::new();
        for (index, entry) in self.entries.iter().take(displayed).enumerate() {
            let measured = self
                .scroll
                .bounds_for_item(index + film_page)
                .map(|b| (f64::from(f32::from(b.top() - self.scroll.bounds().top())), f64::from(f32::from(b.size.height))));
            let (top, page_height) = measured.unwrap_or(((index + film_page) as f64 * h, h));
            tops.push((top, page_height));
            stops.push(Stop { y: top, station: entry.screen.station() as f64 });
        }
        let camera = travel_station(&stops, y, h);
        let mut pages: Vec<AnyElement> = Vec::new();
        if self.opening {
            let alpha = film_opacity(y, h) as f32;
            let mut film_page = div().relative().w_full().h(pt(height)).flex_none();
            if y < h {
                if let Some(poster) = merlin_ui::artwork::picture("setup-flight-poster", POSTER, None, cx) {
                    film_page =
                        film_page.child(
                            div().absolute().left_0().top(pt(y as f32)).w(pt(width)).h(pt(height)).child(
                                gpui::img(gpui::ImageSource::Render(poster)).size_full().object_fit(gpui::ObjectFit::Cover),
                            ),
                        );
                }
                if let Some(view) = &self.film_view {
                    film_page = film_page
                        .child(div().absolute().left_0().top(pt(y as f32)).w(pt(width)).h(pt(height)).child(view.clone()));
                }
                // The film fades into the snowfield as setup rises.
                if alpha < 1.0 {
                    film_page = film_page.child(
                        div()
                            .absolute()
                            .left_0()
                            .top(pt(y as f32))
                            .w(pt(width))
                            .h(pt(height))
                            .opacity(1.0 - alpha)
                            .child(snowfield(cx)),
                    );
                }
            }
            pages.push(film_page.into_any_element());
        }
        let entries = self.entries.clone();
        for (index, entry) in entries.iter().take(displayed).enumerate() {
            let active = entry.screen == screen;
            let (top, page_height) = tops[index];
            let bottom = top + (page_height - h).max(0.0);
            let (fade, drift) = if reduce { (1.0, 0.0) } else { merlin_state::setup::chapter_motion(y, top, bottom, h) };
            let content = if active {
                self.body(&values, &layout, &ink, window, cx)
            } else {
                self.summary(entry, index < active_index, &layout, &ink, window, cx)
            };
            pages.push(
                div()
                    .w_full()
                    .flex_none()
                    .min_h(pt(height))
                    .px(pt(layout.gutter))
                    .pt(pt(layout.hang))
                    .pb(pt(l::BOTTOM))
                    .flex()
                    .flex_col()
                    .items_center()
                    .when(!active, |d| d.justify_center())
                    .child(div().relative().top(pt(drift as f32)).opacity(fade as f32).child(content))
                    .into_any_element(),
            );
        }
        // The film's view takes the wheel from the document behind it, so
        // while the film is in view its wheel moves the document from here.
        let me = cx.entity().downgrade();
        let wheel = gpui::canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                window.on_mouse_event(move |event: &gpui::ScrollEvent, phase, window, cx| {
                    if phase != gpui::DispatchPhase::Capture {
                        return;
                    }
                    let delta = event.delta.pixel_delta(window.line_height()).y;
                    let _ = me.update(cx, |this, cx| {
                        if !this.film_covers() {
                            return;
                        }
                        this.tween = None;
                        this.leaving = None;
                        let max = f64::from(f32::from(this.scroll.max_offset().y));
                        this.set_offset((this.offset() - f64::from(f32::from(delta))).clamp(0.0, max));
                        cx.notify();
                    });
                });
            },
        )
        .absolute()
        .size_0();
        let probe = std::env::var_os(SCROLL_PROBE).is_some();
        let journey = div()
            .id("setup-journey")
            .role(gpui::Role::ScrollView)
            .aria_label("Setup journey")
            .when(probe, |d| d.aria_value(SharedString::from(format!("{:.4} {:.4}", y / h, camera))))
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .on_scroll(cx.listener(|this, _, _, cx| {
                this.tween = None;
                this.leaving = None;
                cx.notify();
            }))
            .flex()
            .flex_col()
            .children(pages);
        // The wordmark and the cue to scroll, over the film.
        let film_alpha = if self.opening && at_opening { film_opacity(y, h) as f32 } else { 0.0 };
        let wordmark = merlin_ui::artwork::picture("setup-wordmark", WORDMARK, Some(art::WORDMARK), cx);
        let overlay = (film_alpha > 0.0).then(|| {
            div()
                .absolute()
                .inset_0()
                .opacity(film_alpha)
                .when_some(wordmark, |d, image| {
                    d.child(
                        div()
                            .absolute()
                            .top(pt(geometry::TITLEBAR))
                            .left(pt(geometry::TITLEBAR))
                            .w(pt(g::FILM_WORDMARK_WIDTH))
                            .h(pt(g::FILM_WORDMARK_HEIGHT))
                            .child(merlin_ui::artwork::picture_element(image).size_full()),
                    )
                })
                .when(self.film_ended, |d| {
                    d.child(
                        div()
                            .absolute()
                            .bottom(pt(space::XL))
                            .left_0()
                            .right_0()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(pt(space::SM))
                            .child(ink_text("Scroll to set up", TextVariant::Body, art::CUE))
                            .child(div().w(pt(geometry::HAIRLINE)).h(pt(font::line::TITLE)).bg(color(art::CUE_LINE))),
                    )
                })
        });
        div()
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .font_family(merlin_theme::tokens::setup_typeface::FONT_FAMILY)
            .bg(color(ink.canvas))
            .child(div().absolute().inset_0().child(snowfield(cx)))
            .child(journey)
            .when_some(overlay, |d, overlay| d.child(overlay))
            .child(wheel)
            .child(merlin_ui::gesture::drag_region("setup-drag").absolute().top_0().left_0().right_0().h(pt(geometry::TITLEBAR)))
    }
}

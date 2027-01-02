//! A window's state at work (`state/window.tsx`, the start of
//! `state/actions.ts`): the store, the engine, and what the window's views
//! may ask for. Views never call the engine; they call these, and failures
//! become notices.

#![allow(dead_code, reason = "the window's views call the rest as phase 3 ports them")]

use std::rc::Rc;
use std::sync::Arc;

use gpui::{AppContext as _, Context, Entity, Subscription};
use merlin_protocol::{Answer, Call, EngineEvent, Snapshot, Tab};
use merlin_state::space_manager::{SpaceEffect, SpaceFacts, SpaceManager};
use merlin_state::store::{BrowserState, BrowserStore, Effect, SpaceMove};

use crate::engine::Engine;
use crate::prefs::{self, Prefs};

pub struct WindowModel {
    store: BrowserStore,
    engine: Rc<Engine>,
    /// The last download just finished: its ring stays full a moment.
    pub(crate) downloads_finishing: bool,
    downloads_running: usize,
    finishing_timer: Option<gpui::Task<()>>,
    /// Outstanding history and bookmark icon lookups, by page key.
    pub(crate) favicon_loads: std::collections::HashSet<String>,
    /// Only missing tab icons in the current viewport are queued.
    pub(crate) visible_icons: crate::actions::VisibleIcons,
    /// When tabs' hover cards open and close.
    pub(crate) cards: crate::hover_card::CardGate,
    pub(crate) card_timer: Option<gpui::Task<()>>,
    /// The window itself, to ask where the pointer is while it is outside.
    pub(crate) host: Option<merlin_macos::root::HostWindow>,
    /// Watches for the peeking tabs to be left alone.
    pub(crate) peek_open: Option<gpui::Task<()>>,
    pub(crate) peek_close: Option<gpui::Task<()>>,
    /// Hidden with the pointer on the edge already, the tabs wait for it to
    /// leave the edge once before it brings them out.
    pub(crate) edge_waits: bool,
    /// The sidebar's edge is being dragged.
    pub(crate) resizing_sidebar: bool,
    /// The sidebar and bar share the read for each bookmark model revision.
    pub(crate) bar_bookmarks: Option<Rc<[merlin_protocol::BookmarkItem]>>,
    pub(crate) bar_marks: Option<crate::sidebar_bookmarks::BookmarkVersion>,
    /// Downloads taken out of their list, and when: they slide off first.
    pub(crate) departing_downloads: std::collections::HashMap<String, std::time::Instant>,
    /// The link under the pointer in one of the pages.
    pub(crate) page_link: Option<crate::link_pill::Link>,
    /// Buttons moved by a click or their shortcut.
    pub(crate) nudges: crate::nudges::Nudges,
    /// The setting Settings opens at.
    pub(crate) settings_at: Option<(merlin_state::settings::Section, &'static str)>,
    /// The spaces found in Arc, for the sheet that brings them.
    pub(crate) arc: Option<crate::arc_spaces::ArcSpaces>,
    pub(crate) finding_arc: bool,
    pub(crate) media_player: merlin_state::media_player::Player,
    pub(crate) chromium_routes: merlin_state::webkit_model::ChromiumRoutes,
    /// Numbers the address field's queries.
    pub(crate) query_counter: u64,
    /// Which space shows, and the tabs that join it.
    spaces: SpaceManager,
    /// Rows of the sidebar's list being dragged.
    pub(crate) row_drags: crate::row_drag::RowDrags,
    /// The same list's rows sliding, folding and arriving.
    pub(crate) list_motion: crate::list_motion::ListMotion,
    pub(crate) tile_drags: crate::tile_drag::TileDrags,
    /// Where the open folder has its small icons.
    pub(crate) folder_squares: std::rc::Rc<std::cell::Cell<merlin_ui::fan::Squares>>,
    /// Where the open folder's tile is, which a folding sidebar moves.
    pub(crate) folder_at: std::rc::Rc<std::cell::Cell<merlin_ui::popover::Frame>>,
    pub(crate) strip_drags: crate::strip_drag::StripDrags,
    /// Brings the tab switcher's previews up once its first press is held.
    pub(crate) switcher_hold: Option<gpui::Task<()>>,
    pub(crate) copied: crate::copied::Copied,
    /// Petals thrown up from a button, while they are in the air.
    pub(crate) petals: Option<merlin_ui::petals::Petals>,
    /// It is the compact window, opened from its field.
    pub(crate) compact: bool,
    /// Links opened behind the page, on their way to their tabs.
    pub(crate) landings: Vec<crate::lands::Landing>,
    /// Where the Space's icon is, and where its colour was just picked: the
    /// window's colours run out from there.
    pub(crate) space_spot: crate::spaces::Spot,
    pub(crate) picked: std::cell::Cell<Option<gpui::Point<gpui::Pixels>>>,
    pub(crate) pins: crate::pinned::Pins,
    /// What the tabs' pages are written in, and the one being translated.
    pub(crate) translations: crate::translate::Translations,
    pub(crate) note_clock: crate::note::NoteClock,
    /// The version this is the first start of, until it is said.
    pub(crate) news: Option<String>,
    pub(crate) corner: crate::corner::CornerClock,
    /// Answers that flew into the button of the page controls.
    pub(crate) site_nods: crate::prompt::Nods,
    _subscriptions: Vec<Subscription>,
}

impl std::fmt::Debug for WindowModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowModel").field("window_id", &self.store.window_id).finish_non_exhaustive()
    }
}

impl WindowModel {
    pub fn new(window_id: String, cx: &mut gpui::App) -> Entity<Self> {
        cx.new(|cx| {
            let subscriptions = vec![
                cx.observe_global::<Prefs>(|this: &mut Self, cx| {
                    // The spaces or the tabs' looks may have changed what shows;
                    // so may the sites chosen for WebKit.
                    this.store.refresh_overlay(&prefs::get(cx));
                    cx.notify();
                    this.sync_spaces(cx);
                    crate::webkit::reconcile(this, cx);
                }),
                cx.observe_self(Self::heed_translation),
            ];
            let engine = Engine::new(window_id.clone());
            prefs::load_browser_prefs(&engine, cx);
            Self {
                engine,
                store: BrowserStore::new(window_id),
                favicon_loads: std::collections::HashSet::new(),
                visible_icons: Default::default(),
                downloads_finishing: false,
                downloads_running: 0,
                finishing_timer: None,
                cards: crate::hover_card::card_gate(),
                card_timer: None,
                host: None,
                peek_open: None,
                peek_close: None,
                edge_waits: false,
                resizing_sidebar: false,
                bar_bookmarks: None,
                bar_marks: None,
                departing_downloads: Default::default(),
                page_link: None,
                nudges: Default::default(),
                settings_at: None,
                arc: None,
                finding_arc: false,
                media_player: Default::default(),
                chromium_routes: Default::default(),
                query_counter: 0,
                spaces: SpaceManager::default(),
                row_drags: crate::row_drag::RowDrags::default(),
                list_motion: crate::list_motion::ListMotion::default(),
                tile_drags: crate::tile_drag::TileDrags::default(),
                folder_squares: std::rc::Rc::default(),
                folder_at: std::rc::Rc::default(),
                strip_drags: crate::strip_drag::StripDrags::default(),
                switcher_hold: None,
                copied: crate::copied::Copied::default(),
                petals: None,
                compact: false,
                landings: Vec::new(),
                space_spot: Default::default(),
                picked: Default::default(),
                pins: crate::pinned::Pins::default(),
                translations: Default::default(),
                note_clock: Default::default(),
                corner: Default::default(),
                news: None,
                site_nods: crate::prompt::Nods::default(),
                _subscriptions: subscriptions,
            }
        })
    }

    pub fn window_id(&self) -> &str {
        &self.store.window_id
    }

    pub fn state(&self) -> &BrowserState {
        &self.store.state
    }

    pub fn engine(&self) -> &Rc<Engine> {
        &self.engine
    }

    pub(crate) fn store_mut(&mut self) -> &mut BrowserStore {
        &mut self.store
    }

    /// Shows a notice under the page.
    pub fn show_message(&mut self, text: &str, is_error: bool, cx: &mut Context<Self>) {
        self.store.show_status_message(text, is_error);
        cx.notify();
    }

    /// What the window shows.
    pub fn snapshot(&self) -> Option<&Arc<Snapshot>> {
        self.store.state.snapshot.as_ref()
    }

    pub(crate) fn player_tab(&mut self) -> Option<Arc<Tab>> {
        self.media_player.tab(&self.store.state)
    }

    pub fn active_tab(&self) -> Option<&Arc<Tab>> {
        self.snapshot()?.active_tab()
    }

    /// Changes the window's own state and redraws its views.
    pub fn update_state(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut BrowserState)) {
        change(&mut self.store.state);
        cx.notify();
    }

    /// Shows the engine's snapshot again with the window's own overlays
    /// (tab names and symbols, WebKit's pages).
    pub fn refresh_overlay(&mut self, prefs: &merlin_state::ShellPrefs, cx: &mut Context<Self>) {
        self.store.refresh_overlay(prefs);
        self.heed_corner(cx);
        cx.notify();
    }

    /// Keeps an icon, forgetting the oldest past the cache's limit.
    pub fn remember_favicon(&mut self, key: &str, url: &str, cx: &mut Context<Self>) {
        self.store.remember_favicon(key, url);
        cx.notify();
    }

    pub(crate) fn install_tab_icons(&mut self, icons: Vec<(String, merlin_ui::favicon::PreparedIcon)>, cx: &mut Context<Self>) {
        for (key, prepared) in icons {
            self.store.finish_tab_icon(key, || prepared.install(cx));
        }
        cx.notify();
    }

    /// Asks Chromium for the window's snapshot now (at start, and after a
    /// rebuild). True when one was accepted.
    pub fn read_snapshot(&mut self, cx: &mut Context<Self>) -> bool {
        match self.engine.call(&Call::WindowSnapshot { tab_updates: true, tab_splices: true, tab_ranges: true }) {
            Ok(Answer::Snapshot(snapshot)) => {
                let shown = self.tabs_shown();
                let accepted = self.store.accept_snapshot(*snapshot, &prefs::get(cx));
                self.follow_tabs(shown);
                self.settle_pins();
                cx.notify();
                self.sync_spaces(cx);
                self.finish_joining(cx);
                self.finish_link_drop(cx);
                if accepted {
                    crate::pinned_links::remember(&self.store.window_id, &self.store.state.pinned_homes);
                    crate::webkit::reconcile(self, cx);
                    self.follow_downloads(cx);
                    self.drop_lost_card(cx);
                }
                accepted
            }
            Ok(_) => false,
            Err(error) => {
                self.store.fail(error.0);
                cx.notify();
                false
            }
        }
    }

    /// Forgets the shown snapshot, so the next one is drawn whatever its
    /// revision (Reload Interface).
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        let window_id = self.store.window_id.clone();
        self.store = BrowserStore::new(window_id);
        cx.notify();
    }

    /// One engine event for this window.
    pub fn handle_event(&mut self, mut event: EngineEvent, cx: &mut Context<Self>) {
        if self.engine.receive(&event) {
            return;
        }
        if let EngineEvent::PageLink { tab_id, text, .. } = &event {
            self.point_at_link(tab_id, text, cx);
            return;
        }
        let mut window_only = false;
        if let EngineEvent::Snapshot { snapshot } = &mut event {
            let previous = self.store.state.engine_snapshot.as_deref();
            if previous.is_some_and(|old| old.session == snapshot.session && old.revision >= snapshot.revision) {
                return;
            }
            window_only = snapshot.tab_update.as_ref().is_some_and(|update| update.splice.is_none())
                && snapshot.tabs.is_empty()
                && previous.is_some_and(|old| old.active_tab_id == snapshot.active_tab_id);
            if !merlin_state::store::expand_tabs(previous, snapshot) {
                self.read_snapshot(cx);
                return;
            }
        }
        // These events cannot change tab membership, routing, downloads or
        // space selection. Keep the notification for their own UI changes.
        let local = matches!(
            event,
            EngineEvent::HistorySwipe { .. }
                | EngineEvent::OmniboxResults { .. }
                | EngineEvent::AddressFocus { .. }
                | EngineEvent::AddressRevert { .. }
                | EngineEvent::EngineError { .. }
        );
        let before = self.store.state.engine_snapshot.clone();
        let shown = self.tabs_shown();
        let effects = self.store.handle_event(event, &prefs::get(cx));
        self.follow_tabs(shown);
        self.heed_copied(cx);
        self.heed_notes(cx);
        self.settle_pins();
        cx.notify();
        if local || window_only {
            debug_assert!(effects.is_empty());
            if window_only {
                self.follow_downloads(cx);
            }
            self.drop_lost_card(cx);
            return;
        }
        let after = &self.store.state.engine_snapshot;
        if !matches!((&before, after), (Some(b), Some(a)) if Arc::ptr_eq(b, a)) && after.is_some() {
            crate::pinned_links::remember(&self.store.window_id, &self.store.state.pinned_homes);
            crate::webkit::reconcile(self, cx);
        }
        for effect in effects {
            self.run_effect(effect, cx);
        }
        self.sync_spaces(cx);
        self.finish_joining(cx);
        self.finish_link_drop(cx);
        self.watch_landings(before.as_deref(), cx);
        self.follow_downloads(cx);
        self.drop_lost_card(cx);
    }

    fn tabs_shown(&self) -> bool {
        self.snapshot().is_some_and(|s| s.modal.sidebar_hidden != Some(true))
    }

    /// Notices the tabs being hidden, which `shown` says they weren't.
    fn follow_tabs(&mut self, shown: bool) {
        if shown && !self.tabs_shown() {
            self.tabs_went();
        }
    }

    /// Holds the downloads ring full for a moment after the last one ends.
    fn follow_downloads(&mut self, cx: &mut Context<Self>) {
        let running = self
            .snapshot()
            .map_or(0, |s| s.downloads.iter().filter(|d| d.state == merlin_protocol::DownloadState::Progress).count());
        if self.downloads_running > 0 && running == 0 {
            self.downloads_finishing = true;
            self.finishing_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(merlin_theme::motion::duration::RING_HOLD).await;
                let _ = this.update(cx, |this, cx| {
                    this.downloads_finishing = false;
                    cx.notify();
                });
            }));
        }
        self.downloads_running = running;
        self.heed_corner(cx);
    }

    /// Where a popover's button is; unchanged frames change nothing.
    pub fn set_anchor(
        &mut self,
        name: merlin_state::store::AnchorName,
        rect: merlin_state::geometry::Rect,
        cx: &mut Context<Self>,
    ) {
        if self.store.state.anchors.get(&name) != Some(&rect) {
            self.update_state(cx, |state| {
                state.anchors.insert(name, rect);
            });
        }
    }

    fn run_effect(&mut self, effect: Effect, cx: &mut Context<Self>) {
        match effect {
            Effect::Call(call) => {
                self.run(call, cx);
            }
            Effect::RetirePalette(panel) => {
                self.read_snapshot(cx);
                if let Some(call) = self.store.retire_palette_after(panel) {
                    self.run(call, cx);
                }
            }
            Effect::SpaceCommand { verb, arg, space_id } => {
                self.with_spaces(cx, |manager, facts| manager.command(facts, &verb, &arg, &space_id));
            }
            Effect::PanicInTimer => crate::gpui_app::later(|_| panic!("test.shell: an uncaught error from a timer")),
        }
    }

    /// Brings the space showing in line with Chromium's tabs and the spaces.
    pub(crate) fn sync_spaces(&mut self, cx: &mut Context<Self>) {
        self.with_spaces(cx, |manager, facts| manager.sync(facts));
    }

    /// Takes a step of the space manager with the window's facts, and
    /// carries out what it returns.
    pub(crate) fn with_spaces(
        &mut self,
        cx: &mut Context<Self>,
        step: impl FnOnce(&mut SpaceManager, &SpaceFacts<'_>) -> Vec<SpaceEffect>,
    ) {
        let mut step = Some(step);
        self.step_spaces(true, cx, &mut |manager, facts| step.take().map_or_else(Vec::new, |step| step(manager, facts)));
    }

    fn step_spaces(
        &mut self,
        first: bool,
        cx: &mut Context<Self>,
        step: &mut dyn FnMut(&mut SpaceManager, &SpaceFacts<'_>) -> Vec<SpaceEffect>,
    ) {
        let prefs = prefs::get(cx);
        let state = &self.store.state;
        let empty = std::collections::HashSet::new();
        let facts = SpaceFacts {
            snapshot: state.engine_snapshot.as_deref(),
            spaces: &prefs.spaces,
            closed: &prefs.closed_spaces,
            loaded: prefs.spaces_loaded,
            active: state.active_space.as_deref(),
            last_selected: &state.last_selected,
            deleting_data: cx.try_global::<crate::spaces::DeletingData>().map_or(&empty, |d| &d.0),
            now: crate::recovery::now_ms(),
        };
        let effects = step(&mut self.spaces, &facts);
        let mut shown = false;
        for effect in effects {
            match effect {
                // Every window hears of it and takes another step.
                SpaceEffect::Save { spaces, closed } => prefs::set_spaces(cx, spaces, closed),
                SpaceEffect::Call(call) => {
                    let told = matches!(call, Call::SpacesActivate { .. });
                    if !self.run(call, cx) && told {
                        self.spaces.forget_told();
                    }
                }
                SpaceEffect::Ask(request) => {
                    let answer = self.engine.request(&request, cx);
                    cx.spawn(async move |this, cx| {
                        if let Err(error) = answer.await {
                            let _ = this.update(cx, |this, cx| this.fail(error.0, cx));
                        }
                    })
                    .detach();
                }
                SpaceEffect::Show { id, direction } => {
                    let serial = self.store.state.space_move.map_or(1, |m| m.serial + 1);
                    self.store.state.active_space = Some(id);
                    if let Some(direction) = direction {
                        self.store.state.space_move = Some(SpaceMove { direction, serial });
                    }
                    self.refresh_overlay(&prefs::get(cx), cx);
                    shown = true;
                }
                SpaceEffect::SetActive(id) => {
                    if self.store.state.active_space != id {
                        self.store.state.active_space = id;
                        self.refresh_overlay(&prefs::get(cx), cx);
                    }
                }
                SpaceEffect::Remember { space, tab } => {
                    self.store.state.last_selected.insert(space, tab);
                }
                SpaceEffect::Fail(message) => self.fail(message, cx),
                SpaceEffect::DeleteData { space, data } => self.delete_space_data(space, data, cx),
            }
        }
        // What the window shows changed: look again, once.
        if shown && first {
            self.step_spaces(false, cx, &mut |manager, facts| manager.sync(facts));
        }
    }

    /// Runs a browser command; false (with a notice) when it fails.
    pub fn run(&mut self, call: Call, cx: &mut Context<Self>) -> bool {
        match self.engine.call(&call) {
            Ok(_) => true,
            Err(error) => {
                self.fail(error.0, cx);
                false
            }
        }
    }

    /// A failure the person should hear about: a notice.
    pub fn fail(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.store.fail(message);
        cx.notify();
    }

    /// Something done that shows elsewhere: a note over the page's foot.
    pub(crate) fn say(&mut self, symbol: &'static str, text: String, cx: &mut Context<Self>) {
        self.say_with(symbol, text, None, cx);
    }

    /// The same, with a button that undoes or changes it.
    pub(crate) fn say_with(
        &mut self,
        symbol: &'static str,
        text: String,
        act: Option<(&'static str, merlin_state::note::NoteAct)>,
        cx: &mut Context<Self>,
    ) {
        self.store.show_note(symbol, text, act);
        self.heed_notes(cx);
        cx.notify();
    }

    pub fn dismiss_status_message(&mut self, serial: u64, cx: &mut Context<Self>) {
        self.store.dismiss_status_message(serial);
        cx.notify();
    }
}

//! One browser window's interface (phase 1 spike: a tab list, a toolbar with
//! an address field, and the page).
//!
//! Chromium owns the tabs; this draws the latest snapshot and sends calls.
//! The active page is a native view GPUI shows beneath its content, in a
//! holder whose place the page slot reports: `attach_page` puts the page
//! inside it, and Chromium swaps pages in that same holder on a tab switch
//! (`RevealActivePage`) before the interface redraws.

use std::sync::Arc;
use std::time::Instant;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement, NativeView,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, div, prelude::FluentBuilder,
};
use merlin_macos::input::{Shortcut, Shortcuts};
use merlin_macos::page::PageHolder;
use merlin_macos::root::HostWindow;
use merlin_macos::window_state::{WindowButtons, WindowFacts, WindowWatch};
use merlin_protocol::vocabulary::ShellReport;
use merlin_protocol::{Call, EngineEvent, Tab, TabEngine};
use merlin_state::edge_tabs::{self, Edge};
use merlin_state::geometry::Rect;
use merlin_state::peek_motion::{Growth, growth};
use merlin_state::store::AnchorName;
use merlin_theme::Role;
use merlin_theme::motion::controls::divider as divider_motion;
use merlin_theme::motion::{Curve, curve, duration, presence};
use merlin_theme::tokens::{geometry, opacity, radius};
use merlin_ui::button::IconButton;
use merlin_ui::dismiss::CloseReason;
use merlin_ui::divider::Divider;
use merlin_ui::field::{FieldEvent, FieldKey, TextField};
use merlin_ui::motion::{use_eased, use_presence, use_shown, use_tween};
use merlin_ui::style::{CurrentTheme, Radius, Space, TextVariant, Tokens, pt, text, theme};
use merlin_ui::surface::{Elevation, Level, Panel, layer};
use merlin_ui::waiting::{TilesSize, lit, tiles_then, tiles_while};

use crate::model::WindowModel;
use crate::nudges::Nudged;
use crate::page_area::{CardFit, page_area};
use crate::rail::Rail;
use crate::status_line::status_line;
use crate::suggestions::AddressSheet;
use crate::toolbar::{ToolbarLayout, toolbar};
use merlin_ui::tabs_motion::{TabsFacts, TabsMotion};

pub struct BrowserWindow {
    window_id: String,
    pub(crate) model: Entity<WindowModel>,
    pub(crate) onboarding: Option<crate::onboarding::Onboarding>,
    /// Where Chromium's pages show: a split shows two.
    slots: [PageSlot; 2],
    /// The slot Chromium itself shows the next tab in, on a tab switch.
    main_slot: usize,
    /// What the slots hold.
    shown: ShownPages,
    split: SplitView,
    /// The sidebar or top tabs hiding, peeking and docking.
    tabs_motion: TabsMotion,
    /// Where the pointer was as the page began to slide over them or off them.
    slide_pointer: Option<gpui::Point<gpui::Pixels>>,
    /// The slot whose page last had the keyboard.
    focused_slot: Option<usize>,
    /// The peeked page's holder and view, and whether its page is in it.
    peek_holder: PageHolder,
    /// How the pages sit in their card, for what lies over them.
    page_fit: CardFit,
    peek_page: Option<NativeView>,
    /// An extension's popup page, in its popover.
    popup_holder: PageHolder,
    popup_page: Option<NativeView>,
    /// Where the WebKit pages show: the active tab's, or each side's of a
    /// split that shows WebKit.
    webkit_hosts: [merlin_macos::webkit::WebKitHost; 2],
    webkit_pages: [Option<NativeView>; 2],
    popup_attached: bool,
    /// The tab whose peeked page is in the card.
    peek_attached: Option<i64>,
    peek: PeekCard,
    host: HostWindow,
    address: Entity<TextField>,
    /// The naming dialog's field.
    naming: crate::naming::Naming,
    /// Find in page's field.
    find: crate::find_bar::FindBar,
    /// The command bar's and Run a Command's fields.
    palette: crate::palette::Palette,
    /// The new tab page's search field.
    start: crate::start_page::StartPage,
    /// The space shown and the colours it wore last, and the wave any new
    /// ones set out by this frame.
    wears: Option<(Option<String>, Option<merlin_state::workspace_theme::WorkspaceTheme>)>,
    wave: Option<merlin_ui::spread::Wave>,
    accents: merlin_ui::spread::Wardrobe<merlin_protocol::vocabulary::AppearanceAccent>,
    colours: Entity<crate::colour_panel::ColourPanel>,
    /// The new-tab pop-up's field.
    new_tab: crate::new_tab_popup::NewTabPopup,
    /// The browser's current question.
    prompt: crate::prompt::PromptView,
    /// History, bookmarks and downloads.
    library: crate::library::Library,
    settings: crate::settings::SettingsView,
    /// What is said over everything else.
    pub(crate) notices: crate::notices::Notices,
    editing: bool,
    /// The address field's text as last typed, and whether that was a deletion.
    address_text: String,
    deleting: bool,
    /// Ends editing a moment after the field lost focus.
    blur_task: Option<gpui::Task<()>>,
    /// The store's address focus and revert counts last acted on.
    address_focus: u64,
    address_revert: u64,
    drew_once: bool,
    /// `shell.report` "ready" was sent: a snapshot has been drawn.
    reported_ready: bool,
    /// Drawing panicked; the window shows its error boundary.
    failure: Option<Failure>,
    /// Hides the status message it was started for.
    status_timer: Option<(u64, gpui::Task<()>)>,
    /// The window's facts and its traffic lights.
    watch: Option<WindowWatch>,
    /// In macOS full screen (not a page's own fullscreen).
    mac_full_screen: bool,
    _shortcuts: Shortcuts,
    _subscriptions: Vec<Subscription>,
}

/// One place for a page of Chromium's, and the tab whose page is in it.
struct PageSlot {
    holder: PageHolder,
    page: Option<NativeView>,
    tab: Option<String>,
}

/// The pages in place: the active tab's, and a split's other side's.
#[derive(Clone, Debug, Default, PartialEq)]
struct ShownPages {
    active: Option<String>,
    beside: Option<String>,
    split: bool,
}

/// A split view's opening and closing.
#[derive(Default)]
struct SplitView {
    last: Option<merlin_protocol::Split>,
    /// The tab last shown on its own.
    alone: Option<String>,
    /// The side that was there first, or stays.
    stay: usize,
    /// What moves the line between its pages.
    divider: Option<Entity<Divider>>,
}

/// How much of the page the peeked page's card takes.
const PEEK_SHARE: (f64, f64) = (0.86, 0.9);

/// How the peeked page's card comes and goes.
#[derive(Default)]
struct PeekCard {
    /// The tab whose peek shows.
    tab: Option<i64>,
    /// The active tab then.
    beside: Option<String>,
    /// It came or went with its tab, so it is simply there or not.
    settled: bool,
    /// The middle of the link it grew out of, when that is known.
    from: Option<(f32, f32)>,
    /// Folding back before Chromium closes the page, so it still shows.
    folding: bool,
    /// Folded, and Chromium asked to close it: once is enough.
    closing: bool,
    /// Kept as a tab: it fades over the page it became.
    kept: bool,
    /// The one link hint left as its label was typed.
    hint: Option<((f32, f32), std::time::Instant)>,
}

/// Why a window's interface stopped, for its boundary and diagnostics.
#[derive(Clone, Debug)]
pub struct Failure {
    message: String,
    location: Option<String>,
    at_ms: u64,
    copied: bool,
}

impl BrowserWindow {
    pub fn new(window_id: String, host: HostWindow, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let slots = [(); 2].map(|()| {
            let holder = PageHolder::new();
            let page = holder
                .native_view(window, cx)
                .inspect_err(|error| log::error!("pages can't be shown in this window: {error:#}"))
                .ok();
            // Whatever part of it shows has the card's rounded corners.
            if let Some(page) = &page {
                page.set_round_visible_clip(true);
            }
            PageSlot { holder, page, tab: None }
        });
        let peek_holder = PageHolder::new();
        let peek_page = peek_holder.native_view(window, cx).ok();
        if let Some(page) = &peek_page {
            // It grows with its card, and stays put within it.
            page.set_scales_by_layer(true);
        }
        let popup_holder = PageHolder::new();
        let popup_page = popup_holder.native_view(window, cx).ok();
        let webkit_hosts = [merlin_macos::webkit::WebKitHost::new(), merlin_macos::webkit::WebKitHost::new()];
        let webkit_pages = [webkit_hosts[0].native_view(window, cx).ok(), webkit_hosts[1].native_view(window, cx).ok()];
        for page in webkit_pages.iter().flatten() {
            page.set_round_visible_clip(true);
        }
        let model = WindowModel::new(window_id.clone(), cx);
        model.update(cx, |model, _| model.host = Some(host));
        model.update(cx, crate::webkit::attach);
        let address =
            cx.new(|cx| TextField::new("Search or enter an address", cx).with_label("Address and search").handing_keys());
        let naming = crate::naming::Naming::new(cx);
        let find = crate::find_bar::FindBar::new(cx);
        let palette = crate::palette::Palette::new(cx);
        let start = crate::start_page::StartPage::new(cx);
        let colours = cx.new(|cx| crate::colour_panel::ColourPanel::new(&model, cx));
        let new_tab = crate::new_tab_popup::NewTabPopup::new(cx);
        let prompt = crate::prompt::PromptView::new(cx);
        let library = crate::library::Library::new(cx);
        let settings = crate::settings::SettingsView::new(cx);
        let subscriptions = vec![
            cx.subscribe_in(&address, window, Self::on_address_event),
            cx.subscribe_in(&naming.field, window, |this, _, event, _, cx| this.naming.on_event(&this.model, event, cx)),
            cx.subscribe_in(&find.field, window, |this, _, event, _, cx| this.find.on_event(&this.model, event, cx)),
            cx.subscribe_in(&palette.field, window, |this, _, event, _, cx| this.palette.on_field_event(&this.model, event, cx)),
            cx.observe(&colours, |_, _, cx| cx.notify()),
            cx.subscribe_in(&start.search.field, window, |this, _, event, window, cx| {
                this.start.on_event(&this.model, event, window, cx)
            }),
            cx.subscribe_in(&new_tab.search.field, window, |this, _, event, _, cx| this.new_tab.on_event(&this.model, event, cx)),
            cx.subscribe_in(&prompt.input, window, |this, _, event, window, cx| {
                this.prompt.on_input_event(&this.model, event, window, cx)
            }),
            cx.subscribe_in(&prompt.secret, window, |this, _, event, _, cx| this.prompt.on_secret_event(&this.model, event, cx)),
            cx.subscribe_in(&library.history_field, window, |this, _, event, _, cx| {
                this.library.on_search(&this.model, crate::library::SearchField::History, event, cx)
            }),
            cx.subscribe_in(&library.bookmarks_field, window, |this, _, event, _, cx| {
                this.library.on_search(&this.model, crate::library::SearchField::Bookmarks, event, cx)
            }),
            cx.subscribe_in(&library.downloads_field, window, |this, _, event, _, cx| {
                this.library.on_search(&this.model, crate::library::SearchField::Downloads, event, cx)
            }),
            cx.subscribe_in(&settings.search_field, window, |this, _, event, _, cx| {
                this.settings.on_search(&this.model, event, cx)
            }),
            cx.subscribe_in(&settings.config_field, window, |this, _, event, _, cx| this.settings.on_config(event, cx)),
            cx.subscribe_in(&library.name_field, window, |this, _, event, _, cx| this.library.on_editor(&this.model, event, cx)),
            cx.subscribe_in(&library.address_field, window, |this, _, event, _, cx| {
                this.library.on_editor(&this.model, event, cx)
            }),
            cx.subscribe_in(&palette.command, window, |this, _, event, _, cx| {
                this.palette.on_command_event(&this.model, event, cx)
            }),
            cx.observe_in(&model, window, Self::model_changed),
            cx.observe_global::<crate::prefs::SidebarPreview>(|_, cx| cx.notify()),
            cx.on_focus_lost(window, Self::restore_focus),
            cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() {
                    this.model.update(cx, |model, cx| model.tab_cycle_cancel(cx));
                    // Closing one can come back to this window, which is busy until this returns.
                    window.defer(cx, merlin_ui::dismiss::blur);
                }
                cx.notify();
            }),
            cx.observe_window_appearance(window, |_, _, cx| crate::look::system_appearance_changed(cx)),
        ];
        let me = cx.weak_entity();
        let app = cx.to_async();
        let shortcuts = Shortcuts::new(host, move |key| {
            me.update_in(&mut app.clone(), |this, window, cx| this.shortcut(key, window, cx)).unwrap_or(false)
        });
        let this = Self {
            window_id,
            model: model.clone(),
            colours,
            onboarding: None,
            slots,
            main_slot: 0,
            shown: ShownPages::default(),
            split: SplitView::default(),
            tabs_motion: TabsMotion::default(),
            slide_pointer: None,
            wears: None,
            wave: None,
            accents: Default::default(),
            focused_slot: None,
            peek_holder,
            page_fit: CardFit::default(),
            peek_page,
            popup_holder,
            popup_page,
            webkit_hosts,
            webkit_pages,
            popup_attached: false,
            peek_attached: None,
            peek: PeekCard::default(),
            host,
            address,
            naming,
            find,
            palette,
            start,
            new_tab,
            prompt,
            library,
            settings,
            notices: Default::default(),
            editing: false,
            address_text: String::new(),
            deleting: false,
            blur_task: None,
            address_focus: 0,
            address_revert: 0,
            drew_once: false,
            reported_ready: false,
            failure: None,
            status_timer: None,
            watch: None,
            mac_full_screen: false,
            _shortcuts: shortcuts,
            _subscriptions: subscriptions,
        };
        let mut this = this;
        let me = cx.entity().downgrade();
        this.watch = Some(WindowWatch::new(host, move |facts| {
            // AppKit reports from its own notifications, outside GPUI.
            let me = me.clone();
            crate::gpui_app::later(move |cx| {
                let _ = me.update(cx, |this, cx| this.window_facts(facts, cx));
            });
        }));
        // The watch's first report goes through GPUI's queue, which the
        // first window can be built before; its facts are taken here too.
        if let Some(facts) = this.watch.as_ref().map(WindowWatch::facts) {
            this.window_facts(facts, cx);
        }
        crate::trace::mark("initial-snapshot-start");
        model.update(cx, |model, cx| model.read_snapshot(cx));
        crate::trace::mark("initial-snapshot-ready");
        let (setup, regular) = model
            .read(cx)
            .snapshot()
            .map_or((false, false), |s| (s.onboarding, !s.private && s.kind != Some(merlin_protocol::WindowKind::Popup)));
        if regular && let Some(version) = crate::updates::take_news(!setup, cx) {
            model.update(cx, |model, cx| {
                model.news = Some(version);
                model.tell_news(cx);
            });
        }
        if setup {
            match crate::onboarding::Onboarding::new(window, cx) {
                Ok(setup) => {
                    window.focus(&setup.view.focus_handle(cx), cx);
                    this.onboarding = Some(setup);
                }
                Err(error) => {
                    log::error!("Could not open first-run setup: {error}");
                    let _ = model.read(cx).engine().call(&Call::SetupFinish {});
                }
            }
        }
        this
    }

    /// Rebuilds the interface from Chromium's latest snapshot (the ABI's
    /// `reload`, and "Reload Interface"). The pages carry on.
    pub fn rebuild(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        crate::trace::mark("rebuilt");
        self.failure = None;
        self.reported_ready = false;
        self.model.update(cx, |model, cx| {
            model.reset(cx);
            model.read_snapshot(cx);
        });
        cx.notify();
    }

    pub fn handle_event(&mut self, event: EngineEvent, window: &mut Window, cx: &mut Context<Self>) {
        // A newly focused command field needs its input client by the
        // next Core Animation commit. Keep text edits on the frame clock.
        let opening = match &event {
            EngineEvent::Snapshot { snapshot } => {
                snapshot.modal.palette.is_some() && self.model.read(cx).snapshot().is_none_or(|s| s.modal.palette.is_none())
            }
            EngineEvent::AddressFocus { .. } => true,
            _ => false,
        };
        self.model.update(cx, |model, cx| model.handle_event(event, cx));
        if opening {
            window.draw_this_turn();
        }
    }

    fn shortcut(&mut self, key: Shortcut, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if key == Shortcut::Quit {
            // A window that can't draw can't ask.
            return self.failure.is_none() && self.notices.press_quit(cx);
        }
        if key == Shortcut::QuitUp {
            self.notices.let_go(cx);
            return true;
        }
        if key == Shortcut::Escape {
            // A tab being dragged goes back.
            if self.model.update(cx, WindowModel::cancel_drags) {
                return true;
            }
            // Chromium closes a preview before its page hears the key, with
            // nothing left to fold: close it here. Otherwise it isn't ours.
            let previewing = self.peek.tab.is_some() && self.on_page(window, cx);
            if previewing && !self.peek.folding {
                self.close_peek(cx);
            }
            return previewing;
        }
        let seen = match key {
            Shortcut::Back => Some(Nudged::Back),
            Shortcut::Forward => Some(Nudged::Forward),
            Shortcut::Reload => Some(Nudged::Reload),
            _ => None,
        };
        if let Some(button) = seen {
            // Chromium or the page acts on it.
            self.model.update(cx, |model, _| model.nudge_awaited(button));
            return false;
        }
        let model = self.model.read(cx);
        let Some(snapshot) = model.snapshot() else { return false };
        if key == Shortcut::OpenInMerlin {
            // Elsewhere ⌘O is Chromium's, for a file.
            let compact = snapshot.kind == Some(merlin_protocol::WindowKind::Popup) && model.active_tab().is_some();
            if compact {
                self.model.update(cx, |model, cx| model.tell(merlin_protocol::Request::WindowsOpenAsTab {}, cx));
            }
            return compact;
        }
        if self.onboarding.is_some() || self.failure.is_some() || snapshot.kind == Some(merlin_protocol::WindowKind::Popup) {
            return false;
        }
        // Passthrough is for the sites that want every key.
        if key == Shortcut::ToggleTabs && snapshot.modal.mode == "Passthrough" && self.on_page(window, cx) {
            return false;
        }
        let state = model.state();
        let preview = model.tab_switcher().is_some();
        if matches!(key, Shortcut::TabUp | Shortcut::ControlUp) && state.tab_cycle.is_none() {
            return false;
        }
        if matches!(key, Shortcut::Cancel | Shortcut::Commit | Shortcut::Move { .. }) && !preview {
            return false;
        }
        // Control-T also cycles from a page. In a text field leave the
        // standard macOS transpose binding alone.
        if matches!(key, Shortcut::Cycle { letter: true, .. }) && !preview {
            let page_focused = self.native_pages().any(|page| page.focus_handle(cx).is_focused(window));
            if !page_focused || !model.can_start_control_t() {
                return false;
            }
        }
        let overlays =
            merlin_state::surfaces::overlays(snapshot, state.panel, state.popover, state.revealed_prompt_id.as_deref());
        if overlays.prompt.is_some() {
            self.model.update(cx, |model, cx| model.tab_cycle_cancel(cx));
            return false;
        }
        self.model.update(cx, |model, cx| match key {
            Shortcut::Cycle { forward, .. } | Shortcut::Move { forward } => model.tab_cycle_step(forward, cx),
            Shortcut::TabUp => model.tab_cycle_tab_up(cx),
            Shortcut::ControlUp => model.tab_cycle_end(cx),
            Shortcut::Commit => model.tab_cycle_commit(cx),
            Shortcut::Cancel | Shortcut::Escape => model.tab_cycle_cancel(cx),
            Shortcut::NewTab => {
                model.tab_cycle_cancel(cx);
                model.dismiss_for_tab_change(cx);
                model.nudge(Nudged::NewTab, cx);
                model.open_new_tab(cx);
            }
            Shortcut::Back
            | Shortcut::Forward
            | Shortcut::Reload
            | Shortcut::OpenInMerlin
            | Shortcut::Quit
            | Shortcut::QuitUp => {}
            Shortcut::ToggleTabs => {
                model.command("sidebar", cx);
            }
            Shortcut::CommandMenu => {
                model.command("palette menu", cx);
            }
        });
        if matches!(key, Shortcut::Cycle { .. } | Shortcut::Move { .. }) && self.model.read(cx).shown_switcher().is_some() {
            window.draw_this_turn();
        }
        true
    }

    /// Window activity, screen edges and the title bar's clickable depth.
    fn window_facts(&mut self, facts: WindowFacts, cx: &mut Context<Self>) {
        if self.model.read(cx).state().window_key && !facts.key {
            self.notices.let_go(cx);
        }
        self.mac_full_screen = facts.full_screen;
        self.model.update(cx, |model, cx| {
            let state = model.state();
            let edges = (facts.left_edge, facts.top_edge);
            if state.window_key != facts.key
                || state.ambient_motion != facts.ambient_motion
                || state.screen_edges != edges
                || state.window_buttons_max_center != facts.window_buttons_max_center
            {
                model.update_state(cx, |state| {
                    state.window_key = facts.key;
                    state.ambient_motion = facts.ambient_motion;
                    state.screen_edges = edges;
                    state.window_buttons_max_center = facts.window_buttons_max_center;
                });
            }
            model.tell_news(cx);
        });
        cx.notify();
    }

    /// The window's state changed: follow it outside drawing.
    fn model_changed(&mut self, model: Entity<WindowModel>, window: &mut Window, cx: &mut Context<Self>) {
        if self.onboarding.is_some() && model.read(cx).snapshot().is_none_or(|s| s.onboarding) {
            cx.notify();
            return;
        }
        let finished_setup = self.onboarding.take().is_some();
        let (appearance, focus, revert, message) = {
            let state = model.read(cx).state();
            (
                state.snapshot.as_ref().map(|s| s.appearance),
                state.address_focus,
                state.address_revert,
                state.status_message.as_ref().map(|m| m.serial),
            )
        };
        // A command result or error shows briefly.
        if message != self.status_timer.as_ref().map(|(serial, _)| *serial) {
            self.status_timer = message.map(|serial| {
                let model = model.downgrade();
                let task = cx.spawn(async move |_, cx| {
                    cx.background_executor().timer(merlin_theme::motion::duration::STATUS_MESSAGE).await;
                    let _ = model.update(cx, |model, cx| model.dismiss_status_message(serial, cx));
                });
                (serial, task)
            });
        }
        if let Some(appearance) = appearance {
            crate::look::set_appearance(appearance, cx);
        }
        self.sync_page(window, cx);
        self.sync_peek(window, cx);
        if finished_setup {
            self.restore_focus(window, cx);
        }
        if focus != self.address_focus {
            self.address_focus = focus;
            // A new-tab pop-up takes it instead, and on a start page the
            // page's own field does, as it draws.
            let popup = matches!(
                self.model.read(cx).state().panel,
                Some(merlin_state::store::Panel::NewTab | merlin_state::store::Panel::Location)
            );
            if !popup && !self.active_tab(cx).is_some_and(|tab| crate::start_page::on_start_page(&tab)) {
                self.edit_address(window, cx);
            }
        }
        if revert != self.address_revert {
            self.address_revert = revert;
            if self.editing {
                self.end_editing(cx);
                self.focus_page(window, cx);
            }
        }
        cx.notify();
    }

    /// The views Chromium's pages show in, a preview's too.
    fn native_pages(&self) -> impl Iterator<Item = &NativeView> {
        self.slots.iter().filter_map(|slot| slot.page.as_ref()).chain(&self.peek_page)
    }

    fn active_tab(&self, cx: &gpui::App) -> Option<Arc<Tab>> {
        self.model.read(cx).active_tab().cloned()
    }

    /// The split the active tab is in.
    fn active_split(&self, cx: &gpui::App) -> Option<merlin_protocol::Split> {
        let snapshot = self.model.read(cx).snapshot()?;
        let active = snapshot.active_tab_id.as_ref()?;
        snapshot.split.clone().filter(|split| split.tabs.len() == 2 && split.tabs.contains(active))
    }

    fn tab(&self, id: &str, cx: &gpui::App) -> Option<Arc<Tab>> {
        self.model.read(cx).snapshot()?.tabs.iter().find(|tab| tab.id == id).cloned()
    }

    /// Puts the active tab's page in its slot, and a split's other page in
    /// the other. A page keeps its slot while it shows, so choosing the
    /// other side of a split moves neither.
    fn sync_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The page is in place whenever the tab isn't on the start page, as
        // the page area shows it: a page left from the start page stays
        // covered (`Tab.start`) until it draws, which it can only do here.
        let shows = |tab: &Arc<Tab>| !merlin_state::format::is_start_url(Some(&tab.url)) && tab.crashed != Some(true);
        let split = self.active_split(cx);
        let active = self.active_tab(cx);
        let beside = split
            .as_ref()
            .and_then(|split| split.tabs.iter().find(|id| active.as_ref().is_none_or(|tab| tab.id != **id)))
            .and_then(|id| self.tab(id, cx));
        let mut wanted = ShownPages {
            active: active.filter(shows).map(|tab| tab.id.clone()),
            beside: beside.filter(shows).map(|tab| tab.id.clone()),
            split: split.is_some(),
        };
        if wanted == self.shown {
            return;
        }
        let Some(engine) = merlin_abi::engine() else {
            return;
        };
        if !self.slots.iter().all(|slot| slot.holder.in_window()) {
            return;
        }
        let changed = wanted.active != self.shown.active;
        let switched = changed && self.shown.active.is_some();
        if switched {
            if self.editing {
                self.end_editing(cx);
            }
            if matches!(
                self.model.read(cx).state().panel,
                Some(merlin_state::store::Panel::NewTab | merlin_state::store::Panel::Location)
            ) {
                self.model.update(cx, |model, cx| model.close_panel(cx));
            }
        }
        let slot_of = |id: &Option<String>| {
            let id = id.as_ref()?;
            self.slots.iter().position(|slot| slot.tab.as_ref() == Some(id))
        };
        // Without a split Chromium has already shown a chosen tab in the
        // main slot; only a split that just ended leaves it in the other.
        let front = if wanted.split || self.shown.split {
            slot_of(&wanted.active).or_else(|| slot_of(&wanted.beside).map(|slot| 1 - slot)).unwrap_or(self.main_slot)
        } else {
            self.main_slot
        };
        let ends = self.shown.split && !wanted.split;
        for (index, id) in [(1 - front, &mut wanted.beside), (front, &mut wanted.active)] {
            let slot = &mut self.slots[index];
            let placed = slot.tab == *id;
            if !placed && let Some(old) = slot.tab.take() {
                engine.detach_page(&self.window_id, &old, slot.holder.raw());
            }
            // On a tab switch Chromium may have emptied the main slot for the
            // new page, so a page kept there goes in again. The active one
            // takes the keyboard as it does, so only when it has changed.
            if placed && index == front && !changed && !ends {
                continue;
            }
            *id = id.take().filter(|tab| engine.attach_page(&self.window_id, tab, slot.holder.raw()).is_some());
            if id.is_some() {
                slot.holder.fit();
            }
            slot.tab.clone_from(id);
        }
        if !wanted.split && wanted.active.is_some() {
            self.main_slot = front;
        }
        let shown = wanted.active.is_some();
        self.shown = wanted;
        if shown && changed {
            self.move_focus(window, cx);
        }
        if shown && changed && (window.focused(cx).is_none() || (switched && self.address.focus_handle(cx).is_focused(window))) {
            self.focus_page(window, cx);
        }
    }

    /// Whether the keyboard is with a page, or with nothing.
    fn on_page(&self, window: &Window, cx: &gpui::App) -> bool {
        window.focused(cx).is_none_or(|focused| self.native_pages().any(|page| page.focus_handle(cx) == focused))
    }

    /// The keyboard follows the active page into its slot. A slot shown for
    /// the first time takes it a frame later, and only then can Chromium's
    /// page have it.
    fn move_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.slots[self.front_slot()].page.as_ref().map(|page| page.focus_handle(cx)) else { return };
        if page.is_focused(window) || window.focused(cx).is_none() || !self.on_page(window, cx) {
            return;
        }
        window.focus(&page, cx);
        self.focused_slot = Some(self.front_slot());
        cx.on_next_frame(window, move |_, window, cx| {
            cx.on_next_frame(window, move |this, window, cx| {
                if page.is_focused(window) {
                    this.run(Call::PageFocus {}, cx);
                }
            });
        });
    }

    /// The keyboard went to a page, by a click in it: in a split, that
    /// side becomes the active one.
    fn follow_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused = |slot: &PageSlot| slot.page.as_ref().is_some_and(|page| page.focus_handle(cx).is_focused(window));
        let slot = self.slots.iter().position(focused);
        if std::mem::replace(&mut self.focused_slot, slot) == slot || !self.shown.split {
            return;
        }
        let tab = slot.and_then(|slot| self.slots[slot].tab.clone());
        if let Some(tab_id) = tab.filter(|tab| self.shown.beside.as_ref() == Some(tab)) {
            cx.on_next_frame(window, move |this, _, cx| {
                // Unless another tab has been picked since.
                if this.active_split(cx).is_some_and(|split| split.tabs.contains(&tab_id)) {
                    this.run(Call::TabsActivate { tab_id }, cx);
                }
            });
        }
    }

    /// The slot the active tab's page is in, or goes in next.
    fn front_slot(&self) -> usize {
        let active = self.shown.active.as_ref();
        self.slots.iter().position(|slot| active.is_some() && slot.tab.as_ref() == active).unwrap_or(self.main_slot)
    }

    /// Follows the active tab's peek: opened or closed in the tab, or come
    /// and gone with it.
    fn follow_peek(&mut self, cx: &gpui::App) {
        let model = self.model.read(cx);
        let Some(snapshot) = model.snapshot() else { return };
        let tab = snapshot.peek.as_ref().map(|peek| peek.tab);
        let beside = snapshot.active_tab_id.clone();
        if tab == self.peek.tab {
            self.peek.beside = beside;
            return;
        }
        let kept = tab.is_none() && self.peek.kept;
        // Kept as a tab, the page is in front too, but its card fades.
        let settled = beside != self.peek.beside && !kept;
        let from = match tab {
            Some(_) if settled => None,
            Some(_) => self.peeked_link(),
            None => self.peek.from,
        };
        self.peek = PeekCard { tab, beside, settled, from, kept, ..PeekCard::default() };
    }

    /// Puts the active tab's peeked page in its card, once the card is in
    /// the window, and takes it out when there is none.
    fn sync_peek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.note_hint(cx);
        self.follow_peek(cx);
        let tab = self.peek.tab;
        if tab == self.peek_attached {
            return;
        }
        let Some(engine) = merlin_abi::engine() else { return };
        if tab.is_none() {
            engine.detach_page(&self.window_id, "peek", self.peek_holder.raw());
            self.peek_attached = None;
            if self.peek_page.as_ref().is_some_and(|page| page.focus_handle(cx).is_focused(window)) {
                self.focus_page(window, cx);
            }
        } else if self.peek_holder.in_window() {
            if engine.attach_page(&self.window_id, "peek", self.peek_holder.raw()).is_none() {
                return;
            }
            self.peek_holder.fit();
            self.peek_attached = tab;
            // The keyboard goes to it, as to any page that opens, unless
            // something is being typed: GPUI's focus first, then Chromium's,
            // which attaching it again gives once GPUI's has settled.
            if let Some(page) = self.peek_page.as_ref().filter(|_| self.on_page(window, cx)) {
                window.focus(&page.focus_handle(cx), cx);
                cx.on_next_frame(window, |_, window, cx| {
                    cx.on_next_frame(window, |this, _, _| {
                        if let Some(engine) = merlin_abi::engine().filter(|_| this.peek_attached.is_some()) {
                            engine.attach_page(&this.window_id, "peek", this.peek_holder.raw());
                        }
                    });
                });
            }
        }
    }

    /// The link hint left once its label is all but typed: the engine opens
    /// it without another word.
    fn note_hint(&mut self, cx: &gpui::App) {
        let Some(modal) = self.model.read(cx).snapshot().map(|s| &s.modal) else { return };
        let Some(hints) = modal.hints.as_ref() else { return };
        let typed = modal.hint_prefix.as_deref().unwrap_or_default();
        let mut left = hints.iter().filter(|hint| hint.label.starts_with(typed));
        let page = self.model.read(cx).state().anchors.get(&AnchorName::Page).copied();
        self.peek.hint = match (left.next(), left.next(), page) {
            (Some(hint), None, Some(page)) => {
                Some((((page.x + hint.x) as f32, (page.y + hint.y) as f32), std::time::Instant::now()))
            }
            _ => None,
        };
    }

    /// Where the link just opened as a preview is: clicked, or hinted.
    fn peeked_link(&self) -> Option<(f32, f32)> {
        [merlin_macos::input::last_click(self.host), self.peek.hint]
            .into_iter()
            .flatten()
            .filter(|(_, when)| when.elapsed() < merlin_theme::motion::duration::PEEK_LINK)
            .max_by_key(|(_, when)| *when)
            .map(|(at, _)| at)
    }

    /// Closes the preview: folded back into its link first, page and all.
    fn close_peek(&mut self, cx: &mut Context<Self>) {
        if self.peek.from.is_some() && !theme(cx).reduce_motion {
            self.peek.folding = true;
            cx.notify();
        } else {
            self.model.update(cx, |model, cx| model.run(Call::PeekClose {}, cx));
        }
    }

    /// An extension's popup; its page goes in once the popover is drawn.
    fn extension_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let open = self.model.read(cx).snapshot().is_some_and(|s| s.extension_popup.is_some());
        if open != self.popup_attached {
            cx.on_next_frame(window, |this, _, cx| this.sync_popup(cx));
        }
        crate::extensions::extension_popup(&self.model, self.popup_page.clone(), window, cx)
    }

    /// Puts an extension's popup page in its popover, once the popover is
    /// in the window, and takes it out when the popup closes.
    fn sync_popup(&mut self, cx: &mut Context<Self>) {
        let open = self.model.read(cx).snapshot().is_some_and(|s| s.extension_popup.is_some());
        if open == self.popup_attached {
            return;
        }
        let Some(engine) = merlin_abi::engine() else { return };
        if !open {
            engine.detach_page(&self.window_id, "extension-popup", self.popup_holder.raw());
            self.popup_attached = false;
        } else if self.popup_holder.in_window()
            && engine.attach_page(&self.window_id, "extension-popup", self.popup_holder.raw()).is_some()
        {
            self.popup_holder.fit();
            self.popup_attached = true;
        }
    }

    /// Peek (`page/PeekOverlay.tsx`): a link (the `gf` hint, `:peek`) in a
    /// card floating over the dimmed page, read without leaving the tab.
    /// The close button or a press on the page around it dismiss it; Open
    /// in Tab keeps the page as a tab beside the current one. It belongs to
    /// its tab: another tab in front hides it until that one is back.
    /// Chromium takes Escape and ⌘↩ in the page itself.
    fn peek_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = theme(cx);
        let peek = self.model.read(cx).snapshot().and_then(|s| s.peek.clone());
        self.follow_peek(cx);
        // The page goes into the card once the card is drawn.
        if self.peek.tab != self.peek_attached {
            cx.on_next_frame(window, |this, window, cx| this.sync_peek(window, cx));
        }
        let open = peek.is_some() && !self.peek.folding;
        let reduce = theme.reduce_motion;
        // Out of its link when that is known, otherwise as a dialog opens.
        let grown = use_shown(
            "peek-grow",
            (open && self.peek.from.is_some()).then_some(()),
            (duration::PEEK_GROW, duration::PEEK_FOLD),
            curve::MOVE,
            reduce,
            window,
            cx,
        );
        let risen = use_presence("peek-card", open && self.peek.from.is_none(), presence::DIALOG, reduce, window, cx);
        if self.peek.folding && grown.is_none() && !self.peek.closing {
            // Folded: now the page can go.
            self.peek.closing = true;
            cx.on_next_frame(window, |this, _, cx| {
                if this.peek.closing && !this.model.update(cx, |model, cx| model.run(Call::PeekClose {}, cx)) {
                    (this.peek.folding, this.peek.closing) = (false, false);
                }
                cx.notify();
            });
        }
        let progress = if self.peek.settled { open.then_some(1.0) } else { grown.map(|(_, progress)| progress).or(risen) };
        let progress = progress?;
        let shown = merlin_ui::motion::use_latest("peek-shown", peek.clone(), window, cx)?;
        let host = merlin_state::format::display_host(&shown.url);
        let title = if !shown.title.is_empty() {
            shown.title.clone()
        } else if !host.is_empty() {
            host.clone()
        } else {
            "Loading…".to_owned()
        };
        let me = cx.entity().downgrade();
        let close = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            let _ = me.update(cx, |this, cx| this.close_peek(cx));
        };
        let keep = cx.entity().downgrade();
        let scrim_close = close.clone();
        let header = div()
            .h(pt(geometry::PEEK_HEADER))
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(Space::Sm.value()))
            .pl(pt(Space::Md.value() + Space::Xs.value()))
            .pr(pt(Space::Sm.value()))
            .child(tiles_then(
                "peek-loading",
                shown.loading,
                TilesSize::Small,
                |_, cx| crate::sidebar_bookmarks::page_icon(&self.model, &shown.url, cx),
                window,
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(lit(
                        "peek-title",
                        shown.loading,
                        |theme| {
                            text(title.clone(), TextVariant::Body, None, theme)
                                .weight(merlin_ui::style::Weight::Medium)
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                        },
                        window,
                        cx,
                    ))
                    .when(!host.is_empty() && host != title, |names| {
                        names.child(
                            text(host.clone(), TextVariant::Caption, Some(Role::TextSecondary), &theme)
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap(),
                        )
                    }),
            )
            .child(
                merlin_ui::button::Button::new("peek-promote", "Open in Tab")
                    .size(merlin_ui::button::ButtonSize::Small)
                    .icon("arrow.up.forward.app")
                    .on_click(move |_, _, cx| {
                        let _ = keep.update(cx, |this, cx| {
                            this.peek.kept = this.model.update(cx, |model, cx| model.run(Call::PeekPromote {}, cx));
                        });
                    }),
            )
            .child(IconButton::new("peek-close", "Close Peek", "xmark").on_click(close));
        let page = self.peek_page.clone().map(|page| page.into_any_element());
        // Over the page alone: the other tabs are a click away meanwhile.
        let area = self.model.read(cx).state().anchors.get(&AnchorName::Page).copied().unwrap_or_else(|| {
            let bounds = window.viewport_size();
            Rect { x: 0.0, y: 0.0, width: f32::from(bounds.width).into(), height: f32::from(bounds.height).into() }
        });
        let (wide, tall) = (area.width * PEEK_SHARE.0, area.height * PEEK_SHARE.1);
        let page_height = tall as f32 - geometry::PEEK_HEADER - Space::Sm.value();
        let card = Panel::new()
            .fill(Role::SurfaceDialog)
            .radius(Radius::Dialog)
            .elevation(Elevation::Dialog)
            .size_full()
            .flex()
            .flex_col()
            .child(header)
            // Inset so the page's corners (rounded by Chromium) sit inside the card's.
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .mx(pt(Space::Sm.value()))
                    .mb(pt(Space::Sm.value()))
                    .fill(Role::ContentBackground, &theme)
                    // As tall as it will be: the card opens over it.
                    .child(div().w_full().h(pt(page_height)).flex().flex_col().children(page)),
            );
        let rest =
            Rect { x: area.x + (area.width - wide) / 2.0, y: area.y + (area.height - tall) / 2.0, width: wide, height: tall };
        let placed = match self.peek.from.filter(|_| grown.is_some()) {
            Some((x, y)) => {
                let (w, h) = geometry::PEEK_LINK;
                let link =
                    Rect { x: f64::from(x - w / 2.0), y: f64::from(y - h / 2.0), width: f64::from(w), height: f64::from(h) };
                growth(&link, &rest, progress)
            }
            None => {
                let (opacity, shift, _) = presence::DIALOG.style(progress, false);
                Growth { rect: Rect { y: rest.y + shift, ..rest }, scale: 1.0, opacity }
            }
        };
        let overlay = div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("peek-scrim")
                    .absolute()
                    .left(pt(area.x as f32))
                    .top(pt(area.y as f32))
                    .w(pt(area.width as f32))
                    .h(pt(area.height as f32))
                    .rounded_t(pt(self.page_fit.top))
                    .rounded_b(pt(self.page_fit.bottom))
                    .fill(Role::Scrim, &theme)
                    .opacity(progress as f32)
                    .on_click(scrim_close),
            )
            // Kept, its page is the tab's already, under the last of the shade.
            .children((!self.peek.kept).then(|| {
                div()
                    .id("peek-card")
                    .role(gpui::Role::Dialog)
                    .aria_label(SharedString::from(format!("Peek: {title}")))
                    .absolute()
                    .left(pt(placed.rect.x as f32))
                    .top(pt(placed.rect.y as f32))
                    .w(pt(placed.rect.width as f32))
                    .h(pt(placed.rect.height as f32))
                    .opacity(placed.opacity as f32)
                    .when(placed.scale != 1.0, |card| card.scale(placed.scale as f32))
                    .child(card)
            }));
        Some(layer(Level::Dialog, overlay).into_any_element())
    }

    /// A pop-up a page opened (`window/PopupWindow.tsx`: sign-in windows,
    /// payment pages). It shows who it belongs to and the page, nothing
    /// else, so it can't pass for a browser window. A video gone fullscreen
    /// shows alone.
    fn popup_window(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = theme(cx);
        let (tab, fullscreen) = {
            let model = self.model.read(cx);
            (model.active_tab().cloned(), model.snapshot().is_some_and(|s| s.fullscreen == Some(true)))
        };
        // Chromium's security state and formatting, as the address field shows them.
        let badge = merlin_state::security::security_badge(tab.as_ref().and_then(|t| t.security));
        let host = tab.as_ref().map_or_else(String::new, |tab| {
            let parts = merlin_state::format::address_parts(&tab.url, tab.display_url.as_deref(), tab.display_host.as_deref());
            merlin_state::format::left_to_right(&parts.host)
        });
        let tone = match badge.tone {
            merlin_state::security::BadgeTone::SiteSecure => Role::SiteSecure,
            merlin_state::security::BadgeTone::SiteInsecure => Role::SiteInsecure,
            merlin_state::security::BadgeTone::Danger => Role::Danger,
        };
        let loading = tab.as_ref().is_some_and(|t| t.loading);
        let model = self.model.clone();
        let compact = self.model.read(cx).compact;
        let bar = (!fullscreen && compact).then(|| {
            let bar = crate::compact::bar(Some(&self.model), &SharedString::default(), window, cx);
            crate::compact::bar_ground(0.0, &theme)
                .relative()
                .flex_none()
                .child(merlin_ui::gesture::drag_region("popup-drag").absolute().inset_0())
                .child(bar)
        });
        let bar = bar.or_else(|| {
            (!fullscreen).then(|| {
                div()
                    .relative()
                    .h(pt(geometry::TITLEBAR))
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(pt(Space::Xs.value()))
                    .pr(pt(Space::Sm.value()))
                    .fill(Role::TitlebarBackground, &theme)
                    .border_b(pt(geometry::HAIRLINE))
                    .border_color(merlin_ui::style::color(theme.colors.get(Role::ToolbarDivider)))
                    .child(merlin_ui::gesture::drag_region("popup-drag").absolute().inset_0())
                    .child(div().w(pt(geometry::SIDEBAR_COLLAPSED_INSET)).flex_none())
                    .child(
                        IconButton::new("popup-site", format!("{}. Show site information", badge.label), badge.icon)
                            .size(merlin_ui::button::IconButtonSize::Small)
                            .tone(tone)
                            .on_click(move |_, _, cx| {
                                model.update(cx, |model, cx| {
                                    model.run(Call::SiteInfo {}, cx);
                                });
                            }),
                    )
                    .child(div().flex_1().min_w_0().child(
                        text(host, TextVariant::Label, None, &theme).overflow_hidden().text_ellipsis().whitespace_nowrap(),
                    ))
                    .children(tiles_while("popup-loading", loading, TilesSize::Small, window, cx))
                    .children(tab.as_ref().map(|_| crate::compact::open_in_merlin(&self.model, window)))
            })
        });
        let pages = self.pages(CardFit::default(), window, cx);
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .fill(Role::ContentBackground, &theme)
            .children(bar)
            .child(page_area(&self.model, pages, CardFit::default(), None, Vec::new(), window, cx))
            .children(self.naming.render(&self.model.clone(), window, cx))
            .children(self.notice(window, cx))
            .into_any_element()
    }

    /// What is said over everything else in the window, if anything is.
    fn notice(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.notices.render(&self.model.clone(), self.host, self.mac_full_screen, window, cx)
    }

    /// Runs a browser command; a failure becomes a notice.
    fn run(&self, call: Call, cx: &mut gpui::App) {
        self.model.update(cx, |model, cx| {
            model.run(call, cx);
        });
    }

    /// GPUI keeps the handle of a removed field alive. Once its last frame
    /// goes away, restore the underlying page unless another field took
    /// focus in the meantime. This also covers clicks on suggestions,
    /// dismissal of the command bar and the end of Find.
    fn restore_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.failure.is_some() {
            return;
        }
        if let Some(setup) = &self.onboarding {
            window.focus(&setup.view.focus_handle(cx), cx);
            return;
        }
        let Some(tab) = self.active_tab(cx) else { return };
        if crate::start_page::on_start_page(&tab) {
            window.focus(&self.start.search.field.focus_handle(cx), cx);
        } else if tab.crashed != Some(true) {
            self.focus_page(window, cx);
        }
    }

    /// Gives the keyboard back to the page: GPUI's focus first, which moves
    /// AppKit's first responder, then Chromium's own focus.
    fn focus_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab(cx)
            && tab.engine == Some(TabEngine::Webkit)
        {
            let side = self
                .model
                .read(cx)
                .snapshot()
                .and_then(|s| s.split.as_ref())
                .and_then(|split| split.tabs.iter().position(|id| id == &tab.id))
                .unwrap_or(0);
            if let Some(Some(page)) = self.webkit_pages.get(side) {
                window.focus(&page.focus_handle(cx), cx);
                if crate::webkit::focus(&tab.id, cx) {
                    return;
                }
            }
        }
        if let Some(page) = &self.slots[self.front_slot()].page {
            window.focus(&page.focus_handle(cx), cx);
        }
        self.run(Call::PageFocus {}, cx);
    }

    fn edit_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.blur_task = None;
        // A start page's field starts empty; any other, with the whole address.
        let text = self
            .active_tab(cx)
            .filter(|tab| !merlin_state::format::is_start_url(Some(&tab.url)))
            .map(|tab| tab.url.clone())
            .unwrap_or_default();
        self.address.update(cx, |field, cx| field.set_text(text.clone(), cx));
        self.address_text = text;
        self.deleting = false;
        self.editing = true;
        window.focus(&self.address.focus_handle(cx), cx);
        cx.notify();
    }

    /// Editing ends: the suggestions close and the site shows again.
    fn end_editing(&mut self, cx: &mut Context<Self>) {
        self.blur_task = None;
        self.editing = false;
        self.model.update(cx, |model, cx| model.stop_suggesting(cx));
    }

    /// Has the field show the rest of the address Return would open, unless
    /// another row has been chosen. While an answer is on its way it keeps
    /// what is left of the last one.
    fn complete_address(&self, cx: &mut Context<Self>) {
        use merlin_state::omnibox::{answered, inline_completion};
        let omnibox = self.model.read(cx).state().omnibox.as_ref();
        if answered(omnibox) {
            let first = omnibox.filter(|omnibox| omnibox.selected <= 0);
            let rest = inline_completion(first, &self.address_text, self.deleting).to_owned();
            self.address.update(cx, |field, _| field.set_completion(&rest));
        }
    }

    /// Return opens the highlighted suggestion, or what was typed with
    /// its completion, as Chromium's own field does; ⌘Return in a new tab.
    fn submit_address(&mut self, new_tab: bool, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.address.read(cx);
        let (text, completion) = (field.text().to_owned(), field.completion().to_owned());
        if text.trim().is_empty() {
            return;
        }
        let selected = self.model.read(cx).state().omnibox.as_ref().map_or(-1, |o| o.selected);
        self.blur_task = None;
        self.editing = false;
        self.model.update(cx, |model, cx| {
            if selected >= 0 {
                model.open_suggestion(selected as usize, new_tab, new_tab, cx);
            } else {
                model.submit_address(text + &completion, new_tab, new_tab, cx);
            }
        });
        self.focus_page(window, cx);
    }

    /// A suggestion was pressed: it opens, and the keyboard goes back to
    /// the page. `command`: pressed with Command.
    fn open_suggestion(&mut self, index: usize, command: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.blur_task = None;
        self.editing = false;
        self.model.update(cx, |model, cx| model.open_suggestion(index, command, command, cx));
        self.focus_page(window, cx);
        cx.notify();
    }

    /// A press beside the field's panel ends editing, and the keyboard goes
    /// back to the page unless the press took it. A window going to the back
    /// only closes the list.
    fn close_address(&mut self, reason: CloseReason, window: &mut Window, cx: &mut Context<Self>) {
        if reason == CloseReason::Blur {
            return self.model.update(cx, |model, cx| model.stop_suggesting(cx));
        }
        self.end_editing(cx);
        cx.notify();
        cx.defer_in(window, |this, window, cx| {
            if this.address.focus_handle(cx).is_focused(window) {
                this.focus_page(window, cx);
            }
        });
    }

    fn on_address_event(&mut self, field: &Entity<TextField>, event: &FieldEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            FieldEvent::Changed => {
                // Typing always edits, even if the focus went missing.
                self.editing = true;
                self.blur_task = None;
                let text = field.read(cx).text().to_owned();
                // The same text again is a completion turned down.
                self.deleting = text.len() < self.address_text.len() || text == self.address_text;
                self.address_text = text.clone();
                let deleting = self.deleting;
                self.model.update(cx, |model, cx| {
                    model.suggest(&text, deleting, merlin_state::omnibox::SearchOwner::Address, None, cx);
                });
            }
            FieldEvent::Key(FieldKey::Down) => self.model.update(cx, |model, cx| model.move_suggestion(1, cx)),
            FieldEvent::Key(FieldKey::Up) => self.model.update(cx, |model, cx| model.move_suggestion(-1, cx)),
            FieldEvent::Key(FieldKey::Tab) => {
                let completion = field.read(cx).completion().to_owned();
                if !completion.is_empty() {
                    field.update(cx, |field, cx| field.append(&completion, window, cx));
                }
            }
            FieldEvent::Submit => self.submit_address(false, window, cx),
            FieldEvent::Key(FieldKey::CommandReturn) => self.submit_address(true, window, cx),
            FieldEvent::Cancel => {
                // Escape leaves the field; an open popover closes too.
                self.model.update(cx, |model, cx| {
                    model.escape_popover(cx);
                });
                self.end_editing(cx);
                self.focus_page(window, cx);
            }
            FieldEvent::Focused => self.blur_task = None,
            FieldEvent::Blurred => {
                // Let a click on a suggestion land before the list goes away.
                self.blur_task = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(merlin_theme::motion::duration::BASE).await;
                    let _ = this.update(cx, |this, cx| {
                        this.end_editing(cx);
                        cx.notify();
                    });
                }));
            }
        }
        cx.notify();
    }
}

impl Focusable for BrowserWindow {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.address.focus_handle(cx)
    }
}

impl BrowserWindow {
    /// Drawing panicked: show the boundary and tell Chromium, which logs it.
    pub fn fail(&mut self, message: String, location: Option<String>, _window: &mut Window, cx: &mut Context<Self>) {
        log::error!("Merlin's interface failed in window {}: {message}", self.window_id);
        let report = Call::ShellReport {
            state: ShellReport::Failed,
            message: Some(truncate(&message, 4096).to_owned()),
            stack: location.as_deref().map(|location| truncate(location, 32 * 1024).to_owned()),
        };
        // Straight to the engine: the store may be what failed.
        if let Err(error) = self.model.read(cx).engine().call(&report) {
            log::warn!("shell.report: {error}");
        }
        self.failure = Some(Failure { message, location, at_ms: crate::recovery::now_ms(), copied: false });
        cx.notify();
    }

    fn copy_diagnostics(&mut self, cx: &mut Context<Self>) {
        let Some(failure) = self.failure.as_mut() else { return };
        let text = merlin_state::recovery::interface_diagnostics(
            &self.window_id,
            merlin_macos::system::release_version().as_deref(),
            &failure.message,
            failure.at_ms,
            failure.location.as_deref(),
        );
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        failure.copied = true;
        cx.notify();
    }

    /// What a window shows when its interface failed (`InterfaceBoundary.tsx`):
    /// the tabs are still open in Chromium, so it offers to start the
    /// interface again, and to copy what went wrong.
    fn render_boundary(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        use merlin_theme::Role;
        use merlin_theme::tokens::geometry;
        use merlin_ui::button::{Button, ButtonVariant};
        use merlin_ui::style::{Space, TextVariant, Tokens, pt, text, theme};
        let theme = theme(cx);
        let copied = self.failure.as_ref().is_some_and(|f| f.copied);
        let actions = div()
            .flex()
            .flex_row()
            .gap_t(Space::Sm)
            .pad_top(Space::Sm)
            .child(
                Button::new("copy-diagnostics", "Copy Diagnostics")
                    .on_click(cx.listener(|this, _, _, cx| this.copy_diagnostics(cx))),
            )
            .child(
                Button::new("reload-interface", "Reload Interface")
                    .variant(ButtonVariant::Primary)
                    .on_click(cx.listener(|this, _, window, cx| this.rebuild(window, cx))),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .fill(Role::WindowBackground, &theme)
            .child(merlin_ui::gesture::drag_region("boundary-drag").w_full().h(pt(geometry::TOOLBAR)))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(merlin_ui::feedback::empty_state(
                        "exclamationmark.triangle",
                        "This window\u{2019}s interface stopped working",
                        Some("Your tabs are still open. Reload the interface to get them back.".into()),
                        Some(actions.into_any_element()),
                        window,
                        cx,
                    ))
                    .when(copied, |area| {
                        area.child(text(
                            "Copied. Nothing from your pages is included.",
                            TextVariant::Caption,
                            Some(Role::TextSecondary),
                            &theme,
                        ))
                    }),
            )
            .into_any_element()
    }

    /// Tells Chromium the interface has drawn its first snapshot.
    fn report_ready(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reported_ready || self.model.read(cx).snapshot().is_none() {
            return;
        }
        self.reported_ready = true;
        let engine = self.model.read(cx).engine().clone();
        let holder = self.slots[self.main_slot].holder.clone();
        let window_id = self.window_id.clone();
        window.on_next_frame(move |_, _| {
            // Even a fresh window showing only Start has a final viewport.
            // Register it once so an immediate navigation can use its size
            // before a snapshot asks us to attach the new page.
            if holder.in_window()
                && let Some(host) = merlin_abi::engine()
            {
                let _ = host.attach_page(&window_id, "page-holder", holder.raw());
            }
            let ready = Call::ShellReport { state: ShellReport::Ready, message: None, stack: None };
            if let Err(error) = engine.call(&ready) {
                log::warn!("shell.report: {error}");
            }
        });
    }
}

fn truncate(text: &str, limit: usize) -> &str {
    if text.len() <= limit {
        return text;
    }
    let mut end = limit;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

impl Render for BrowserWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.failure.is_none() {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.render_content(window, cx))) {
                Ok(content) => {
                    self.report_ready(window, cx);
                    // A row says what Command would do while it is held.
                    let command = cx.listener(|this, _: &gpui::ModifiersChangedEvent, _, cx| {
                        if merlin_state::omnibox::offers_open_tab(this.model.read(cx).state().omnibox.as_ref()) {
                            cx.notify();
                        }
                    });
                    let root = merlin_ui::dismiss::window_root(content, window, cx);
                    return div().size_full().on_modifiers_changed(command).child(root).into_any_element();
                }
                Err(payload) => {
                    let message = merlin_macos::input::panic_message(payload.as_ref());
                    self.fail(message, crate::recovery::last_location(), window, cx);
                }
            }
        }
        self.render_boundary(window, cx)
    }
}

impl BrowserWindow {
    fn render_content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.model.read(cx).state().fail_in_render {
            self.model.update(cx, |model, cx| model.update_state(cx, |state| state.fail_in_render = false));
            panic!("test.shell: a failure while drawing");
        }
        self.model.update(cx, |model, _| model.list_motion.begin());
        self.follow_focus(window, cx);
        // Dragged tabs let go outside it leave for a window of their own.
        let viewport = window.viewport_size();
        let size = (f64::from(f32::from(viewport.width)), f64::from(f32::from(viewport.height)));
        if self.model.read(cx).state().window_size != size {
            self.model.update(cx, |model, cx| model.update_state(cx, |state| state.window_size = size));
        }
        if !self.drew_once {
            self.drew_once = true;
            let window_id = self.window_id.clone();
            window.on_next_frame(move |_, _| {
                crate::trace::mark("content-appeared");
                crate::host::content_appeared(&window_id);
            });
        }
        if let Some(setup) = &self.onboarding {
            let setup = div().relative().size_full().child(setup.view.clone());
            return setup.children(self.notice(window, cx)).into_any_element();
        }
        if self.model.read(cx).snapshot().is_some_and(|s| s.kind == Some(merlin_protocol::WindowKind::Popup)) {
            return self.popup_window(window, cx);
        }
        // Much of the window reads the theme as it is put together, before
        // it is drawn inside the scope, so the space's holds for that too.
        self.wave = self.sets_out(window, cx);
        let Some(scoped) = self.space_look(window, cx) else { return self.whole_window(window, cx) };
        let outer = theme(cx);
        cx.set_global(CurrentTheme(Arc::new(scoped.clone())));
        let content = self.whole_window(window, cx);
        cx.set_global(CurrentTheme(outer));
        merlin_ui::style::ThemeScope::new(scoped, content).into_any_element()
    }

    /// The wave the window's colours run out by, in the frame they change:
    /// from where they were just picked, or another space's from its icon.
    fn sets_out(&mut self, window: &Window, cx: &App) -> Option<merlin_ui::spread::Wave> {
        let (prefs, model) = (crate::prefs::get(cx), self.model.read(cx));
        let picked = model.picked.take();
        let space = model.state().active_space.clone();
        let wears =
            merlin_state::workspace_theme::space_theme(&prefs.spaces, space.as_deref(), prefs.workspace_theme.as_ref()).cloned();
        let now = (space, wears);
        let last = self.wears.replace(now.clone()).filter(|last| *last != now)?;
        let from = match (last.0 == now.0, last.0) {
            (true, _) => picked,
            (false, Some(_)) => model.space_spot.get(),
            // The window only now hears which space it shows.
            (false, None) => None,
        }?;
        let (at, whole) = ((from.x.into(), from.y.into()), window.viewport_size());
        let whole = (whole.width.into(), whole.height.into());
        Some(merlin_ui::spread::Wave::new(at, whole, theme(cx).mode, std::time::Instant::now()))
    }

    /// The theme this window draws with when its space's colour changes it:
    /// its glass takes the colour, and its highlights the accent beside it.
    fn space_look(&mut self, window: &Window, cx: &App) -> Option<merlin_theme::Theme> {
        let base = theme(cx);
        let prefs = crate::prefs::get(cx);
        let active = self.model.read(cx).state().active_space.clone();
        let space = merlin_state::workspace_theme::space_theme(&prefs.spaces, active.as_deref(), prefs.workspace_theme.as_ref())?;
        let glass = merlin_theme::chrome::GlassLook {
            workspace_color: space.stops.first().and_then(|stop| merlin_theme::color::Rgba::parse(stop)),
            ..base.glass.clone()
        };
        let accent = merlin_state::space_colour::worn(Some(space), base.accent).0.accent;
        let accents = self.accents.wear(active.as_deref(), accent, self.wave, base.reduce_motion, std::time::Instant::now());
        let mut scoped = base.with_accent(accent).with_glass(glass);
        if !accents.still() {
            let (x, y) = merlin_theme::motion::passing::spread::ACCENT_AT;
            scoped.colors = accents.as_one(
                |accent| merlin_theme::palette(base.mode, *accent).clone(),
                |under, next, comes| under.towards(&next, comes.at(x, y)),
            );
            window.request_animation_frame();
        }
        (!accents.still() || scoped.accent != base.accent || scoped.glass != base.glass).then_some(scoped)
    }

    fn whole_window(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = theme(cx);
        let prefs = crate::prefs::get(cx);
        let state = self.model.read(cx);
        let workspace = merlin_state::workspace_theme::space_theme(
            &prefs.spaces,
            state.state().active_space.as_deref(),
            prefs.workspace_theme.as_ref(),
        );
        let colour = workspace.and_then(|space| space.stops.first()).map(String::as_str);
        let theme = &*theme;
        let snapshot = state.snapshot().cloned();
        // Unmeasured, it is the strip's middle, as in React.
        let window_buttons_max_center = match state.state().window_buttons_max_center as f32 {
            measured if measured > 0.0 => measured,
            _ => geometry::STRIP / 2.0,
        };
        let active_tab = state.active_tab().cloned();
        let fullscreen = snapshot.as_ref().is_some_and(|s| s.fullscreen == Some(true));
        let hidden = snapshot.as_ref().is_some_and(|s| s.modal.sidebar_hidden == Some(true));
        let top = snapshot.as_ref().is_some_and(|s| s.modal.tab_layout == Some(merlin_protocol::TabLayout::Top));
        let tabs_shown = !hidden && !fullscreen;
        let side = tabs_shown && !top;
        let tabs = if fullscreen {
            self.tabs_motion.forget();
            merlin_ui::tabs_motion::TabsFrame::default()
        } else {
            let facts = TabsFacts { top, hidden, peeking: state.state().peeking, reduce: theme.reduce_motion };
            self.tabs_motion.step(facts, std::time::Instant::now())
        };
        if tabs.moving {
            window.request_animation_frame();
        }
        let state = self.model.read(cx);
        // The sidebar folds to its icons, or leaves the window.
        let folds = !fullscreen && crate::rail::folds(self.model.read(cx), cx);
        // What the page uncovers under a still pointer doesn't light up on the
        // way. A folding sidebar's rows stay where they are.
        let hushed = if tabs.gliding() && !folds {
            let at = window.mouse_position();
            *self.slide_pointer.get_or_insert(at) == at
        } else {
            self.slide_pointer = None;
            false
        };
        let docked = tabs.docked as f32;
        let tabs_seen = tabs.shown() || folds;
        // Settings › Appearance › Page frame: the room around the page card.
        // At 0 the page goes edge to edge with square corners.
        let (min, max, _) = merlin_state::prefs::PAGE_FRAME;
        // It stays when the tabs are hidden: only a page's own full screen,
        // and what Settings asks for, takes it away.
        let page_frame = if fullscreen || prefs.borderless_mode { 0.0 } else { prefs.page_frame.clamp(min, max) as f32 };
        let full = self.mac_full_screen;
        let kept_frame = if full && prefs.page_frame_zero_in_full_screen { 0.0 } else { page_frame };
        let hidden_frame = if full && prefs.page_frame_zero_when_tabs_hidden { 0.0 } else { kept_frame };
        let frame = hidden_frame + (kept_frame - hidden_frame) * docked;
        let framed = frame > 0.0;
        let address_in_toolbar = prefs.address_bar == merlin_state::prefs::AddressBarPlace::Toolbar;
        let on_start = active_tab.as_ref().is_some_and(|tab| crate::start_page::on_start_page(tab));
        // WebKit tracks scroll direction per tab. Chromium reports it for
        // the window. Keep navigation and anchored controls reachable.
        let scrolled_down = match active_tab.as_deref() {
            Some(tab) if tab.engine == Some(TabEngine::Webkit) => tab.toolbar_hidden,
            _ => snapshot.as_ref().and_then(|s| s.toolbar_hidden),
        } == Some(true);
        let hide_on_scroll = prefs.hide_toolbar_on_scroll
            && (!side || address_in_toolbar)
            && scrolled_down
            && !on_start
            && !self.editing
            && state.state().popover.is_none()
            && snapshot.as_ref().is_none_or(|s| s.prompt.is_none() && s.extension_popup.is_none());
        // As tall with the sidebar hidden as beside it: only the page's
        // width changes as the sidebar comes and goes.
        let toolbar_height = if prefs.compact_toolbar {
            geometry::TOOLBAR_COMPACT
        } else if !top {
            geometry::TITLEBAR
        } else {
            geometry::TOOLBAR
        };
        // Fit the shared centreline inside AppKit's clickable area, even
        // with a thick page frame.
        let below_buttons = |frame: f32| {
            if top || fullscreen || full { frame } else { frame.min((window_buttons_max_center - toolbar_height / 2.0).max(0.0)) }
        };
        let toolbar_top = below_buttons(frame);
        // The traffic lights hide with the tabs, as in Dia, and come back
        // with them when they peek in; they sit on the toolbar's line.
        let peeking = state.state().peeking;
        let peekable = hidden && !fullscreen;
        if !top || !tabs.shown() {
            crate::strip_drag::hide_strip(&self.model, cx);
        }
        let viewport_width = f32::from(window.viewport_size().width);
        let sidebar_width = crate::resize_edge::visible_width(viewport_width, crate::prefs::sidebar_width(cx));
        // Where the tabs and the page's card are: the card is `across` and
        // `down` from the window's corner, and the tabs have taken `clip`
        // off its near side.
        let depth = if top { geometry::STRIP } else { sidebar_width };
        let place = if folds {
            edge_tabs::fold(f64::from(depth), f64::from(geometry::RAIL), tabs.docked, tabs.out)
        } else {
            edge_tabs::place(f64::from(depth), f64::from(hidden_frame), tabs.docked, tabs.out, tabs.edge)
        };
        let place = if top { place.whole() } else { place };
        // Lying still, they show only as far as the page has uncovered them:
        // nothing of them is left in the frame around it once it is back.
        // A sidebar that folds is as wide as what shows of it instead.
        let sliding = !folds && !tabs.edge && tabs.gliding();
        let uncovered = if sliding { sidebar_width * docked } else { sidebar_width };
        let rail = if folds { Rail { fold: 1.0 - docked, names: docked.max(tabs.out as f32) } } else { Rail::WHOLE };
        let (tabs_shift, clip) = (place.tabs as f32, place.taken() as f32);
        let (across, down) = if fullscreen {
            (0.0, 0.0)
        } else if top {
            (frame, place.card as f32)
        } else {
            (place.card as f32, toolbar_top)
        };
        let (clip_across, clip_down) = if top { (0.0, clip) } else { (clip, 0.0) };
        if let Some(watch) = &self.watch {
            let center = if top { geometry::STRIP / 2.0 + tabs_shift } else { toolbar_top + toolbar_height / 2.0 };
            watch.set_buttons(WindowButtons {
                shown: fullscreen || full || tabs_seen,
                center: (!fullscreen).then_some(f64::from(center)),
                shift: if top { 0.0 } else { f64::from(tabs_shift) },
                covered: match (top, sliding) {
                    (true, _) => (f64::INFINITY, place.shows),
                    (false, true) => (f64::from(uncovered), f64::INFINITY),
                    (false, false) => (place.shows, f64::INFINITY),
                },
                together: sliding,
            });
            watch.set_title(active_tab.as_deref().map(|tab| merlin_state::format::tab_title(tab, "New Tab")).as_deref());
        }
        let sidebar_header = toolbar_top + toolbar_height;
        let private = snapshot.as_ref().is_some_and(|s| s.private);
        let space = self.model.read(cx).state().active_space.clone();
        let dress = merlin_ui::worn::Dress::of(theme, workspace, private);
        if on_start {
            self.start.wear(space.as_deref(), dress, self.wave, theme, window);
        }
        let chrome = crate::chrome::site_chrome_for(active_tab.as_deref(), &prefs, theme, colour, &dress);
        // Over a new tab the toolbar is part of the page, and its colours
        // come and go as the toolbar's own melt.
        let sheet =
            crate::chrome::on_page_sheet(active_tab.as_deref(), &prefs) && crate::start_page::blended(prefs.new_tab_design);
        let shown = if sheet { 1.0 } else { 0.0 };
        let shown = use_tween("page-colours", shown, duration::SPACE_COLOR, curve::MOVE, theme.reduce_motion, window, cx) as f32;
        let page_colours =
            self.start.blend().filter(|_| shown > 0.0).map(|blend| crate::chrome::PageColours { blend, mode: theme.mode, shown });
        let look = merlin_ui::shell_wash::Look::of(&chrome, workspace);
        let shell_wears = crate::shell_tint::use_look("shell-fade", space.as_deref(), look, self.wave, window, cx);
        let (chrome, rule) = merlin_ui::melt::use_melting(&chrome, theme, window, cx);

        // In the toolbar the field takes the site's colours, as the toolbar does.
        let field_theme = if side && !address_in_toolbar { theme.clone() } else { theme.with_roles(&chrome.roles) };
        let on_edit: crate::address_field::OnEdit = {
            let me = cx.entity().downgrade();
            std::rc::Rc::new(move |window, cx| {
                let _ = me.update(cx, |this, cx| this.edit_address(window, cx));
            })
        };
        let navigation_only = side && !address_in_toolbar;
        self.complete_address(cx);
        let sheet = crate::suggestions::use_address_sheet(&self.model, self.editing && !fullscreen, navigation_only, window, cx);
        // Where the address isn't, it still shows as long as its place does:
        // in the toolbar until the sidebar has docked, and in a sidebar
        // that is only out for a moment. It's typed into in the toolbar.
        let trailing = if top || address_in_toolbar { 1.0 } else { 1.0 - docked };
        let in_toolbar = crate::address_field::InToolbar {
            ground: crate::chrome::FieldGround { bar: chrome.bar, page: page_colours },
            compact: prefs.compact_toolbar,
            anchors: trailing >= 1.0,
        };
        let address = crate::address_field::AddressField {
            id: "address",
            toolbar: (!navigation_only).then_some(in_toolbar),
            editing: self.editing,
            sheet,
            anchors: true,
            on_edit: on_edit.clone(),
        }
        .render(&self.model, &self.address, &field_theme, window, cx);
        // Folded, the sidebar keeps its icons where they are, with no room
        // for the address over them.
        let beside = if folds { tabs.docked > 0.0 } else { tabs.shown() };
        let elsewhere = if navigation_only { trailing > 0.0 } else { !top && !address_in_toolbar && beside };
        let copy = elsewhere.then(|| {
            let look = if navigation_only { theme.with_roles(&chrome.roles) } else { theme.clone() };
            crate::address_field::AddressField {
                id: "peek-address",
                toolbar: navigation_only.then_some(in_toolbar),
                editing: false,
                sheet: None,
                anchors: false,
                on_edit: on_edit.clone(),
            }
            .render(&self.model, &self.address, &look, window, cx)
        });
        let (sidebar_address, toolbar_address) = if navigation_only { (Some(address), copy) } else { (copy, Some(address)) };
        let layout = ToolbarLayout {
            height: toolbar_height,
            compact: prefs.compact_toolbar,
            trailing,
            uncovered: AddressSheet::uncovered(sheet.as_ref()),
        };
        // It glides up as the page scrolls down, and the page follows it.
        let away = if hide_on_scroll { 1.0 } else { 0.0 };
        let away = use_tween("toolbar-away", away, duration::TOOLBAR_AWAY, curve::MOVE, theme.reduce_motion, window, cx) as f32;
        let toolbar_room = (toolbar_height + geometry::HAIRLINE) * (1.0 - away);
        let toolbar = (!fullscreen && away < 1.0).then(|| {
            // None between it and a page it is part of.
            let part = page_colours.map_or(0.0, |page| page.shown);
            let rule = merlin_ui::style::color(rule.with_alpha(rule.a * (1.0 - part)));
            div().border_b(pt(geometry::HAIRLINE)).border_color(rule).child(toolbar(
                &self.model,
                layout,
                &chrome,
                toolbar_address,
                window,
                cx,
            ))
        });
        let bar_shown = !fullscreen && away < 1.0;
        // The inside of the card's rounded edge; its top is the toolbar's.
        let corner = if framed { radius::WINDOW - geometry::HAIRLINE } else { 0.0 };
        let bar_height = if bar_shown { (toolbar_room - clip_down).max(0.0) } else { 0.0 };
        // Under less of the toolbar than the corner is deep, the page is round there too.
        let fit = CardFit { clip: clip_across, top: if bar_height < corner { corner } else { 0.0 }, bottom: corner };
        self.page_fit = fit;
        let pages = self.pages(fit, window, cx);
        let model = self.model.clone();
        let match_ring = self.find.ring(&model, window, cx);
        let find = self.find.render(&model, window, cx);
        let finding = model.read(cx).snapshot().is_some_and(|s| s.find.as_ref().is_some_and(|find| find.visible));
        let zoom = crate::zoom_pill::zoom_pill(&model, finding, window, cx);
        let on_go: crate::address_field::OnEdit = {
            let me = cx.entity().downgrade();
            std::rc::Rc::new(move |_, cx| {
                let _ = me.update(cx, |this, cx| {
                    this.start.search.submit(&this.model, false, false, cx);
                });
            })
        };
        // The first real page paints behind Start. Keep its final viewport
        // throughout that paint, or dropping a Start-only bookmarks bar
        // forces an immediate resize and a second layout of the new page.
        // An always-visible bar still reserves a row in the card.
        let show_bar = crate::bookmarks_bar::shows(&prefs, on_start, fullscreen);
        let start_bar = show_bar && !crate::bookmarks_bar::shows(&prefs, false, fullscreen);
        let large_bar = crate::bookmarks_bar::large(&prefs);
        let inset = if start_bar { crate::bookmarks_bar::height(large_bar) } else { 0.0 };
        // On a new tab page alone, it is as much of it as the page is.
        let bar_page = if start_bar && crate::start_page::blended(prefs.new_tab_design) {
            self.start.blend().map(|blend| crate::chrome::PageColours { blend, mode: theme.mode, shown: 1.0 })
        } else {
            page_colours
        };
        let mut bookmarks_bar =
            show_bar.then(|| crate::bookmarks_bar::bookmarks_bar(&self.model, large_bar, bar_page, window, cx));
        // The page's own corners, where the card has some.
        let split = pages.split.as_ref().map(|split| (split.layout, pages.sides.len()));
        let shown_side = pages.sides.iter().position(|side| side.active).unwrap_or(0);
        let start_corners = fit.corners(split, shown_side).map(|corner| pt(*corner));
        let start = self.start.render(&model, on_go, inset, start_corners, window, cx).map(|content| {
            if !start_bar {
                return content;
            }
            div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .children(bookmarks_bar.take())
                .child(div().relative().flex_1().child(content))
                .into_any_element()
        });
        let over = [start, zoom, match_ring, find, crate::swipe_arrow::swipe_arrow(&self.model, window, cx)]
            .into_iter()
            .flatten()
            .map(IntoElement::into_any_element)
            .collect();
        let inactive = use_eased("window-inactive", !window.is_window_active(), theme.reduce_motion, window, cx);
        // Between a split's pages the window's own backing shows: nothing
        // drawn there has to keep up with the pages as they move.
        let backing = pages
            .split
            .is_some()
            .then(|| crate::shell_tint::shell_backdrop(&shell_wears, inactive, gpui::VisualEffectBlending::BehindWindow, cx));
        let page_area = page_area(&self.model, pages, fit, backing, over, window, cx);
        // On its way the page already has the size it will have without the
        // toolbar, past the card's foot, so it is laid out again only once.
        let spare = if away > 0.0 { toolbar_room } else { 0.0 };
        // As the tabs dock or hide it changes size with the card instead, so
        // that nothing in it jumps at either end. Chromium gives a page its
        // next size once it has answered the last: a slow one takes fewer.
        let page_area = div()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(div().absolute().top_0().left_0().right_0().bottom(pt(-spare)).flex().flex_col().child(page_area));
        let status = (!fullscreen).then(|| status_line(&self.model, window, cx)).flatten();
        let card = div().absolute().left(pt(across + clip_across)).top(pt(down + clip_down)).right(pt(frame)).bottom(pt(frame));
        let content = div()
            .absolute()
            .left(pt(-clip_across))
            .top(pt(-clip_down))
            .right_0()
            .bottom_0()
            // A long bookmarks lane must scroll within the page column,
            // never force the viewport beyond the window beside a sidebar.
            .min_w_0()
            .flex()
            .flex_col();
        let card = card.child(
            Panel::new()
                .fill(Role::ContentBackground)
                // Keep the card shadow out of the native strip's backing.
                .when(theme.glass.on, |card| card.shadow_outside_only())
                .radius(if framed { Radius::Window } else { Radius::None })
                .border(framed.then_some(Role::ContentBorder))
                .elevation(if framed { Elevation::Card } else { Elevation::None })
                .size_full()
                .overflow_hidden()
                // The toolbar's colour fills what shows of it, so it is round
                // where the tabs meet it too.
                .when(bar_height > 0.0, |card| {
                    // Cut from one tall enough for whole corners.
                    let bar = div().h(pt(bar_height.max(corner * 2.0))).rounded_t(pt(corner));
                    let bar = bar.bg(merlin_ui::style::color(chrome.bar)).children(page_colours.map(|page| {
                        let mut corners = gpui::Corners::default();
                        (corners.top_left, corners.top_right) = (pt(corner), pt(corner));
                        let picture = merlin_ui::blend_picture::blend_page(&page.blend, page.mode, corners, cx);
                        div().absolute().inset_0().opacity(page.shown).child(picture)
                    }));
                    card.child(div().absolute().top_0().left_0().right_0().h(pt(bar_height)).overflow_hidden().child(bar))
                })
                .child(
                    content
                        .children(toolbar.map(|toolbar| {
                            if away <= 0.0 {
                                return toolbar.into_any_element();
                            }
                            div()
                                .relative()
                                .flex_none()
                                .h(pt(toolbar_room))
                                .overflow_hidden()
                                .child(div().absolute().left_0().right_0().bottom_0().opacity(1.0 - away).child(toolbar))
                                .into_any_element()
                        }))
                        .children(bookmarks_bar)
                        .child(page_area),
                )
                .children(status)
                .children((place.shade > 0.0).then(|| tabs_shade(top, corner, place.shade as f32, theme))),
        );
        // While the window isn't in front its tabs fade back and the shell turns opaque, as macOS sidebars do.
        let tabs_fade = (1.0 - inactive * (1.0 - f64::from(merlin_theme::tokens::INACTIVE_TABS))) as f32;
        // Out of the edge they stay while the pointer is on them.
        let watch = self.model.clone();
        let out = tabs.out > 0.0;
        let hover = move |over: &bool, _: &mut Window, cx: &mut App| {
            watch.update(cx, |model, cx| match *over {
                // Folded, its names come out once the pointer stays.
                true if folds => model.peek_soon(cx),
                true if out => model.peek(cx),
                true => {}
                false => model.unpeek(cx),
            });
        };
        let hush = || hushed.then(|| div().absolute().inset_0().block_mouse_except_scroll());
        let sidebar = (!top && tabs_seen).then(|| {
            // Its way to stay fades once it is staying.
            let keep = if tabs.out > 0.0 { 1.0 - docked } else { 0.0 };
            let shows = if folds { place.shows as f32 } else { sidebar_width };
            // Its edge is for dragging once it is as wide as it goes.
            let resizable = shows >= sidebar_width;
            let sidebar = div()
                .id("sidebar")
                .absolute()
                .top_0()
                .bottom_0()
                .left(pt(tabs_shift))
                .w(pt(shows))
                .when(folds && !resizable, |sidebar| sidebar.overflow_hidden())
                .opacity(tabs_fade)
                .on_hover(hover.clone())
                .child(
                    sidebar_column(
                        &self.model,
                        (shows, sidebar_width),
                        rail,
                        SidebarTop { height: sidebar_header, offset: toolbar_top },
                        sidebar_address,
                        keep,
                        chrome.shell.or(theme.glass.workspace_color),
                        window,
                        cx,
                    )
                    .children(
                        resizable
                            .then(|| crate::resize_edge::resize_edge(&self.model, sidebar_header, sidebar_width, window, cx)),
                    ),
                )
                .children(hush());
            // The clip is there at rest too, so the sidebar keeps its state.
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .map(|clip| if sliding { clip.w(pt(uncovered)).overflow_hidden() } else { clip.w_full() })
                .child(sidebar)
        });
        let strip =
            (top && tabs.shown()).then(|| {
                // Only docked tabs grow out of the toolbar: over the page the
                // selected one is a pill.
                let floating = peekable && tabs.edge;
                let (shows, sink) = if sliding {
                    edge_tabs::covered_strip(f64::from(depth), f64::from(hidden_frame), place.card)
                } else {
                    (1.0, 0.0)
                };
                let meets =
                    if floating { crate::strip::Joined::Floating } else { crate::strip::Joined::Sunk(sink as f32, page_colours) };
                let strip = div()
                    .id("strip")
                    .absolute()
                    .top(pt(tabs_shift))
                    .left_0()
                    .right_0()
                    .h(pt(geometry::STRIP))
                    .opacity(shows as f32)
                    .on_hover(hover)
                    .child(crate::strip::tab_strip(&self.model, &chrome, (viewport_width, frame), meets, window, cx))
                    .children(hush());
                // As far down as the toolbar's own line, which the selected tab joins.
                let clip = div().absolute().top_0().left_0().right_0();
                clip.map(|clip| {
                    if sliding { clip.h(pt(down + geometry::HAIRLINE)).overflow_hidden() } else { clip.h(pt(geometry::STRIP)) }
                })
                .child(strip)
            });
        // The hidden tabs come in from the edge the pointer reaches.
        // Reached before the page has covered them, it has them out after that.
        let edge = peekable.then(|| tabs_edge(&self.model, top, peeking || folds, cx));
        let shell = !fullscreen && (framed || tabs_seen);
        let backdrop = shell
            .then(|| crate::shell_tint::shell_backdrop(&shell_wears, inactive, gpui::VisualEffectBlending::BehindWindow, cx));
        // While a sheet is open VoiceOver reads only the sheet, as behind a
        // modal (`accessibilityElementsHidden={sheetOpen}`).
        let sheet_open = {
            use merlin_state::store::Panel as Sheet;
            matches!(
                self.model.read(cx).state().panel,
                Some(Sheet::Updates | Sheet::Settings | Sheet::History | Sheet::Bookmarks | Sheet::Downloads)
            )
        };
        let switching = self.model.read(cx).shown_switcher().is_some();
        let switcher = crate::tab_switcher::overlay(&self.model, window, cx);
        let shell_layer = div()
            .id("shell-layer")
            .relative()
            .size_full()
            .aria_hidden(sheet_open || switching)
            .children(backdrop)
            .when(shell, |layer| layer.child(merlin_ui::gesture::drag_region("shell-drag").absolute().inset_0()))
            .children(sidebar)
            .child(card)
            .children(strip)
            .children(edge);
        let content = div()
            .relative()
            .size_full()
            .flex()
            .map(|root| if top { root.flex_col() } else { root.flex_row() })
            .fill(if shell { Role::SidebarFallback } else { Role::ContentBackground }, theme)
            .child(shell_layer)
            .child(self.library.render(&self.model.clone(), window, cx))
            .child(self.settings.render(&self.model.clone(), window, cx))
            .children(crate::arc_spaces::arc_sheet(&self.model.clone(), window, cx))
            .children(crate::hover_card::hover_card_overlay(&self.model, window, cx))
            .children(crate::drop_overlay::drop_overlay(&self.model, window, cx))
            .child(crate::favourites::folder_popover(&self.model, window, cx))
            .child(crate::downloads::downloads_popover(&self.model, window, cx))
            .child(crate::colour_panel::colour_panel(&self.colours, &self.model, window, cx))
            .child(crate::extensions::extensions_popover(&self.model, !in_toolbar.anchors, window, cx))
            .child(crate::page_controls::page_controls(&self.model, in_toolbar.anchors.then_some(toolbar_height), window, cx))
            .child(self.extension_popup(window, cx))
            .children(crate::suggestions::suggestions(
                &self.model,
                sheet.as_ref(),
                cx.listener(|this, (index, command): &(usize, bool), window, cx| {
                    this.open_suggestion(*index, *command, window, cx)
                }),
                cx.listener(|this, reason, window, cx| this.close_address(*reason, window, cx)),
                window,
                cx,
            ))
            .children(self.peek_overlay(window, cx))
            .children(self.naming.render(&self.model.clone(), window, cx))
            .children(self.palette.render(&self.model.clone(), window, cx))
            .children(self.new_tab.render(&self.model.clone(), window, cx))
            .children(crate::copied::copied_message(&self.model, window, cx))
            .children(crate::note::note(&self.model, window, cx))
            .children(crate::translate_pill::translate_pill(&self.model, window, cx))
            .children(switcher.map(|cards| layer(Level::Activity, cards)))
            .children(self.prompt.render(&self.model.clone(), in_toolbar.anchors.then_some(toolbar_height), window, cx))
            .children(crate::downloads::download_flights(&self.model, window, cx))
            .children(crate::lands::landings(&self.model, window, cx))
            .children(crate::joy::petals(&self.model, window, cx))
            .children(self.notice(window, cx));
        content.into_any_element()
    }
}

/// What sits above the sidebar's content: room for the toolbar's line.
#[derive(Clone, Copy)]
struct SidebarTop {
    height: f32,
    offset: f32,
}

/// The sidebar's column: its header, the address, the favourites, the
/// space's tabs and whatever the header has no room for
/// (`tabs/Sidebar.tsx`). Out of the window's edge for a moment it is the
/// same column, with a button to keep it open as strong as `keep`. Folded
/// (`rail`), it is laid out `width.0` wide now, and `width.1` once whole.
#[allow(clippy::too_many_arguments, reason = "the sidebar's facts, each read once")]
fn sidebar_column(
    model: &Entity<WindowModel>,
    (width, whole): (f32, f32),
    rail: Rail,
    top: SidebarTop,
    address: Option<AnyElement>,
    keep: f32,
    tint: Option<merlin_theme::Rgba>,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Div {
    let has_spaces = model.read(cx).state().active_space.is_some();
    let private = model.read(cx).snapshot().is_some_and(|s| s.private);
    let footer_extensions = address.is_some();
    let folding = rail.fold > 0.0;
    let inner = width - 2.0 * geometry::SIDEBAR_INSET;
    let whole_inner = whole - 2.0 * geometry::SIDEBAR_INSET;
    let list_padding = geometry::SIDEBAR_LIST_INSET - geometry::SIDEBAR_INSET;
    let new_tab = model.clone();
    let under_tabs = move |event: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
        if event.click_count() == 2 {
            new_tab.update(cx, |model, cx| model.open_new_tab(cx));
        }
    };
    let list_model = model.clone();
    // Align the picker with AppKit's buttons. The title row plus its
    // existing bottom gap still reserves exactly the same address level.
    let SidebarTop { height, offset } = top;
    let leading = geometry::SIDEBAR_COLLAPSED_INSET - geometry::SIDEBAR_INSET;
    // Buttons end where the tiles and tab rows below them do.
    let button = geometry::CONTROL + Space::Hair.value();
    let room = whole_inner - leading - list_padding;
    // Pulled past its narrowest, a sidebar keeps the buttons it settles with.
    let stretch = (merlin_state::prefs::SIDEBAR_WIDTH.0 as f32 - 2.0 * geometry::SIDEBAR_INSET - whole_inner).max(0.0);
    // An address here keeps Extensions, and so More with it, in the bottom row.
    let fit = merlin_ui::sidebar::header_controls(room + stretch).min(if has_spaces && !footer_extensions { 2 } else { 1 });
    // Folded, the way to keep it open takes their place, and they go to its foot.
    let keeping = folding && keep > 0.0;
    let room = room - if keeping { button } else { fit as f32 * button };
    let header = div()
        .flex_none()
        .w(pt(whole_inner))
        .opacity(rail.names)
        .h(pt(height))
        .mb(pt(Space::Sm.value()))
        .pt(pt(offset))
        .pl(pt(leading))
        .pr(pt(list_padding))
        .flex()
        .flex_row()
        .items_center()
        .gap_t(Space::Hair)
        .when(rail.named(), |row| {
            row.children(crate::spaces::space_header(model, room, window, cx))
                .child(div().flex_1().min_w_0())
                .when(keeping, |row| row.child(crate::footer::keep_open(model, false, keep, window, cx)))
                .when(fit > 0 && !folding, |row| row.child(crate::footer::downloads_button(model, window, cx)))
                .when(fit > 1 && !folding, |row| row.child(crate::spaces::more_button(model)))
        });
    let column = div().relative().flex_none().w(pt(width)).h_full().child(header);
    // Keep at least one full tab and New Tab visible in short windows.
    let collection_scroll =
        window.use_keyed_state("sidebar-collection-scroll", cx, |_, _| gpui::ScrollHandle::new()).read(cx).clone();
    let grid = {
        let wide = (inner - 2.0 * list_padding, whole_inner - 2.0 * list_padding);
        crate::favourites::favourite_grid(model, wide, rail, &collection_scroll, window, cx)
    };
    let bookmarks = crate::sidebar_bookmarks::sidebar_bookmarks(model, rail, window, cx);
    let collections = (grid.is_some() || bookmarks.is_some()).then(|| {
        div().id("sidebar-collections").min_h_0().overflow_y_scroll().track_scroll(&collection_scroll).child(
            div()
                .flex()
                .flex_col()
                .gap_t(Space::Hair)
                .px(pt(list_padding))
                .children(grid.map(|grid| {
                    div().child(grid).child(
                        div()
                            .px(pt(geometry::TAB_ROW_INSET))
                            .py(pt(geometry::SIDEBAR_LIST_INSET))
                            .child(merlin_ui::rule::DashedRule::new()),
                    )
                }))
                .children(bookmarks.map(|section| div().pad_y(Space::Xs).child(section))),
        )
    });
    let min_tabs = geometry::TAB_ROW * 2.0 + geometry::TAB_ROW_GAP;
    // Its foot changes over half way: each end has its own.
    let half = rail.fold > 0.5;
    let foot = half.then(|| {
        let foot = crate::rail::rail_foot(model, rail, window, cx);
        div().flex_none().pad_bottom(Space::Sm).opacity(rail.fold * 2.0 - 1.0).child(foot)
    });
    let player = if half { None } else { crate::media_player::media_player(model, window, cx) };
    let footer = if half {
        None
    } else {
        let keep = if folding { 0.0 } else { keep };
        crate::footer::sidebar_footer(model, fit, footer_extensions, keep, whole_inner, window, cx)
    };
    // Whichever comes last keeps one gap from the window's edge.
    let bare = player.is_none() && footer.is_none() && foot.is_none();
    let ends = 1.0 - (rail.fold * 2.0).min(1.0);
    column
        .when(bare, |column| column.pad_bottom(Space::Sm))
        .px(pt(geometry::SIDEBAR_INSET))
        .flex()
        .flex_col()
        .gap_t(Space::Hair)
        .children(address.map(|address| {
            let field = div().flex_none().w(pt(whole_inner)).pad_bottom(Space::Sm).flex().child(address);
            if !folding {
                return field;
            }
            // It folds up out of the icons' way, and shows in the toolbar.
            let tall = (geometry::ADDRESS + Space::Sm.value()) * (1.0 - rail.fold);
            div().flex_none().h(pt(tall)).overflow_hidden().opacity(ends).child(field)
        }))
        .children((private && !half).then(|| {
            let theme = theme(cx);
            div()
                .pad_bottom(Space::Sm)
                .px(pt(Space::Sm.value() + Space::Hair.value()))
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(Space::Xs.value() + Space::Hair.value()))
                .child(merlin_ui::icon::icon(
                    "eye.slash",
                    Role::IconSecondary,
                    merlin_ui::icon::IconSize::Small,
                    merlin_ui::icon::IconWeight::Regular,
                    &theme,
                    window,
                    cx,
                ))
                .child(text("Private window", TextVariant::Label, Some(Role::TextSecondary), &theme))
        }))
        .children(collections)
        .child(div().flex_1().min_h(pt(min_tabs)).child(crate::slide::space_slide(
            "sidebar-slide",
            model,
            inner,
            has_spaces,
            move |slide, window, cx| {
                // Keep the header stationary while tabs slide between Spaces.
                let column = div().relative().left(pt(slide.x)).opacity(slide.opacity).size_full().flex().flex_col();
                crate::sidebar::tab_column(column, &list_model, tint, list_padding, rail, under_tabs, window, cx)
                    .into_any_element()
            },
            window,
            cx,
        )))
        .children(player.map(|player| div().flex_none().pad_bottom(Space::Sm).opacity(ends).child(player)))
        .children(footer.map(|footer| div().flex_none().w(pt(whole_inner)).pad_bottom(Space::Sm).opacity(ends).child(footer)))
        .children(foot)
}

/// Where the hidden tabs come in, as in Dia and Arc: a thin strip at the
/// edge the pointer reaches (thinner where the screen stops it), and a
/// little beyond the window, where a quick hand ends up. They come in as
/// part of the window, uncovered as the page's card gives way, and stay
/// while the pointer is on them or near them, or something they opened is
/// in use (`WindowModel::unpeek`).
fn tabs_edge(model: &Entity<WindowModel>, top: bool, peeking: bool, cx: &App) -> AnyElement {
    let depth = model.read(cx).edge_band(top);
    let waits = model.read(cx).edge_waits;
    let (reach, leaving, left) = (model.clone(), model.clone(), model.clone());
    let watch = gpui::canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let size = (f64::from(f32::from(bounds.size.width)), f64::from(f32::from(bounds.size.height)));
            let edge = if top { Edge::Top } else { Edge::Left };
            if waits {
                // A quick hand leaves the strip without a move inside it.
                window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, _, cx| {
                    let at = (f64::from(f32::from(event.position.x)), f64::from(f32::from(event.position.y)));
                    if phase == gpui::DispatchPhase::Capture && !edge_tabs::on_edge(edge, at, size, f64::from(depth)) {
                        left.update(cx, |model, _| model.edge_waits = false);
                    }
                });
            }
            window.on_mouse_event(move |event: &gpui::MouseExitEvent, phase, _, cx| {
                if phase != gpui::DispatchPhase::Capture || event.pressed_button.is_some() {
                    return;
                }
                let at = (f64::from(f32::from(event.position.x)), f64::from(f32::from(event.position.y)));
                let out = edge_tabs::brings_out(edge, at, size);
                leaving.update(cx, |model, cx| {
                    if out {
                        model.peek_from_edge(cx)
                    } else {
                        model.unpeek(cx)
                    }
                    model.edge_waits = false;
                });
            });
        },
    )
    .absolute()
    .size_full();
    div()
        .absolute()
        .inset_0()
        .child(watch)
        .when(!peeking, |layer| {
            layer.child(
                div()
                    .id("peek-edge")
                    .absolute()
                    .top_0()
                    .left_0()
                    .map(|strip| if top { strip.right_0().h(pt(depth)) } else { strip.bottom_0().w(pt(depth)) })
                    .on_hover(move |over, _, cx| {
                        reach.update(cx, |model, cx| if *over { model.peek_from_edge(cx) } else { model.edge_waits = false });
                    }),
            )
        })
        .into_any_element()
}

/// The shade tabs out of the edge throw on the page's card, along the side
/// they meet it: a wide faint one under a narrow one, as a soft shadow falls off.
fn tabs_shade(top: bool, corner: f32, strength: f32, theme: &merlin_theme::Theme) -> AnyElement {
    let ink = merlin_theme::Rgba::BLACK.with_alpha(1.0);
    let depth = if theme.dark() { opacity::TABS_SHADE_DARK } else { opacity::TABS_SHADE };
    // Both as deep as the card's corners are, whose rounding they share.
    let across = geometry::TABS_SHADE.max(corner * 2.0);
    let band = |size: f32, share: f32| {
        let mut dark = merlin_ui::style::color(ink);
        dark.a = depth * strength * share;
        let mut clear = dark;
        clear.a = 0.0;
        let angle = if top { 180.0 } else { 90.0 };
        let from = gpui::linear_color_stop(dark, 0.0);
        let wash = gpui::linear_gradient(angle, from, gpui::linear_color_stop(clear, size / across));
        let band = div().absolute().top_0().left_0().bg(wash);
        if top { band.right_0().h(pt(across)).rounded_t(pt(corner)) } else { band.bottom_0().w(pt(across)).rounded_l(pt(corner)) }
    };
    div()
        .absolute()
        .inset_0()
        .child(band(geometry::TABS_SHADE, 0.5))
        .child(band(geometry::TABS_SHADE / 2.0, 0.5))
        .into_any_element()
}

impl BrowserWindow {
    /// The page area's pages: Chromium's, or WebKit's for each side that
    /// shows WebKit (`state/webkit.ts`); the focused side's takes the keys.
    fn pages(&mut self, fit: CardFit, window: &mut Window, cx: &mut Context<Self>) -> crate::page_area::Pages {
        let active = self.model.read(cx).snapshot().and_then(|s| s.active_tab_id.clone());
        let mut split = self.active_split(cx);
        let last = self.split.last.clone();
        // Where the line between its pages is, and is going: a hand's own
        // place comes before the share the browser has for it.
        let divider = self.split.divider.get_or_insert_with(|| cx.new(|_| Divider::default())).clone();
        let reduce = theme(cx).reduce_motion;
        let pushed = divider.update(cx, |divider, _| {
            let now = Instant::now();
            let Some(split) = &mut split else { return divider.closes(now) };
            divider.follow(&split.tabs.join(" "), split.ratio, reduce);
            split.ratio = divider.share(now);
            if divider.moving() {
                window.request_animation_frame();
            }
            false
        });
        let mut jump = theme(cx).reduce_motion;
        if split.as_ref().map(|s| &s.tabs) != last.as_ref().map(|s| &s.tabs) {
            // It opens beside the page that was there, and closes to the one
            // that stays; switching to a split's tab, or away, is at once.
            let side_of = |split: &Option<merlin_protocol::Split>, id: &Option<String>| {
                split.as_ref()?.tabs.iter().position(|tab| Some(tab) == id.as_ref())
            };
            let stay = match (&split, &last) {
                (Some(_), None) => side_of(&split, &self.split.alone),
                (None, Some(_)) => side_of(&last, &active),
                _ => None,
            };
            jump |= stay.is_none();
            self.split.stay = stay.unwrap_or(self.split.stay);
        }
        self.split.last.clone_from(&split);
        if split.is_none() {
            self.split.alone.clone_from(&active);
        }
        let live = split.is_some();
        let (closes, curve) = if pushed { divider_motion::GOES_IN } else { (duration::SPLIT, Curve::CubicOut) };
        let shown = use_shown("split-view", split, (duration::SPLIT, closes), curve, jump, window, cx);
        if shown.is_none() {
            divider.update(cx, |divider, _| *divider = Divider::default());
        }
        let sides: Vec<String> = shown.as_ref().map_or_else(|| active.iter().cloned().collect(), |(split, _)| split.tabs.clone());
        let front = self.front_slot();
        let place = shown.as_ref().map(|(split, _)| (split.layout, sides.len()));
        let sides = sides
            .iter()
            .enumerate()
            .map(|(index, id)| {
                let (tab, active) = (self.tab(id, cx), Some(id) == active.as_ref());
                let webkit = tab.as_ref().is_some_and(|tab| tab.engine == Some(TabEngine::Webkit));
                self.webkit_hosts[index].show(if webkit { id } else { "" }, webkit && active);
                let slot = self.slots.iter().position(|slot| slot.tab.as_ref() == Some(id));
                let slot = slot.unwrap_or(if active { front } else { 1 - front });
                let page = if webkit { &self.webkit_pages[index] } else { &self.slots[slot].page };
                // Chromium takes a side's page away the moment the split
                // closes: the page's colour goes on sliding out without it.
                let sheet = tab.as_ref().filter(|_| shown.is_some());
                let sheet = sheet.map(|tab| crate::page_area::page_colour(tab, &theme(cx)));
                self.slots[slot].holder.set_sheet(sheet.map(|colour| [colour.r, colour.g, colour.b]));
                if let Some(page) = page {
                    let corners = fit.corners(place, index);
                    window.set_native_view_corner_radius(page, corners.map(|corner| pt(*corner)));
                }
                crate::page_area::Side { tab, page: page.clone().map(IntoElement::into_any_element), active }
            })
            .collect::<Vec<_>>();
        for host in &self.webkit_hosts[sides.len()..] {
            host.show("", false);
        }
        let split = shown.map(|(split, open)| crate::page_area::SplitPlace {
            tabs: split.tabs,
            layout: split.layout,
            divider,
            ratio: split.ratio,
            stay: self.split.stay,
            open,
            live,
        });
        crate::page_area::Pages { sides, split }
    }
}

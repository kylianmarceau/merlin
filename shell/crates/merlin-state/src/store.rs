//! One store per window (`state/store.ts`). Chromium owns browser state and
//! sends it as snapshots; the store adds only what the shell itself decides:
//! which panel or popover is open, notices, address suggestions, icons and
//! anchor places. Tabs the shell shows in WebKit are drawn over Chromium's:
//! `snapshot` is what the window shows, `engine_snapshot` what Chromium sent.
//!
//! The store never calls Chromium. Handling an event returns the
//! [`Effect`]s its owner carries out, so it is tested without a window.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::Arc;

use merlin_protocol::vocabulary::{PaletteKey, Panel as NativePanel};
use merlin_protocol::{Call, Download, EngineEvent, Snapshot, Tab, TabSplice, TabUpdate};

use crate::favicon::{CachedIcon, IconData};
use crate::favourite_grid::GridZone;
use crate::geometry::{Panes, Rect};
use crate::note::{HideNews, Hiding, Note, NoteAct, Notes, routed_text};
use crate::omnibox::{Omnibox, accept_results};
use crate::pinned::PinnedHome;
use crate::prefs::{CommandBarPlace, ShellPrefs};
use crate::spaces::{own_spaces, space_view};
use crate::tab_cycle::TabCycle;
use crate::tab_drag::{TabDrag, record_activation, remember_active};
use crate::tab_looks::{TabLooks, dress_snapshot};
use crate::workspace_theme::WorkspaceTheme;

/// A sheet or dialog over the window. `Location` is ⌘L's centred field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panel {
    Updates,
    Settings,
    History,
    Bookmarks,
    Downloads,
    Command,
    NewTab,
    Location,
    /// The spaces to bring from Arc.
    ArcSpaces,
}

/// The shell's own popovers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PopoverName {
    /// The extensions; with the address in the toolbar, the page controls.
    Extensions,
    /// The page controls, turned to Restyle, from an address elsewhere.
    Restyle,
    Downloads,
    /// The Space's colours, over the page's corner.
    Colours,
}

/// Places popovers attach to; `Page` is where pages show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AnchorName {
    Site,
    Requests,
    Extensions,
    Downloads,
    Address,
    Page,
}

/// Which side a hover card opens on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardSide {
    Right,
    Below,
}

/// A tab's hover card.
#[derive(Clone, Debug, PartialEq)]
pub struct HoverCard {
    pub tab_id: String,
    pub anchor: Rect,
    pub side: CardSide,
}

/// Naming a tab group, a tab, a folder or a space.
#[derive(Clone, Debug, PartialEq)]
pub enum GroupDialog {
    New {
        tab_id: String,
    },
    Rename {
        group_id: String,
    },
    RenameTab {
        tab_id: String,
    },
    RenameFolder {
        folder_id: String,
    },
    /// A new space with the colour it will take, and whether it keeps data of its own.
    NewSpace {
        theme: Option<WorkspaceTheme>,
        own_data: bool,
    },
    RenameSpace {
        space_id: String,
    },
}

/// A notice under the toolbar. `serial` tells notices with the same words apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusMessage {
    pub text: String,
    pub is_error: bool,
    pub serial: u64,
}

/// Whether an icon is all one dark or light colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconTone {
    Dark,
    Light,
    Mixed,
    Colour,
}

/// A two-finger swipe over the page, as Chromium reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HistorySwipe {
    pub back: bool,
    pub progress: f64,
    pub ready: bool,
    pub ended: bool,
}

/// The last change of space, for the slide between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpaceMove {
    /// 1 to the right.
    pub direction: i8,
    pub serial: u64,
}

/// A favourite folder opened under its tile.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenFolder {
    pub folder_id: String,
    pub anchor: Rect,
}

/// `BrowserState`.
#[derive(Clone, Debug, PartialEq)]
pub struct BrowserState {
    /// What the window shows: Chromium's snapshot, WebKit tabs as WebKit shows them.
    pub snapshot: Option<Arc<Snapshot>>,
    /// Chromium's own snapshot.
    pub engine_snapshot: Option<Arc<Snapshot>>,
    pub connection_error: Option<String>,
    pub panel: Option<Panel>,
    pub return_to_page: bool,
    pub popover: Option<PopoverName>,
    /// A quiet request the person chose to see.
    pub revealed_prompt_id: Option<String>,
    pub status_message: Option<StatusMessage>,
    pub notes: Notes,
    pub hiding: Hiding,
    pub address_focus: u64,
    pub address_revert: u64,
    pub omnibox: Option<Omnibox>,
    /// Icons and cached misses by favicon key.
    pub favicons: HashMap<String, CachedIcon>,
    favicon_order: VecDeque<String>,
    page_icon_order: VecDeque<String>,
    pub anchors: BTreeMap<AnchorName, Rect>,
    pub window_size: (f64, f64),
    /// Counts new downloads' icons reaching the downloads button.
    pub download_landings: u64,
    pub tab_drag: Option<TabDrag>,
    /// Where each page on screen is, by tab.
    pub panes: Panes,
    pub favourite_zone: Option<GridZone>,
    /// A tab dragged over the favourites, and the slot it would be pinned into.
    pub pin_drop: Option<(String, usize)>,
    /// Tabs most recently active first.
    pub recent_tabs: Vec<String>,
    /// A Control-Tab gesture, including the time between presses.
    pub tab_cycle: Option<TabCycle>,
    pub group_dialog: Option<GroupDialog>,
    pub open_folder: Option<OpenFolder>,
    pub hover_card: Option<HoverCard>,
    /// The hidden tabs, slid in over the page.
    pub peeking: bool,
    /// The window is in front.
    pub window_key: bool,
    /// macOS reports visible window content and normal power mode.
    pub ambient_motion: bool,
    /// Which of the window's edges meet the screen's: (left, top).
    pub screen_edges: (bool, bool),
    /// Deepest centre that keeps each window button inside its title bar.
    pub window_buttons_max_center: f64,
    pub history_swipe: Option<HistorySwipe>,
    pub tab_looks: TabLooks,
    /// Where each pinned tab started, by tab.
    pub pinned_homes: BTreeMap<String, PinnedHome>,
    /// The space the window shows; `None` in windows without spaces.
    pub active_space: Option<String>,
    /// The tab last selected in each space.
    pub last_selected: BTreeMap<String, String>,
    /// Full rows only when filtering by space hides some in `snapshot`.
    /// Read them through [`Self::all_tabs`].
    pub tabs_before_space_filter: Vec<Arc<Tab>>,
    pub space_move: Option<SpaceMove>,
    /// Tests only: the window's interface fails as it next draws.
    pub fail_in_render: bool,
}

impl Default for BrowserState {
    fn default() -> Self {
        Self {
            snapshot: None,
            engine_snapshot: None,
            connection_error: None,
            panel: None,
            return_to_page: false,
            popover: None,
            revealed_prompt_id: None,
            status_message: None,
            notes: Notes::default(),
            hiding: Hiding::default(),
            address_focus: 0,
            address_revert: 0,
            omnibox: None,
            favicons: HashMap::new(),
            favicon_order: VecDeque::new(),
            page_icon_order: VecDeque::new(),
            anchors: BTreeMap::new(),
            window_size: (0.0, 0.0),
            download_landings: 0,
            tab_drag: None,
            panes: Vec::new(),
            favourite_zone: None,
            pin_drop: None,
            recent_tabs: Vec::new(),
            tab_cycle: None,
            group_dialog: None,
            open_folder: None,
            hover_card: None,
            peeking: false,
            window_key: true,
            ambient_motion: true,
            screen_edges: (true, true),
            window_buttons_max_center: 0.0,
            history_swipe: None,
            tab_looks: TabLooks::new(),
            pinned_homes: BTreeMap::new(),
            active_space: None,
            last_selected: BTreeMap::new(),
            tabs_before_space_filter: Vec::new(),
            space_move: None,
            fail_in_render: false,
        }
    }
}

impl BrowserState {
    /// All window tabs with their display names and engine overlays.
    pub fn all_tabs(&self) -> &[Arc<Tab>] {
        if self.tabs_before_space_filter.is_empty() {
            self.snapshot.as_ref().map_or(&[], |view| view.tabs.as_slice())
        } else {
            &self.tabs_before_space_filter
        }
    }
}

/// Draws the shell's own changes (WebKit tabs) over a Chromium snapshot.
pub type SnapshotOverlay = Box<dyn Fn(&Arc<Snapshot>) -> Arc<Snapshot>>;

/// What the store's owner does after an event.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Make this call; a failure is shown as a status message.
    Call(Call),
    /// Read a current snapshot, accept it, then [`BrowserStore::retire_palette_after`].
    RetirePalette(Panel),
    /// A :space command for the window's spaces.
    SpaceCommand { verb: String, arg: String, space_id: String },
    /// Tests only: panic from a timer, outside drawing.
    PanicInTimer,
}

const FAVICON_LIMIT: usize = 300;

/// A window's store.
pub struct BrowserStore {
    pub window_id: String,
    pub state: BrowserState,
    overlay: Option<SnapshotOverlay>,
    serial: u64,
}

impl std::fmt::Debug for BrowserStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BrowserStore").field("window_id", &self.window_id).finish_non_exhaustive()
    }
}

fn is_blank(url: &str) -> bool {
    url == "about:blank" || url.starts_with("chrome://") || url.starts_with("merlin://")
}

/// Each pinned tab's page when first seen pinned; unpinned and closed tabs
/// are forgotten. `None` when nothing changed.
pub fn remember_pinned_homes(homes: &BTreeMap<String, PinnedHome>, tabs: &[Arc<Tab>]) -> Option<BTreeMap<String, PinnedHome>> {
    let mut known = 0;
    let mut added = false;
    for tab in tabs.iter().filter(|t| t.pinned) {
        if homes.contains_key(&tab.id) {
            known += 1;
        } else if !tab.url.is_empty() && !is_blank(&tab.url) {
            added = true;
            break;
        }
    }
    if !added && known == homes.len() {
        return None;
    }
    let mut next = BTreeMap::new();
    for tab in tabs.iter().filter(|t| t.pinned) {
        let home = match homes.get(&tab.id) {
            Some(home) => home.clone(),
            None if !tab.url.is_empty() && !is_blank(&tab.url) => PinnedHome { url: tab.url.clone(), title: tab.title.clone() },
            None => continue,
        };
        next.insert(tab.id.clone(), home);
    }
    Some(next)
}

/// Copy the two unchanged runs of tabs into their final positions. Never
/// splice a shared strip, which has its own ordering across windows.
fn splice_tabs(last: &Snapshot, next: &Snapshot, update: &TabUpdate, edit: &TabSplice) -> Option<Vec<Arc<Tab>>> {
    let width = edit.following.len() + 1;
    if update.count.abs_diff(last.tabs.len()) != width || last.tabs.iter().any(|tab| tab.shared_from.is_some()) {
        return None;
    }
    let ids = std::iter::once(&edit.id).chain(&edit.following);
    if ids.clone().any(String::is_empty) {
        return None;
    }
    let (left, right) = last.tabs.split_at_checked(edit.index)?;
    let mut tabs = Vec::with_capacity(update.count);
    tabs.extend_from_slice(left);
    if update.count > last.tabs.len() {
        // Avoid allocating an index for the common single-tab case.
        if width == 1 {
            if last.tabs.iter().any(|tab| tab.id == edit.id) {
                return None;
            }
        } else {
            let added: HashSet<_> = ids.clone().collect();
            if added.len() != width || last.tabs.iter().any(|tab| added.contains(&tab.id)) {
                return None;
            }
        }
        for (offset, id) in ids.enumerate() {
            let row = update.indices.iter().position(|&i| i == edit.index + offset)?;
            let inserted = next.tabs.get(row)?;
            if &inserted.id != id || inserted.shared_from.is_some() {
                return None;
            }
            tabs.push(Arc::clone(inserted));
        }
        tabs.extend_from_slice(right);
    } else {
        let (removed, rest) = right.split_at_checked(width)?;
        if removed.iter().zip(ids).any(|(tab, id)| &tab.id != id || next.active_tab_id.as_ref() == Some(id)) {
            return None;
        }
        tabs.extend_from_slice(rest);
    }
    Some(tabs)
}

/// Expand a sparse tab update against the raw engine state, never the
/// filtered or WebKit-overlaid view. On a missed event, move or ID mismatch,
/// leave the current state intact and request a full read from Chromium.
pub fn expand_tabs(previous: Option<&Snapshot>, next: &mut Snapshot) -> bool {
    let Some(update) = next.tab_update.as_ref() else { return true };
    let Some(last) = previous else { return false };
    if last.window_id != next.window_id
        || last.session != next.session
        || last.private != next.private
        || update.base_revision != last.revision
        || next.revision <= last.revision
        || update.indices.len() != next.tabs.len()
        || (next.active_tab_id != last.active_tab_id
            && next.active_tab_id.as_ref().is_some_and(|id| !next.tabs.iter().any(|tab| &tab.id == id)))
    {
        return false;
    }
    let mut tabs = match &update.splice {
        Some(edit) => {
            let Some(tabs) = splice_tabs(last, next, update, edit) else { return false };
            tabs
        }
        None if update.count == last.tabs.len() => last.tabs.clone(),
        None => return false,
    };
    for (n, (&index, tab)) in update.indices.iter().zip(&next.tabs).enumerate() {
        let Some(old) = tabs.get(index) else { return false };
        if tab.id != old.id || tab.shared_from != old.shared_from || update.indices[..n].contains(&index) {
            return false;
        }
    }
    for (&index, tab) in update.indices.iter().zip(std::mem::take(&mut next.tabs)) {
        tabs[index] = tab;
    }
    next.tabs = tabs;
    next.tab_update = None;
    true
}

/// Keeps the previous `Arc`s for tabs and downloads that did not change, so
/// their rows skip drawing: a snapshot arrives whenever any tab loads, but
/// usually only one row changed.
pub fn share_unchanged(previous: &Snapshot, mut next: Snapshot) -> Snapshot {
    fn match_row<T: PartialEq + HasId>(old: &Arc<T>, new: &mut Arc<T>) -> bool {
        if Arc::ptr_eq(old, new) {
            return true;
        }
        if old.id() != new.id() {
            return false;
        }
        if **old == **new {
            *new = Arc::clone(old);
        }
        true
    }

    fn reuse<T: PartialEq + HasId>(old: &[Arc<T>], fresh: &mut [Arc<T>]) {
        // A single insertion or removal leaves two matching runs. Even in
        // a long strip, only a reorder or replacement needs an index.
        let mut first = 0;
        while first < old.len().min(fresh.len()) && match_row(&old[first], &mut fresh[first]) {
            first += 1;
        }
        let (mut a, mut b) = (old.len(), fresh.len());
        while a > first && b > first && match_row(&old[a - 1], &mut fresh[b - 1]) {
            a -= 1;
            b -= 1;
        }
        if a == first || b == first {
            return;
        }
        let by_id: HashMap<_, _> = old[first..a].iter().map(|t| (t.id(), t)).collect();
        for item in &mut fresh[first..b] {
            if let Some(before) = by_id.get(item.id()) {
                match_row(before, item);
            }
        }
    }
    reuse(&previous.tabs, &mut next.tabs);
    reuse(&previous.downloads, &mut next.downloads);
    next
}

// Only tabs owned by this window enter the activation history and the
// Control-Tab gesture. A selection change, a load, or extra rows anywhere
// in the strip cannot invalidate those IDs. Check in a single forward pass.
fn keeps_owned_tabs(old: &Snapshot, next: &Snapshot) -> bool {
    let mut remaining = next.tabs.iter();
    old.tabs.iter().all(|tab| {
        tab.shared_from.is_some() || remaining.any(|new| Arc::ptr_eq(tab, new) || (new.shared_from.is_none() && new.id == tab.id))
    })
}

/// Items kept by ID between snapshots.
pub trait HasId {
    fn id(&self) -> &str;
}
impl HasId for Tab {
    fn id(&self) -> &str {
        &self.id
    }
}
impl HasId for Download {
    fn id(&self) -> &str {
        &self.id
    }
}

impl BrowserStore {
    pub fn new(window_id: impl Into<String>) -> Self {
        Self { window_id: window_id.into(), state: BrowserState::default(), overlay: None, serial: 0 }
    }

    /// Sets how WebKit tabs are drawn over Chromium's snapshot.
    pub fn set_overlay(&mut self, overlay: SnapshotOverlay) {
        self.overlay = Some(overlay);
    }

    fn next_serial(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }

    /// What the window shows of Chromium's snapshot: WebKit's pages and the
    /// tabs' own names over it, then only the space showing.
    fn present(&self, engine: &Arc<Snapshot>, prefs: &ShellPrefs) -> (Arc<Snapshot>, Vec<Arc<Tab>>) {
        let overlaid = self.overlay.as_ref().map_or_else(|| engine.clone(), |overlay| overlay(engine));
        let dressed = dress_snapshot(&overlaid, &self.state.tab_looks);
        let Some(active) = self.state.active_space.as_deref() else { return (dressed, Vec::new()) };
        let mine = own_spaces(&prefs.spaces, engine.data.as_deref());
        let view = space_view(&dressed, &mine, Some(active));
        if Arc::ptr_eq(&view, &dressed) {
            return (view, Vec::new());
        }
        let rows = Arc::try_unwrap(dressed).map_or_else(|shared| shared.tabs.clone(), |owned| owned.tabs);
        (view, rows)
    }

    /// Applies a validated snapshot unless an equal or newer one from this
    /// session is shown. True when it was applied.
    pub fn accept_snapshot(&mut self, next: Snapshot, prefs: &ShellPrefs) -> bool {
        if next.tab_update.is_some() {
            return false;
        }
        let current = self.state.engine_snapshot.clone();
        if let Some(current) = &current
            && current.session == next.session
            && current.revision >= next.revision
        {
            return false;
        }
        let engine = Arc::new(match &current {
            Some(current) => share_unchanged(current, next),
            None => next,
        });
        // A load, favicon or title change leaves the history and any
        // Control-Tab gesture alone. Only a change of tabs needs this work.
        if current.as_ref().is_none_or(|old| old.session != engine.session) {
            self.state.recent_tabs.clear();
            self.state.tab_cycle = None;
        } else if current.as_ref().is_some_and(|old| !keeps_owned_tabs(old, &engine)) {
            let open: HashSet<_> = engine.tabs.iter().filter(|t| t.shared_from.is_none()).map(|t| t.id.as_str()).collect();
            remember_active(&mut self.state.recent_tabs, engine.active_tab_id.as_deref(), &open);
            if self.state.tab_cycle.as_mut().is_some_and(|cycle| !cycle.retain(&open)) {
                self.state.tab_cycle = None;
            }
        }
        if self.state.recent_tabs.first() != engine.active_tab_id.as_ref()
            && let Some(active) = engine.active_tab().filter(|tab| tab.shared_from.is_none())
        {
            record_activation(&mut self.state.recent_tabs, &active.id);
        }
        let (snapshot, all_tabs) = self.present(&engine, prefs);
        if let Some(homes) = remember_pinned_homes(&self.state.pinned_homes, &snapshot.tabs) {
            self.state.pinned_homes = homes;
        }
        // A card for a tab that closed, or one the keyboard moved on from,
        // goes; so does a peek once the tabs show again.
        let before = self.state.snapshot.clone();
        let keyed = before.as_ref().is_some_and(|before| {
            before.active_tab_id != snapshot.active_tab_id
                || before.tabs.len() != snapshot.tabs.len()
                || (!before.find.as_ref().is_some_and(|f| f.visible) && snapshot.find.as_ref().is_some_and(|f| f.visible))
                || before.modal.pending != snapshot.modal.pending
        });
        if self.state.hover_card.as_ref().is_some_and(|card| keyed || !snapshot.tabs.iter().any(|t| t.id == card.tab_id)) {
            self.state.hover_card = None;
        }
        self.state.peeking = self.state.peeking && snapshot.modal.sidebar_hidden.unwrap_or(false);
        let modal = &snapshot.modal;
        let changed = before
            .as_ref()
            .is_none_or(|b| b.modal.message != modal.message || b.modal.message_is_error != modal.message_is_error);
        if !modal.message.is_empty() && changed {
            let (text, is_error) = (modal.message.clone(), modal.message_is_error.unwrap_or(false));
            let serial = self.next_serial();
            self.state.status_message = Some(StatusMessage { text, is_error, serial });
        }
        match self.state.hiding.follow(modal.hide.as_ref()) {
            HideNews::Started => self.state.notes.clear(),
            HideNews::Hidden { text, block } => self.show_note("eye.slash", text, Some(("Undo", NoteAct::PutBack(block)))),
            HideNews::Nothing => {}
        }
        self.state.engine_snapshot = Some(engine);
        self.state.snapshot = Some(snapshot);
        self.state.tabs_before_space_filter = all_tabs;
        self.state.connection_error = None;
        true
    }

    /// Shows the snapshot again after the overlay's own state changed.
    pub fn refresh_overlay(&mut self, prefs: &ShellPrefs) {
        let Some(engine) = self.state.engine_snapshot.clone() else { return };
        let (snapshot, all_tabs) = self.present(&engine, prefs);
        self.state.snapshot = Some(snapshot);
        self.state.tabs_before_space_filter = all_tabs;
    }

    /// Shows a notice; returns its serial for [`Self::dismiss_status_message`].
    pub fn show_status_message(&mut self, text: impl Into<String>, is_error: bool) -> u64 {
        let serial = self.next_serial();
        self.state.status_message = Some(StatusMessage { text: text.into(), is_error, serial });
        serial
    }

    /// Shows a note over the foot of the page.
    pub fn show_note(&mut self, symbol: &'static str, text: String, act: Option<(&'static str, NoteAct)>) {
        let serial = self.next_serial();
        self.state.notes.add(Note { serial, symbol, text, act });
    }

    /// Hides the notice `serial`, if it still shows.
    pub fn dismiss_status_message(&mut self, serial: u64) {
        if self.state.status_message.as_ref().is_some_and(|m| m.serial == serial) {
            self.state.status_message = None;
        }
    }

    /// A failure: a notice once the window shows, else the connection error.
    pub fn fail(&mut self, message: impl Into<String>) {
        let message = message.into();
        if self.state.snapshot.is_some() {
            self.show_status_message(message, true);
        } else {
            self.state.connection_error = Some(message);
        }
    }

    /// Native requests to open a panel. Extensions is a popover here.
    pub fn open_native_panel(&mut self, panel: NativePanel) {
        let panel = match panel.as_str() {
            "extensions" => {
                self.state.popover = Some(PopoverName::Extensions);
                self.state.panel = None;
                return;
            }
            "newTab" => {
                // Command-T again while the pop-up is open asks its field for the focus.
                if self.state.panel == Some(Panel::NewTab) {
                    self.state.address_focus += 1;
                }
                Panel::NewTab
            }
            "settings" => Panel::Settings,
            "history" => Panel::History,
            "bookmarks" => Panel::Bookmarks,
            "downloads" => Panel::Downloads,
            _ => Panel::Updates,
        };
        self.state.return_to_page = matches!(panel, Panel::Settings | Panel::History | Panel::Bookmarks | Panel::Downloads)
            || (panel == Panel::NewTab && self.state.return_to_page);
        if panel == Panel::NewTab {
            self.state.return_to_page = false;
        }
        self.state.panel = Some(panel);
        self.state.popover = None;
    }

    /// Keeps an icon, forgetting the oldest past the limit.
    pub fn remember_favicon(&mut self, key: &str, url: &str) {
        let data = IconData::from_url(url).map(Arc::new);
        if let Some(known) = self.state.favicons.get_mut(key) {
            if known.data != data {
                *known = CachedIcon { data, tone: None };
            }
            return;
        }
        self.insert_favicon(key.to_owned(), CachedIcon { data, tone: None });
    }

    /// A later lookup may already have supplied an icon while the worker
    /// was decoding. Do not overwrite it or populate the image cache twice.
    pub fn finish_tab_icon(&mut self, key: String, load: impl FnOnce() -> CachedIcon) {
        if !self.state.favicons.contains_key(&key) {
            self.insert_favicon(key, load());
        }
    }

    fn insert_favicon(&mut self, key: String, icon: CachedIcon) {
        // Browsing a long history must not evict the live tab strip,
        // and a large tab session must not evict visible bookmark misses.
        let order = if key.starts_with("page:") { &mut self.state.page_icon_order } else { &mut self.state.favicon_order };
        self.state.favicons.insert(key.clone(), icon);
        order.push_back(key);
        if order.len() > FAVICON_LIMIT
            && let Some(oldest) = order.pop_front()
        {
            self.state.favicons.remove(&oldest);
        }
    }

    fn native_panel(panel: NativePanel) -> Panel {
        match panel.as_str() {
            "settings" => Panel::Settings,
            "history" => Panel::History,
            "bookmarks" => Panel::Bookmarks,
            "downloads" => Panel::Downloads,
            "newTab" => Panel::NewTab,
            _ => Panel::Updates,
        }
    }

    fn palette_visible(&self) -> bool {
        self.state.snapshot.as_ref().and_then(|s| s.modal.palette.as_ref()).is_some_and(|p| p.visible)
    }

    /// After the current snapshot a retiring sheet asked for: the palette
    /// goes if it shows while the sheet is still up.
    pub fn retire_palette_after(&self, panel: Panel) -> Option<Call> {
        let showing = if panel == Panel::Updates && self.state.popover == Some(PopoverName::Extensions) {
            true
        } else {
            self.state.panel == Some(panel)
        };
        (showing && self.palette_visible()).then_some(Call::ModalPaletteKey { key: PaletteKey::Cancel })
    }

    /// Handles one event for this window.
    pub fn handle_event(&mut self, event: EngineEvent, prefs: &ShellPrefs) -> Vec<Effect> {
        match event {
            EngineEvent::Snapshot { snapshot } => {
                self.accept_snapshot(*snapshot, prefs);
            }
            EngineEvent::AddressFocus { .. } => {
                // ⌘L in the centre edits the current page's address over the page.
                let active = self.state.snapshot.as_ref().is_some_and(|s| s.active_tab_id.is_some());
                if prefs.command_bar_placement == CommandBarPlace::Centred && self.state.panel != Some(Panel::NewTab) && active {
                    self.state.panel = Some(Panel::Location);
                    self.state.popover = None;
                }
                self.state.address_focus += 1;
            }
            EngineEvent::AddressRevert { .. } => {
                self.state.address_revert += 1;
                self.state.omnibox = None;
            }
            EngineEvent::CommandOpen { .. } => {
                self.state.panel = Some(Panel::Command);
                self.state.popover = None;
            }
            EngineEvent::PanelOpen { panel, .. } => {
                // A menu shortcut can open a sheet while the command palette
                // still owns the keyboard: the palette is retired first. The
                // shown snapshot may not have it open yet, so a current one is
                // asked for when it doesn't.
                let retire = if self.palette_visible() {
                    Effect::Call(Call::ModalPaletteKey { key: PaletteKey::Cancel })
                } else if panel.as_str() == "extensions" {
                    Effect::RetirePalette(Panel::Updates)
                } else {
                    Effect::RetirePalette(Self::native_panel(panel))
                };
                self.open_native_panel(panel);
                return vec![retire];
            }
            EngineEvent::HistorySwipe { direction, progress, ready, ended, .. } => {
                let back = direction == merlin_protocol::events::SwipeDirection::Back;
                self.state.history_swipe = Some(HistorySwipe { back, progress, ready, ended });
            }
            EngineEvent::SpaceCommand { verb, arg, space_id, .. } => {
                return vec![Effect::SpaceCommand { verb, arg, space_id }];
            }
            EngineEvent::OmniboxResults { query_id, items, .. } => {
                // Results for an older query never replace newer ones.
                if let Some(next) = accept_results(self.state.omnibox.as_ref(), &query_id, items) {
                    self.state.omnibox = Some(next);
                }
            }
            EngineEvent::EngineError { message, .. } => {
                self.show_status_message(message, true);
            }
            EngineEvent::LinkRouted { note, .. } => {
                if let Some(text) = routed_text(&note) {
                    self.show_note("arrow.triangle.branch", text, Some(("Edit Rule", NoteAct::EditRules)));
                }
            }
            EngineEvent::TestThrow { r#where, .. } => {
                if r#where == merlin_protocol::events::ThrowSite::Render {
                    self.state.fail_in_render = true;
                } else {
                    return vec![Effect::PanicInTimer];
                }
            }
            // The window model keeps the link under the pointer, and the
            // compact window's field is no window's.
            EngineEvent::Reply { .. }
            | EngineEvent::PageLink { .. }
            | EngineEvent::WindowClosing { .. }
            | EngineEvent::TestCompactField { .. } => {}
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pinned::away_from_home;
    use crate::testing::snapshot_value;
    use merlin_protocol::{CommandPalette, DownloadState, FindState, TabMedia, Zoom};

    fn snapshot(revision: u32) -> Snapshot {
        let mut s = snapshot_value();
        s.session = "s".into();
        s.window_id = "w".into();
        s.revision = revision.into();
        s
    }

    fn with_tabs(revision: u32, tabs: Vec<Tab>, active: Option<&str>) -> Snapshot {
        let mut s = snapshot(revision);
        s.tabs = tabs.into_iter().map(Arc::new).collect();
        s.active_tab_id = active.map(Into::into);
        s
    }

    fn tab(id: &str, title: &str) -> Tab {
        Tab { id: id.into(), title: title.into(), url: "https://a.test/".into(), ..Tab::default() }
    }

    #[test]
    fn all_tabs_borrows_the_visible_list_unless_a_space_hides_rows() {
        use crate::spaces::Space;
        use crate::tab_looks::TabLook;

        let prefs = ShellPrefs {
            spaces: vec![Space::new("desk", "Desk", "house"), Space::new("read", "Read", "book")],
            ..ShellPrefs::default()
        };
        let mut store = BrowserStore::new("w");
        assert!(store.state.all_tabs().is_empty());
        let other = Tab { space: Some("read".into()), ..tab("b", "Page") };
        store.accept_snapshot(with_tabs(1, vec![tab("a", "Here"), other], Some("a")), &prefs);
        let visible = |state: &BrowserState| state.snapshot.as_ref().unwrap().tabs.as_ptr();
        assert_eq!(store.state.all_tabs().as_ptr(), visible(&store.state));

        store.state.active_space = Some("desk".into());
        store.state.tab_looks.insert("b".into(), TabLook { name: Some("Notes".into()), symbol: None });
        store.refresh_overlay(&prefs);
        assert_eq!(store.state.snapshot.as_ref().unwrap().tabs.len(), 1);
        assert_eq!(store.state.all_tabs().len(), 2);
        assert_eq!(store.state.all_tabs()[1].name.as_deref(), Some("Notes"));
        assert_eq!(store.state.engine_snapshot.as_ref().unwrap().tabs[1].name, None);

        store.state.active_space = Some("read".into());
        store.refresh_overlay(&prefs);
        assert!(store.state.tabs_before_space_filter.is_empty());
        assert_eq!(store.state.all_tabs().len(), 2);
        assert_eq!(store.state.all_tabs().as_ptr(), visible(&store.state));
        store.accept_snapshot(with_tabs(2, vec![tab("a", "Here")], Some("a")), &prefs);
        assert_eq!(store.state.all_tabs().len(), 1);
    }

    #[test]
    fn tab_updates_share_untouched_rows_and_preserve_window_updates() {
        let last = with_tabs(1, vec![tab("a", "Page"), tab("b", "Old")], Some("a"));
        let mut next = with_tabs(6, vec![tab("b", "Reloaded")], Some("b"));
        next.tab_update = Some(TabUpdate { base_revision: 1.0, count: 2, indices: vec![1], splice: None });
        assert!(expand_tabs(Some(&last), &mut next));
        assert!(Arc::ptr_eq(&next.tabs[0], &last.tabs[0]));
        assert_eq!(next.tabs[1].title, "Reloaded");
        assert!(next.tab_update.is_none());
        let mut progress = with_tabs(7, vec![], Some("b"));
        progress.tab_update = Some(TabUpdate { base_revision: 6.0, count: 2, indices: vec![], splice: None });
        progress.toolbar_hidden = Some(true);
        assert!(expand_tabs(Some(&next), &mut progress));
        assert_eq!(progress.toolbar_hidden, Some(true));
        assert!(Arc::ptr_eq(&progress.tabs[1], &next.tabs[1]));
    }

    #[test]
    fn tab_splices_apply_changes_in_the_final_order_and_keep_untouched_rows() {
        let last = with_tabs(1, vec![tab("a", "Page"), tab("b", "Old")], Some("b"));
        let mut next = with_tabs(2, vec![tab("b", "Loaded"), tab("c", "New")], Some("c"));
        let edit = TabSplice { index: 1, id: "c".into(), following: vec![] };
        next.tab_update = Some(TabUpdate { base_revision: 1.0, count: 3, indices: vec![2, 1], splice: Some(edit.clone()) });
        assert!(expand_tabs(Some(&last), &mut next));
        assert!(Arc::ptr_eq(&last.tabs[0], &next.tabs[0]));
        assert_eq!(next.tabs[1].id, "c");
        assert_eq!(next.tabs[2].title, "Loaded");
        assert!(next.tab_update.is_none());

        let mut closed = with_tabs(3, vec![tab("b", "Active")], Some("b"));
        closed.tab_update = Some(TabUpdate { base_revision: 2.0, count: 2, indices: vec![1], splice: Some(edit) });
        assert!(expand_tabs(Some(&next), &mut closed));
        assert!(Arc::ptr_eq(&last.tabs[0], &closed.tabs[0]));
        assert_eq!(closed.tabs[1].title, "Active");

        // Closing an inactive row can be the only change in the frame.
        let mut background = with_tabs(4, vec![], Some("b"));
        background.tab_update = Some(TabUpdate {
            base_revision: 3.0,
            count: 1,
            indices: vec![],
            splice: Some(TabSplice { index: 0, id: "a".into(), following: vec![] }),
        });
        assert!(expand_tabs(Some(&closed), &mut background));
        assert_eq!(background.tabs.len(), 1);
        assert!(Arc::ptr_eq(&closed.tabs[1], &background.tabs[0]));
    }

    #[test]
    fn tab_ranges_reuse_the_unchanged_ends_and_apply_updates_in_final_order() {
        let last = with_tabs(1, vec![tab("a", "Page"), tab("b", "Old"), tab("z", "End")], Some("b"));
        let mut next = with_tabs(2, vec![tab("d", "Two"), tab("b", "Loaded"), tab("c", "One")], Some("d"));
        let splice = TabSplice { index: 1, id: "c".into(), following: vec!["d".into()] };
        next.tab_update = Some(TabUpdate { base_revision: 1.0, count: 5, indices: vec![2, 3, 1], splice: Some(splice.clone()) });
        assert!(expand_tabs(Some(&last), &mut next));
        assert!(Arc::ptr_eq(&last.tabs[0], &next.tabs[0]));
        assert_eq!(next.tabs[1].title, "One");
        assert_eq!(next.tabs[2].title, "Two");
        assert_eq!(next.tabs[3].title, "Loaded");
        assert!(Arc::ptr_eq(&last.tabs[2], &next.tabs[4]));

        let mut closed = with_tabs(3, vec![tab("b", "Active")], Some("b"));
        closed.tab_update = Some(TabUpdate { base_revision: 2.0, count: 3, indices: vec![1], splice: Some(splice) });
        assert!(expand_tabs(Some(&next), &mut closed));
        assert!(Arc::ptr_eq(&last.tabs[0], &closed.tabs[0]));
        assert_eq!(closed.tabs[1].title, "Active");
        assert!(Arc::ptr_eq(&last.tabs[2], &closed.tabs[2]));
    }

    #[test]
    fn tab_ranges_reject_partial_rows_duplicates_and_stale_removals() {
        let last = with_tabs(1, vec![tab("a", "Page"), tab("b", "Old"), tab("c", "End")], Some("a"));
        for (first, second, count, rows, indices) in [
            ("x", "y", 5, vec![tab("x", "One")], vec![1]),
            ("x", "y", 5, vec![tab("y", "Two"), tab("x", "One")], vec![1, 2]),
            ("x", "x", 5, vec![tab("x", "One"), tab("x", "Two")], vec![1, 2]),
            ("x", "b", 5, vec![tab("x", "One"), tab("b", "Duplicate")], vec![1, 2]),
            ("x", "", 5, vec![tab("x", "One"), tab("", "Missing")], vec![1, 2]),
            ("b", "x", 1, vec![], vec![]),
            ("c", "b", 1, vec![], vec![]),
            ("b", "c", 2, vec![], vec![]),
        ] {
            let mut next = with_tabs(2, rows, Some("a"));
            let splice = Some(TabSplice { index: 1, id: first.into(), following: vec![second.into()] });
            next.tab_update = Some(TabUpdate { base_revision: 1.0, count, indices, splice });
            let unchanged = next.clone();
            assert!(!expand_tabs(Some(&last), &mut next));
            assert_eq!(next, unchanged);
        }
    }

    #[test]
    fn tab_splices_reject_wrong_ids_positions_counts_and_shared_strips_without_mutation() {
        let last = with_tabs(2, vec![tab("a", "Page"), tab("b", "Other")], Some("a"));
        let shared = Tab { shared_from: Some("peer".into()), ..tab("c", "Shared") };
        for (index, id, count, rows, indices) in [
            (1, "b", 3, vec![tab("b", "Duplicate")], vec![1]),
            (1, "c", 3, vec![shared.clone()], vec![1]),
            (1, "c", 3, vec![tab("d", "Wrong")], vec![1]),
            (1, "c", 3, vec![tab("c", "Missing")], vec![2]),
            (1, "c", 3, vec![tab("c", "New"), tab("c", "Twice")], vec![1, 1]),
            (3, "c", 3, vec![tab("c", "Past end")], vec![3]),
            (1, "c", 3, vec![], vec![]),
            (1, "c", 4, vec![tab("c", "Gap")], vec![1]),
            (1, "b", 2, vec![], vec![]),
            (0, "a", 1, vec![], vec![]),
            (0, "b", 1, vec![], vec![]),
            (2, "c", 1, vec![], vec![]),
        ] {
            let mut next = with_tabs(3, rows, Some("a"));
            let splice = Some(TabSplice { index, id: id.into(), following: vec![] });
            next.tab_update = Some(TabUpdate { base_revision: 2.0, count, indices, splice });
            let unchanged = next.clone();
            assert!(!expand_tabs(Some(&last), &mut next));
            assert_eq!(next, unchanged);
        }
        let peer = with_tabs(2, vec![tab("a", "Page"), shared], Some("a"));
        let mut next = with_tabs(3, vec![], Some("a"));
        next.tab_update = Some(TabUpdate {
            base_revision: 2.0,
            count: 1,
            indices: vec![],
            splice: Some(TabSplice { index: 1, id: "c".into(), following: vec![] }),
        });
        assert!(!expand_tabs(Some(&peer), &mut next));
    }

    #[test]
    fn sparse_updates_require_the_exact_strip_and_delivery() {
        let last = with_tabs(2, vec![tab("a", "Page"), tab("b", "Second")], Some("a"));
        let mut next = with_tabs(3, vec![tab("a", "Changed")], Some("a"));
        next.tab_update = Some(TabUpdate { base_revision: 2.0, count: 2, indices: vec![0], splice: None });
        assert!(!expand_tabs(None, &mut next));
        for other in [
            Snapshot { private: true, ..last.clone() },
            Snapshot { session: "new".into(), ..last.clone() },
            Snapshot { window_id: "peer".into(), ..last.clone() },
            Snapshot { revision: 1.0, ..last.clone() },
            with_tabs(2, vec![tab("b", "Second"), tab("a", "Page")], Some("a")),
            with_tabs(2, vec![tab("a", "Page")], Some("a")),
        ] {
            assert!(!expand_tabs(Some(&other), &mut next));
        }
        next.tab_update.as_mut().unwrap().indices = vec![2];
        assert!(!expand_tabs(Some(&last), &mut next));
        assert_eq!(next.tabs.len(), 1);
    }

    fn palette(visible: bool) -> CommandPalette {
        CommandPalette {
            visible,
            prompt: "History".into(),
            placeholder: String::new(),
            text: String::new(),
            rows: vec![],
            selected: -1.0,
            error: String::new(),
            status: String::new(),
        }
    }

    fn prefs() -> ShellPrefs {
        ShellPrefs::default()
    }

    #[test]
    fn a_late_initial_response_cannot_overwrite_a_newer_tab_event() {
        let mut store = BrowserStore::new("w");
        store.handle_event(EngineEvent::Snapshot { snapshot: Box::new(snapshot(3)) }, &prefs());
        assert!(!store.accept_snapshot(snapshot(1), &prefs()));
        assert_eq!(store.state.snapshot.as_ref().unwrap().revision, 3.0);
    }

    #[test]
    fn status_messages_survive_unrelated_browser_updates_and_an_earlier_dismissal() {
        let mut store = BrowserStore::new("w");
        let mut first = snapshot(1);
        first.modal.message = "Saved workspace".into();
        store.accept_snapshot(first.clone(), &prefs());
        let command = store.state.status_message.clone().unwrap();
        assert_eq!((command.text.as_str(), command.is_error), ("Saved workspace", false));
        store.show_status_message("This download could not be opened", true);
        store.accept_snapshot(Snapshot { revision: 2.0, ..first.clone() }, &prefs());
        store.dismiss_status_message(command.serial);
        let failure = store.state.status_message.clone().unwrap();
        assert_eq!((failure.text.as_str(), failure.is_error), ("This download could not be opened", true));
        store.dismiss_status_message(failure.serial);
        store.accept_snapshot(Snapshot { revision: 3.0, ..first }, &prefs());
        assert_eq!(store.state.status_message, None);
    }

    #[test]
    fn suggestions_for_an_older_query_are_ignored() {
        use crate::omnibox::SearchOwner;
        use merlin_protocol::{Suggestion, SuggestionKind};
        let mut store = BrowserStore::new("w");
        store.state.omnibox = Some(Omnibox {
            query_id: "q2".into(),
            text: "exa".into(),
            items: vec![],
            items_query_id: None,
            selected: -1,
            owner: SearchOwner::Address,
            address_dark: None,
        });
        let item = Suggestion {
            kind: SuggestionKind::Url,
            title: "Example".into(),
            detail: "example.com".into(),
            url: "https://example.com/".into(),
            completion: "mple.com".into(),
            default: true,
        };
        let results =
            |id: &str| EngineEvent::OmniboxResults { window_id: "w".into(), query_id: id.into(), items: vec![item.clone()] };
        store.handle_event(results("q1"), &prefs());
        assert!(store.state.omnibox.as_ref().unwrap().items.is_empty());
        store.handle_event(results("q2"), &prefs());
        assert_eq!(store.state.omnibox.as_ref().unwrap().items[0].url, "https://example.com/");
    }

    fn panel(name: &str) -> EngineEvent {
        EngineEvent::PanelOpen { window_id: "w".into(), panel: NativePanel::parse(name).unwrap() }
    }

    #[test]
    fn opening_settings_from_the_native_menu_dismisses_an_active_command_palette() {
        let mut store = BrowserStore::new("w");
        let mut s = snapshot(1);
        s.modal.palette = Some(palette(true));
        store.accept_snapshot(s, &prefs());
        let effects = store.handle_event(panel("settings"), &prefs());
        assert_eq!(effects, [Effect::Call(Call::ModalPaletteKey { key: PaletteKey::Cancel })]);
        assert_eq!(store.state.panel, Some(Panel::Settings));
    }

    #[test]
    fn a_sheet_that_opens_before_the_snapshot_showing_the_palette_still_dismisses_it_and_never_one_opened_afterwards() {
        let mut store = BrowserStore::new("w");
        store.accept_snapshot(snapshot(1), &prefs());
        let effects = store.handle_event(panel("downloads"), &prefs());
        assert_eq!(effects, [Effect::RetirePalette(Panel::Downloads)]);
        assert_eq!(store.state.panel, Some(Panel::Downloads));
        // The current snapshot, asked for then, shows the palette open.
        let mut current = snapshot(2);
        current.modal.palette = Some(palette(true));
        store.accept_snapshot(current, &prefs());
        assert_eq!(store.retire_palette_after(Panel::Downloads), Some(Call::ModalPaletteKey { key: PaletteKey::Cancel }));

        // No palette when the sheet opened: one opened later stays.
        store.state.panel = None;
        store.accept_snapshot(snapshot(3), &prefs());
        let effects = store.handle_event(panel("history"), &prefs());
        assert_eq!(effects, [Effect::RetirePalette(Panel::History)]);
        assert_eq!(store.retire_palette_after(Panel::History), None);
        let mut later = snapshot(4);
        later.modal.palette = Some(palette(true));
        store.handle_event(EngineEvent::Snapshot { snapshot: Box::new(later) }, &prefs());
    }

    #[test]
    fn native_menu_commands_open_the_matching_panel_or_popover() {
        let mut store = BrowserStore::new("w");
        store.open_native_panel(NativePanel::parse("extensions").unwrap());
        assert_eq!(store.state.popover, Some(PopoverName::Extensions));
        store.open_native_panel(NativePanel::parse("history").unwrap());
        assert_eq!((store.state.panel, store.state.popover), (Some(Panel::History), None));
    }

    #[test]
    fn command_t_opens_the_new_tab_pop_up_and_again_asks_its_field_for_the_focus() {
        let mut store = BrowserStore::new("w");
        store.open_native_panel(NativePanel::parse("newTab").unwrap());
        assert_eq!(store.state.panel, Some(Panel::NewTab));
        let focus = store.state.address_focus;
        store.open_native_panel(NativePanel::parse("newTab").unwrap());
        assert_eq!(store.state.address_focus, focus + 1);
    }

    #[test]
    fn unchanged_tabs_and_downloads_keep_their_objects_so_their_rows_skip_rendering() {
        let download = Download {
            id: "d".into(),
            name: "f.zip".into(),
            received: 1.0,
            total: 2.0,
            state: DownloadState::Progress,
            status: None,
            detail: None,
            url: None,
            path: None,
        };
        let mut store = BrowserStore::new("w");
        let mut first = with_tabs(1, vec![tab("1", "One"), tab("2", "Two")], None);
        first.downloads = vec![Arc::new(download.clone())];
        store.accept_snapshot(first, &prefs());
        let before = store.state.snapshot.clone().unwrap();
        let mut second = with_tabs(2, vec![tab("1", "One"), tab("2", "Two, loaded")], None);
        second.downloads = vec![Arc::new(download.clone())];
        store.accept_snapshot(second, &prefs());
        let after = store.state.snapshot.clone().unwrap();
        assert!(Arc::ptr_eq(&after.tabs[0], &before.tabs[0]));
        assert!(!Arc::ptr_eq(&after.tabs[1], &before.tabs[1]));
        assert_eq!(after.tabs[1].title, "Two, loaded");
        assert!(Arc::ptr_eq(&after.downloads[0], &before.downloads[0]));
        store.accept_snapshot(with_tabs(3, vec![tab("2", "Two, loaded"), tab("1", "One")], None), &prefs());
        let moved = store.state.snapshot.clone().unwrap();
        assert!(Arc::ptr_eq(&moved.tabs[0], &after.tabs[1]));
        assert!(moved.downloads.is_empty());
    }

    #[test]
    fn snapshot_merge_reuses_the_incoming_vector_even_when_tabs_move() {
        let old = with_tabs(1, vec![tab("a", "A"), tab("b", "B")], None);
        let fresh = with_tabs(2, vec![tab("c", "C"), tab("b", "B"), tab("a", "A")], None);
        let storage = fresh.tabs.as_ptr();
        let merged = share_unchanged(&old, fresh);
        assert_eq!(storage, merged.tabs.as_ptr());
        assert_eq!(merged.tabs[0].id, "c");
        assert!(Arc::ptr_eq(&old.tabs[0], &merged.tabs[2]));
        assert!(Arc::ptr_eq(&old.tabs[1], &merged.tabs[1]));
        let same = with_tabs(3, vec![tab("a", "A"), tab("b", "B")], None);
        let storage = same.tabs.as_ptr();
        assert_eq!(storage, share_unchanged(&old, same).tabs.as_ptr());
    }

    #[test]
    fn tab_edits_share_both_ends_and_preserve_changes_in_shifted_rows() {
        let old = with_tabs(1, vec![tab("a", "One"), tab("b", "Two"), tab("c", "Three")], Some("b"));
        let more = with_tabs(2, vec![tab("a", "One"), tab("x", "New"), tab("b", "Loaded"), tab("c", "Three")], Some("x"));
        let inserted = share_unchanged(&old, more);
        assert!(Arc::ptr_eq(&old.tabs[0], &inserted.tabs[0]));
        assert!(Arc::ptr_eq(&old.tabs[2], &inserted.tabs[3]));
        assert_eq!(inserted.tabs[2].title, "Loaded");
        let fewer = with_tabs(3, vec![tab("a", "Changed"), tab("b", "Loaded"), tab("c", "Three")], Some("a"));
        let removed = share_unchanged(&inserted, fewer);
        assert!(Arc::ptr_eq(&inserted.tabs[2], &removed.tabs[1]));
        assert!(Arc::ptr_eq(&inserted.tabs[3], &removed.tabs[2]));
        assert_eq!(removed.tabs[0].title, "Changed");
    }

    #[test]
    fn a_tab_becoming_shared_leaves_history_and_the_current_gesture() {
        let mut store = BrowserStore::new("w");
        for (i, active) in ["a", "b"].into_iter().enumerate() {
            let snapshot = with_tabs(i as u32 + 1, vec![tab("a", "One"), tab("b", "Two")], Some(active));
            store.accept_snapshot(snapshot, &prefs());
        }
        let state = &mut store.state;
        state.tab_cycle = TabCycle::begin(
            state.engine_snapshot.as_ref().unwrap(),
            &state.recent_tabs,
            true,
            crate::prefs::CtrlTabMode::Immediate,
        );
        let inserted = with_tabs(3, vec![tab("a", "One"), tab("x", "New"), tab("b", "Two")], Some("x"));
        store.accept_snapshot(inserted, &prefs());
        assert_eq!(store.state.recent_tabs, ["x", "b", "a"]);
        assert!(store.state.tab_cycle.is_some());
        let peer = Tab { shared_from: Some("other".into()), ..tab("b", "Two") };
        let shared = with_tabs(4, vec![tab("a", "One"), tab("x", "New"), peer], Some("a"));
        store.accept_snapshot(shared, &prefs());
        assert_eq!(store.state.recent_tabs, ["a", "x"]);
        assert!(store.state.tab_cycle.is_none());
    }

    #[test]
    fn tabs_keep_their_objects_when_only_freshly_parsed_nested_records_arrive() {
        let nested = |id: &str, percent: f64, playing: bool| Tab {
            audible: playing,
            zoom: Some(Zoom { percent, default: percent == 100.0 }),
            media: Some(TabMedia {
                playing,
                title: "Song".into(),
                artist: "Band".into(),
                can_next: true,
                can_previous: false,
                position: None,
            }),
            ..tab(id, id)
        };
        let mut store = BrowserStore::new("w");
        store.accept_snapshot(with_tabs(1, vec![nested("1", 100.0, false), nested("2", 100.0, true)], None), &prefs());
        let before = store.state.snapshot.clone().unwrap();
        store.accept_snapshot(with_tabs(2, vec![nested("1", 100.0, false), nested("2", 100.0, true)], None), &prefs());
        let same = store.state.snapshot.clone().unwrap();
        assert!(Arc::ptr_eq(&same.tabs[0], &before.tabs[0]));
        assert!(Arc::ptr_eq(&same.tabs[1], &before.tabs[1]));
        store.accept_snapshot(with_tabs(3, vec![nested("1", 125.0, false), nested("2", 100.0, false)], None), &prefs());
        let changed = store.state.snapshot.clone().unwrap();
        assert!(!Arc::ptr_eq(&changed.tabs[0], &same.tabs[0]));
        assert_eq!(changed.tabs[0].zoom, Some(Zoom { percent: 125.0, default: false }));
        assert!(!Arc::ptr_eq(&changed.tabs[1], &same.tabs[1]));
        let no_media = Tab { media: None, ..nested("2", 100.0, false) };
        store.accept_snapshot(with_tabs(4, vec![nested("1", 125.0, false), no_media], None), &prefs());
        let removed = store.state.snapshot.clone().unwrap();
        assert!(Arc::ptr_eq(&removed.tabs[0], &changed.tabs[0]));
        assert!(removed.tabs[1].media.is_none());
    }

    #[test]
    fn a_pinned_tab_remembers_the_page_it_was_pinned_on_until_it_is_unpinned_or_closes() {
        let pinned = |id: &str, url: &str, pinned: bool| Tab {
            id: id.into(),
            title: url.into(),
            url: url.into(),
            pinned,
            ..Tab::default()
        };
        let mut store = BrowserStore::new("w");
        store.accept_snapshot(
            with_tabs(1, vec![pinned("1", "merlin://newtab", true), pinned("2", "https://b.test/", false)], None),
            &prefs(),
        );
        assert!(store.state.pinned_homes.is_empty());
        store.accept_snapshot(
            with_tabs(2, vec![pinned("1", "https://a.test/", true), pinned("2", "https://b.test/", true)], None),
            &prefs(),
        );
        let homes = store.state.pinned_homes.clone();
        assert_eq!(homes["1"].url, "https://a.test/");
        assert_eq!(homes["2"].url, "https://b.test/");
        store.accept_snapshot(
            with_tabs(3, vec![pinned("1", "https://a.test/elsewhere", true), pinned("2", "https://b.test/", true)], None),
            &prefs(),
        );
        assert_eq!(store.state.pinned_homes, homes);
        assert!(away_from_home(&store.state.snapshot.as_ref().unwrap().tabs[0], homes.get("1")));
        assert!(!away_from_home(&pinned("2", "https://b.test/#top", true), homes.get("2")));
        store.accept_snapshot(with_tabs(4, vec![pinned("1", "https://a.test/elsewhere", false)], None), &prefs());
        assert!(store.state.pinned_homes.is_empty());
    }

    fn card(tab: &str) -> HoverCard {
        HoverCard { tab_id: tab.into(), anchor: Rect::new(0.0, 0.0, 10.0, 10.0), side: CardSide::Right }
    }

    #[test]
    fn a_hover_card_goes_with_its_tab_and_a_peek_with_the_tabs_shown_again() {
        let mut store = BrowserStore::new("w");
        let hidden = |revision: u32, tabs: Vec<Tab>, hidden: bool| {
            let mut s = with_tabs(revision, tabs, None);
            s.modal.sidebar_hidden = Some(hidden);
            s
        };
        store.accept_snapshot(hidden(1, vec![tab("1", "A")], true), &prefs());
        store.state.hover_card = Some(card("1"));
        store.state.peeking = true;
        store.accept_snapshot(hidden(2, vec![tab("1", "A")], true), &prefs());
        assert!(store.state.hover_card.is_some());
        assert!(store.state.peeking);
        store.accept_snapshot(hidden(3, vec![], false), &prefs());
        assert!(store.state.hover_card.is_none());
        assert!(!store.state.peeking);
    }

    #[test]
    fn a_hover_card_goes_when_the_keyboard_moves_on() {
        let mut store = BrowserStore::new("w");
        let tabs =
            |ids: &[&str]| ids.iter().map(|id| Tab { url: format!("https://{id}.test/"), ..tab(id, id) }).collect::<Vec<_>>();
        store.accept_snapshot(with_tabs(1, tabs(&["a", "b"]), Some("b")), &prefs());
        store.state.hover_card = Some(card("a"));
        store.accept_snapshot(with_tabs(2, tabs(&["a", "b", "c"]), Some("c")), &prefs());
        assert!(store.state.hover_card.is_none(), "Command-T");
        store.state.hover_card = Some(card("a"));
        store.accept_snapshot(with_tabs(3, tabs(&["a", "b", "c"]), Some("b")), &prefs());
        assert!(store.state.hover_card.is_none(), "switching tabs");
        store.state.hover_card = Some(card("a"));
        let mut find = with_tabs(4, tabs(&["a", "b", "c"]), Some("b"));
        find.find = Some(FindState {
            visible: true,
            text: String::new(),
            matches: 0.0,
            ordinal: 0.0,
            focus: 0.0,
            hops: 0.0,
            place: None,
        });
        store.accept_snapshot(find, &prefs());
        assert!(store.state.hover_card.is_none(), "the find bar");
    }

    #[test]
    fn history_and_live_tabs_do_not_evict_each_other() {
        let mut store = BrowserStore::new("w");
        store.remember_favicon("page:missing", "");
        for i in 0..=FAVICON_LIMIT {
            store.remember_favicon(&i.to_string(), "data:image/png;base64,aWNvbg==");
        }
        assert!(store.state.favicons["page:missing"].data.is_none());
        for i in 0..FAVICON_LIMIT {
            store.remember_favicon(&format!("page:{i}"), "");
        }
        assert!(!store.state.favicons.contains_key("page:missing"));
        assert_eq!(store.state.favicons["1"].data.as_ref().unwrap().bytes(), b"icon");
        assert_eq!(store.state.favicons.len(), 2 * FAVICON_LIMIT);
    }

    #[test]
    fn icons_share_bytes_and_ignore_late_replacements() {
        let mut store = BrowserStore::new("w");
        let old = Arc::new(IconData::from_url("data:image/png;base64,QQ==").unwrap());
        store.finish_tab_icon("a".into(), || CachedIcon { data: Some(old.clone()), tone: Some(IconTone::Dark) });
        store.remember_favicon("a", "data:image/png;base64,QQ");
        assert!(Arc::ptr_eq(&old, store.state.favicons["a"].data.as_ref().unwrap()));
        assert_eq!(store.state.favicons["a"].tone, Some(IconTone::Dark));
        store.remember_favicon("a", "data:image/png;base64,Qg==");
        store.finish_tab_icon("a".into(), || panic!("installing a superseded icon"));
        assert_eq!(store.state.favicons["a"].tone, None);
        let new = store.state.favicons["a"].data.clone().unwrap();
        assert_eq!(store.state.favicon_order.len(), 1);
        for i in 0..FAVICON_LIMIT {
            store.remember_favicon(&i.to_string(), "");
        }
        assert!(!store.state.favicons.contains_key("a"));
        assert_eq!(new.bytes(), b"B");
    }

    #[test]
    fn the_favicon_cache_forgets_its_oldest_icon() {
        let mut store = BrowserStore::new("w");
        for i in 0..=FAVICON_LIMIT {
            store.remember_favicon(&i.to_string(), "data:image/png;base64,AA==");
        }
        assert_eq!(store.state.favicons.len(), FAVICON_LIMIT);
        assert!(!store.state.favicons.contains_key("0"));
    }
}

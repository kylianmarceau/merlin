//! Browser-owned state, as Chromium sends it (`protocol.ts`, `Snapshot` and
//! the types it holds). IDs are opaque and scoped to a native session.
//!
//! Fields documented "absent from older engines" are optional here too.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::vocabulary::{AccessKind, AppearanceAccent, AppearanceMode, GroupColor, Protection, Security, TabCapture};

/// `Tab`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tab {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toolbar_hidden: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_from: Option<String>,
    pub id: String,
    pub title: String,
    pub url: String,
    pub loading: bool,
    pub pinned: bool,
    /// The address as the field shows it while not editing, formatted by
    /// Chromium as its omnibox does. Show this, never a reading of `url`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_url: Option<String>,
    /// The leading part of `display_url` that names the site.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub security: Option<Security>,
    pub audible: bool,
    /// Its page is using the camera or the microphone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capture: Option<TabCapture>,
    /// The words of the link it was opened from, behind the page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_text: Option<String>,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muted: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<TabMedia>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<Zoom>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bookmarked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discarded: Option<bool>,
    /// An unopened workspace or imported page. Absent from older engines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deferred_load: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_awake: Option<bool>,
    /// Changes when the page's icon does; empty when it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favicon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crashed: Option<bool>,
    /// The shell shows its start page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<bool>,
    /// The site's colour, "#RRGGBB".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The colour of most of the page's top edge, "#RRGGBB".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub space: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<String>,
    /// Never sent by Chromium: the shell shows the tab in WebKit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<TabEngine>,
    /// Never sent by Chromium: the name the user gave the tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Never sent by Chromium: the SF Symbol chosen for the tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_in_web_kit: Option<RestoreInWebKit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_initiated: Option<bool>,
    /// How many addresses the person has opened in a tab while WebKit shows in
    /// it: one more each time, even for the page Chromium is already on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<u32>,
    /// A link is open in Peek over the page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peek: Option<bool>,
    /// How many parts of the page's site the person hid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<u32>,
    /// How they made its site look, when they did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<SiteLook>,
}

/// `Tab.look`: how a person made a site look. Only what differs from the
/// site's own is sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteLook {
    /// Shown as the site is, with the rest kept for later.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dark: bool,
    /// "#RRGGBB" over the page, or empty for its own colours.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub colour: String,
    /// How much of the colour, in percent.
    #[serde(default = "SiteLook::usual_amount", skip_serializing_if = "SiteLook::is_usual_amount")]
    pub amount: u32,
    /// "system", "rounded", "serif", "mono" or a font's name; empty for its own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub font: String,
    /// The size of its text, in percent of its own.
    #[serde(default = "SiteLook::usual_size", skip_serializing_if = "SiteLook::is_usual_size")]
    pub size: u32,
}

impl SiteLook {
    fn usual_amount() -> u32 {
        60
    }
    fn is_usual_amount(amount: &u32) -> bool {
        *amount == Self::usual_amount()
    }
    fn usual_size() -> u32 {
        100
    }
    fn is_usual_size(size: &u32) -> bool {
        *size == Self::usual_size()
    }
}

impl Default for SiteLook {
    fn default() -> Self {
        Self {
            off: false,
            dark: false,
            colour: String::new(),
            amount: Self::usual_amount(),
            font: String::new(),
            size: Self::usual_size(),
        }
    }
}

/// `Tab.engine`: only WebKit is named.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TabEngine {
    Webkit,
}

/// `Tab.zoom`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zoom {
    pub percent: f64,
    pub default: bool,
}

/// `Tab.restoreInWebKit`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RestoreInWebKit {
    pub url: String,
    pub title: String,
}

/// `TabMedia`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabMedia {
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub can_next: bool,
    pub can_previous: bool,
    /// Absent when the page doesn't say, for a live stream, and from older
    /// engines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<MediaPosition>,
}

/// Where a track was at one moment. It goes on from there by itself, so this
/// changes only when the page moves, pauses or resumes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaPosition {
    /// Seconds into it, and when that was, in milliseconds since 1970.
    pub at: f64,
    pub since: f64,
    /// Seconds from its start to its end.
    pub length: f64,
    /// Seconds it goes on in one.
    pub rate: f64,
    /// It can be wound.
    pub winds: bool,
}

/// `Download.state`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadState {
    Progress,
    Complete,
    Cancelled,
    Interrupted,
}

/// `Download`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Download {
    pub id: String,
    pub name: String,
    pub received: f64,
    pub total: f64,
    pub state: DownloadState,
    /// progress, paused, done, failed, cancelled, removed or dangerous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// `TabGroup`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TabGroup {
    pub id: String,
    pub title: String,
    pub color: GroupColor,
    pub collapsed: bool,
}

/// `Peek`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Peek {
    /// The tab it belongs to.
    #[serde(default)]
    pub tab: i64,
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub can_go_back: bool,
}

/// `Split.layout`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SplitLayout {
    SideBySide,
    Stacked,
}

/// `Split`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Split {
    pub tabs: Vec<String>,
    pub layout: SplitLayout,
    pub ratio: f64,
}

/// `Prompt.kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PromptKind {
    Permission,
    Confirm,
    Alert,
    BeforeUnload,
    SignIn,
}

/// `PromptAnchor`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PromptAnchor {
    Site,
    Page,
    Window,
}

/// A prompt action's emphasis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Emphasis {
    Normal,
    Primary,
    Danger,
}

/// One of a prompt's buttons.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PromptAction {
    pub id: String,
    pub label: String,
    pub emphasis: Emphasis,
}

/// `Prompt.input`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptInput {
    pub label: String,
    pub default_value: String,
}

/// `Prompt.secret`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PromptSecret {
    pub label: String,
}

/// `Prompt`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prompt {
    pub id: String,
    pub origin: String,
    pub title: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_suppress: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<PromptInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<PromptSecret>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<bool>,
    pub kind: PromptKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<PromptAnchor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub security: Option<Security>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protection: Option<Protection>,
    /// What the person hid on the site the panel is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<Vec<HiddenBlock>>,
    pub actions: Vec<PromptAction>,
}

/// A part of a site the person hid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiddenBlock {
    pub site: String,
    pub selector: String,
    pub label: String,
}

/// An extension kept in the toolbar, as it is on the active tab.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinnedExtension {
    pub id: String,
    pub name: String,
    /// What its button does here; may be its name.
    pub title: String,
    /// Changes when its picture does (`extensions.icon`).
    pub icon: String,
    /// It has something to do on this page.
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge: Option<String>,
    /// "#RRGGBB".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge_color: Option<String>,
}

/// `modal.hide`: hiding parts of the page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HideMode {
    /// Letters are over the page and the next click hides a part of it.
    pub on: bool,
    /// What was hidden last and can be brought back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<LastHidden>,
}

/// `HideMode.last`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastHidden {
    /// Grows with each one hidden.
    pub serial: i64,
    pub label: String,
    pub site: String,
    /// Finds it on the site's pages, as `HiddenBlock`'s does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selector: Option<String>,
}

/// `ExtensionPopup`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionPopup {
    pub extension_id: String,
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub ready: bool,
}

/// `Suggestion.kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SuggestionKind {
    Search,
    Url,
    Tab,
}

/// `Suggestion`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Suggestion {
    pub kind: SuggestionKind,
    pub title: String,
    pub detail: String,
    pub url: String,
    pub completion: String,
    pub default: bool,
}

/// `Favicon`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Favicon {
    pub key: String,
    pub url: String,
}

/// `Appearance`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Appearance {
    pub mode: AppearanceMode,
    pub accent: AppearanceAccent,
    pub reduce_motion: bool,
}

/// A command menu row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PaletteRow {
    pub title: String,
    pub detail: String,
    pub keys: String,
    pub indent: f64,
    pub active: bool,
}

/// `CommandPalette`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommandPalette {
    pub visible: bool,
    pub prompt: String,
    pub placeholder: String,
    pub text: String,
    pub selected: f64,
    pub error: String,
    pub status: String,
    pub rows: Vec<PaletteRow>,
}

/// `Hint`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hint {
    pub label: String,
    pub x: f64,
    pub y: f64,
}

/// `WhichKey`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WhichKey {
    pub keys: String,
    pub description: String,
}

/// `TabSwitcher`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TabSwitcher {
    pub tabs: Vec<String>,
    pub selected: f64,
    pub recent: bool,
}

/// `FindState`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FindState {
    pub visible: bool,
    pub text: String,
    pub matches: f64,
    pub ordinal: f64,
    pub focus: f64,
    /// How often the page was sent to a match.
    #[serde(default)]
    pub hops: f64,
    /// Where that match will be once the page has stopped, in points from
    /// the top left of the page's view. Absent while it isn't known, and
    /// after someone scrolls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
}

/// A part of a page's view, in points from its top left.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// `Snapshot.kind`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowKind {
    #[default]
    Normal,
    Popup,
}

/// `Snapshot.modal.tabLayout`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TabLayout {
    #[default]
    Sidebar,
    Top,
}

/// `Snapshot.modal`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Modal {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modal_browsing: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browserctl: Option<bool>,
    pub mode: String,
    pub pending: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_is_error: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidebar_hidden: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab_layout: Option<TabLayout>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub which_key: Option<Vec<WhichKey>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palette: Option<CommandPalette>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hints: Option<Vec<Hint>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint_prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide: Option<HideMode>,
}

/// One contiguous insertion or removal. The new count determines the
/// direction. The index and IDs describe the longer of the two strips.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TabSplice {
    pub index: usize,
    pub id: String,
    /// Omitted for a single edit and by engines without range support.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub following: Vec<String>,
}

/// A sparse snapshot has the complete window state but only changed tab
/// rows, in the same order as `indices`. The base revision is the previous
/// delivery, since several engine revisions can coalesce in a frame. Row
/// indices always describe the final order, after the optional splice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabUpdate {
    pub base_revision: f64,
    pub count: usize,
    pub indices: Vec<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub splice: Option<TabSplice>,
}

/// `Snapshot`: a window's whole state.
///
/// Tabs and downloads are `Arc`s so the store can keep unchanged ones as the
/// same objects between snapshots, and a page load re-renders one row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub session: String,
    pub window_id: String,
    pub revision: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab_update: Option<TabUpdate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bookmark_revision: Option<u64>,
    pub private: bool,
    #[serde(default)]
    pub onboarding: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private_data: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<WindowKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toolbar_hidden: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension_popup: Option<ExtensionPopup>,
    /// The extensions in the toolbar. Absent from older engines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Vec<PinnedExtension>>,
    pub tabs: Vec<Arc<Tab>>,
    pub active_tab_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groups: Option<Vec<TabGroup>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peek: Option<Peek>,
    pub downloads: Vec<Arc<Download>>,
    pub prompt: Option<Prompt>,
    pub appearance: Appearance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub find: Option<FindState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<Split>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub switcher: Option<TabSwitcher>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fullscreen: Option<bool>,
    /// What the page has taken of the Mac, while it has any of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<Access>,
    pub modal: Modal,
}

/// A page has the whole screen, the pointer or the keyboard, or an extension
/// has the screen: the person is told who, and how to get out of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Access {
    pub kind: AccessKind,
    /// The site as Chromium writes it where it matters who asks. Empty for
    /// an extension and for a page that has no address of its own.
    #[serde(default)]
    pub site: String,
    /// A download has started meanwhile.
    #[serde(default)]
    pub download: bool,
    /// How often it was to be told: it is told again each time this goes up.
    pub times: f64,
}

impl Snapshot {
    /// The active tab, if there is one.
    pub fn active_tab(&self) -> Option<&Arc<Tab>> {
        let id = self.active_tab_id.as_deref()?;
        self.tabs.iter().find(|tab| tab.id == id)
    }

    /// The split view, if the window shows one.
    pub fn split(&self) -> Option<&Split> {
        self.split.as_ref()
    }

    /// The peeked page, if one floats over the window.
    pub fn peek(&self) -> Option<&Peek> {
        self.peek.as_ref()
    }

    /// The open extension popup.
    pub fn extension_popup(&self) -> Option<&ExtensionPopup> {
        self.extension_popup.as_ref()
    }

    /// Ctrl-Tab's switcher, while Control is held.
    pub fn switcher(&self) -> Option<&TabSwitcher> {
        self.switcher.as_ref()
    }

    /// Whether a page opened this window as a pop-up.
    pub fn is_popup(&self) -> bool {
        self.kind == Some(WindowKind::Popup)
    }
}

/// `NavigationHistory`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavigationHistory {
    pub current: f64,
    pub entries: Vec<NavigationEntry>,
}

/// One entry of `NavigationHistory`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavigationEntry {
    pub index: f64,
    pub title: String,
    pub url: String,
}

/// `ExtensionInfo`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub enabled: bool,
    pub can_toggle: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_action: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_title: Option<String>,
    /// Its button is in the toolbar.
    #[serde(default)]
    pub pinned: bool,
    /// Its picture's key (`extensions.icon`).
    #[serde(default)]
    pub icon: String,
}

/// `Adblock`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Adblock {
    pub available: bool,
    pub enabled: bool,
    pub automatic: bool,
    pub private: bool,
    pub status: String,
    pub update_status: String,
    pub last_update: f64,
    pub groups: Vec<String>,
    pub exceptions: Vec<String>,
    /// The person's own rules, as typed.
    #[serde(default)]
    pub rules: Vec<String>,
    /// The lists they added by address.
    #[serde(default)]
    pub own_lists: Vec<OwnList>,
    /// What they hid, on every site.
    #[serde(default)]
    pub hidden: Vec<HiddenBlock>,
}

/// A filter list added by address.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnList {
    pub url: String,
    pub title: String,
    pub rules: f64,
    /// Seconds since the Unix epoch.
    pub updated: f64,
    /// Why it couldn't be brought up to date; its last copy still works.
    pub error: String,
}

/// One key binding, as Settings lists them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub keys: String,
    pub command: String,
    pub desc: String,
}

/// A search engine choice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchEngine {
    pub id: String,
    pub name: String,
}

/// About Merlin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct About {
    pub version: String,
    pub os: String,
}

/// `Preferences`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    pub theme: f64,
    /// "side" or "top".
    pub tabs: String,
    /// "recent" or "order".
    pub ctrl_tab: String,
    pub bindings: Vec<Binding>,
    pub hint_chars: String,
    pub engines: Vec<SearchEngine>,
    pub engine: String,
    pub engine_managed: bool,
    /// "last" or "start".
    pub startup: String,
    pub zoom: f64,
    pub zoom_choices: Vec<f64>,
    pub download_dir: String,
    pub ask_where: bool,
    pub memory_saver: bool,
    pub energy_saver: bool,
    pub save_passwords: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_pip: Option<bool>,
    pub extensions: Vec<ExtensionInfo>,
    pub adblock: Adblock,
    pub about: About,
}

/// `ConfigFile`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConfigFile {
    pub found: bool,
    pub text: String,
    pub error: String,
    pub path: String,
    pub revision: String,
}

/// `ConfigSave`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConfigSave {
    pub error: String,
    pub revision: String,
}

/// `Workspace`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Workspace {
    pub name: String,
    pub modified: f64,
}

/// `HistoryItem`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HistoryItem {
    pub url: String,
    pub title: String,
    pub domain: String,
    pub time: f64,
}

/// `HistoryPage`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HistoryPage {
    pub items: Vec<HistoryItem>,
    pub done: bool,
}

/// A day of the history: when it starts, in milliseconds since the Unix
/// epoch, and how many pages were visited on it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HistoryDay {
    pub start: f64,
    pub visits: u32,
}

/// `BookmarkItem`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BookmarkItem {
    pub id: String,
    pub title: String,
    pub folder: bool,
    pub editable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#where: Option<String>,
}

/// A folder in a bookmark view's path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BookmarkCrumb {
    pub id: String,
    pub title: String,
}

/// `BookmarkView`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookmarkView {
    pub path: Vec<BookmarkCrumb>,
    pub items: Vec<BookmarkItem>,
    pub folder_id: String,
}

/// Saved spaces by name, as `spaces.activate` sends them.
pub type SavedSpaces = BTreeMap<String, String>;

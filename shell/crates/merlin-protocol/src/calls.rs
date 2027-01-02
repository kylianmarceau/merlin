//! What the shell asks Chromium (`protocol.ts`, `Calls` and `Requests`).
//!
//! A [`Call`] is answered at once, in the call's own reply. A [`Request`] is
//! acknowledged at once and answered later by a `reply` event carrying its
//! request ID (see [`crate::client`]).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::types::{Appearance, HiddenBlock, SiteLook};
use crate::vocabulary::{
    BooleanOption, ClearDataType, DownloadAction, GroupColor, MediaAction, PaletteKey, PreferenceKey, ShellReport, SplitSide,
    StringOption,
};

/// `tabs.setEngineOverlay`'s overlay: the tab shown in WebKit instead.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineOverlay {
    /// Always `"webkit"`.
    pub engine: String,
    pub url: String,
    pub title: String,
}

impl EngineOverlay {
    /// The tab shows `url` in WebKit.
    pub fn webkit(url: impl Into<String>, title: impl Into<String>) -> Self {
        Self { engine: "webkit".into(), url: url.into(), title: title.into() }
    }
}

/// `Calls`: answered in the call's own reply.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "method", content = "args", rename_all_fields = "camelCase")]
pub enum Call {
    #[serde(rename = "window.snapshot")]
    WindowSnapshot { tab_updates: bool, tab_splices: bool, tab_ranges: bool },
    #[serde(rename = "setup.finish")]
    SetupFinish {},
    #[serde(rename = "find.query")]
    FindQuery { tab_id: String, text: String, forward: bool },
    #[serde(rename = "find.close")]
    FindClose {},
    #[serde(rename = "find.focus")]
    FindFocus { tab_id: String, focused: bool },
    /// Gives the keyboard back to the active page.
    #[serde(rename = "page.focus")]
    PageFocus {},
    #[serde(rename = "tabs.create")]
    TabsCreate {
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        opener: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        peek: Option<bool>,
        /// The tab in front stays there.
        #[serde(skip_serializing_if = "Option::is_none")]
        background: Option<bool>,
    },
    #[serde(rename = "tabs.activate")]
    TabsActivate { tab_id: String },
    #[serde(rename = "tabs.close")]
    TabsClose { tab_id: String },
    #[serde(rename = "tabs.sleep")]
    TabsSleep { tab_id: String },
    #[serde(rename = "tabs.keepAwake")]
    TabsKeepAwake { tab_id: String, awake: bool },
    /// Turns the camera and the microphone off for the tab's page.
    #[serde(rename = "tabs.endCapture")]
    TabsEndCapture { tab_id: String },
    #[serde(rename = "tabs.pin")]
    TabsPin { tab_id: String, pinned: bool },
    /// Without `bookmarked`, toggles.
    #[serde(rename = "tabs.bookmark")]
    TabsBookmark {
        tab_id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        bookmarked: Option<bool>,
    },
    #[serde(rename = "tabs.mute")]
    TabsMute { tab_id: String, muted: bool },
    #[serde(rename = "tabs.media")]
    TabsMedia { tab_id: String, action: MediaAction },
    /// What the tab plays goes to so many seconds in.
    #[serde(rename = "tabs.seek")]
    TabsSeek { tab_id: String, seconds: f64 },
    /// Moves the tab before `before_id` (`None`: the end).
    #[serde(rename = "tabs.move")]
    TabsMove { tab_id: String, before_id: Option<String> },
    /// Adds the tab to a group, or to a new one when `group_id` is `None`.
    #[serde(rename = "tabs.group")]
    TabsGroup {
        tab_id: String,
        group_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
    #[serde(rename = "tabs.ungroup")]
    TabsUngroup { tab_id: String },
    #[serde(rename = "groups.update")]
    GroupsUpdate {
        group_id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        color: Option<GroupColor>,
        #[serde(skip_serializing_if = "Option::is_none")]
        collapsed: Option<bool>,
    },
    #[serde(rename = "groups.ungroup")]
    GroupsUngroup { group_id: String },
    #[serde(rename = "groups.close")]
    GroupsClose { group_id: String },
    #[serde(rename = "peek.close")]
    PeekClose {},
    #[serde(rename = "peek.promote")]
    PeekPromote {},
    #[serde(rename = "tabs.split")]
    TabsSplit {
        tab_id: String,
        side: SplitSide,
        #[serde(skip_serializing_if = "Option::is_none")]
        beside: Option<String>,
    },
    #[serde(rename = "tabs.unsplit")]
    TabsUnsplit { tab_id: String },
    /// The first page of the tab's split view has this share of the room.
    #[serde(rename = "tabs.setSplitRatio")]
    TabsSetSplitRatio { tab_id: String, ratio: f64 },
    #[serde(rename = "tabs.detach")]
    TabsDetach { tab_id: String },
    /// The window has said what its page has taken (`Snapshot.access`), the
    /// time numbered `times`.
    #[serde(rename = "access.seen")]
    AccessSeen { times: f64 },
    /// The page gives back the screen, the pointer and the keyboard.
    #[serde(rename = "access.leave")]
    AccessLeave {},
    #[serde(rename = "navigation.open")]
    NavigationOpen { tab_id: String, text: String },
    #[serde(rename = "navigation.back")]
    NavigationBack { tab_id: String },
    #[serde(rename = "navigation.forward")]
    NavigationForward { tab_id: String },
    #[serde(rename = "navigation.reload")]
    NavigationReload { tab_id: String },
    #[serde(rename = "navigation.stop")]
    NavigationStop { tab_id: String },
    /// The tab's back and forward list.
    #[serde(rename = "navigation.history")]
    NavigationHistory { tab_id: String },
    #[serde(rename = "navigation.go")]
    NavigationGo { tab_id: String, index: i64 },
    #[serde(rename = "downloads.open")]
    DownloadsOpen { download_id: String },
    #[serde(rename = "downloads.cancel")]
    DownloadsCancel { download_id: String },
    #[serde(rename = "downloads.act")]
    DownloadsAct { download_id: String, action: DownloadAction },
    #[serde(rename = "downloads.retryWebKit")]
    DownloadsRetryWebKit { tab_id: String, url: String },
    #[serde(rename = "downloads.openFolder")]
    DownloadsOpenFolder {},
    #[serde(rename = "permissions.answer")]
    PermissionsAnswer {
        prompt_id: String,
        action_id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        secret: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        suppress: Option<bool>,
    },
    #[serde(rename = "prompts.update")]
    PromptsUpdate { prompt_id: String, text: String },
    #[serde(rename = "appearance.set")]
    AppearanceSet(Appearance),
    #[serde(rename = "modal.canStartControlT")]
    ModalCanStartControlT {},
    #[serde(rename = "modal.command")]
    ModalCommand { text: String },
    #[serde(rename = "modal.palette.text")]
    ModalPaletteText { text: String },
    #[serde(rename = "modal.palette.key")]
    ModalPaletteKey { key: PaletteKey },
    #[serde(rename = "modal.palette.select")]
    ModalPaletteSelect { index: i64, revision: f64 },
    #[serde(rename = "favicons.get")]
    FaviconsGet { tab_id: String },
    /// The tab's last thumbnail as a JPEG data URL.
    #[serde(rename = "tabs.thumbnail")]
    TabsThumbnail { tab_id: String },
    #[serde(rename = "switcher.choose")]
    SwitcherChoose { index: i64 },
    #[serde(rename = "switcher.cancel")]
    SwitcherCancel {},
    #[serde(rename = "omnibox.query")]
    OmniboxQuery { query_id: String, text: String, prevent_inline: bool },
    #[serde(rename = "omnibox.stop")]
    OmniboxStop {},
    /// Opens row `index` of query `query_id`'s results, only if it is still `url`.
    /// `again` opens a page that is open in a tab once more.
    #[serde(rename = "omnibox.open")]
    OmniboxOpen {
        query_id: String,
        index: i64,
        url: String,
        new_tab: bool,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        again: bool,
    },
    #[serde(rename = "omnibox.enter")]
    OmniboxEnter {
        #[serde(skip_serializing_if = "Option::is_none")]
        query_id: Option<String>,
        text: String,
        new_tab: bool,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        again: bool,
    },
    #[serde(rename = "extensions.closePopup")]
    ExtensionsClosePopup {},
    #[serde(rename = "site.info")]
    SiteInfo {},
    /// The shell shows the tab in WebKit, or (`None`) Chromium's page again.
    #[serde(rename = "tabs.setEngineOverlay")]
    TabsSetEngineOverlay { tab_id: String, overlay: Option<EngineOverlay> },
    /// Puts the tab in a space, or with `""` in none.
    #[serde(rename = "tabs.setSpace")]
    TabsSetSpace { tab_id: String, space: String },
    #[serde(rename = "spaces.activate")]
    SpacesActivate { space_id: String, saved: String, saved_spaces: BTreeMap<String, String> },
    /// The window showed its first snapshot, or its interface failed.
    #[serde(rename = "shell.report")]
    ShellReport {
        state: ShellReport,
        #[serde(skip_serializing_if = "Option::is_none")]
        message: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        stack: Option<String>,
    },
    /// "Reload Interface": Chromium gives the window a new root.
    #[serde(rename = "shell.reloadWindow")]
    ShellReloadWindow {},
}

/// `settings.setOption`'s argument.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum OptionValue {
    Boolean { name: BooleanOption, value: bool },
    String { name: StringOption, value: String },
}

/// `Requests`: acknowledged at once, answered by a `reply` event.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "method", content = "args", rename_all_fields = "camelCase")]
pub enum Request {
    #[serde(rename = "settings.get")]
    SettingsGet {},
    #[serde(rename = "settings.set")]
    SettingsSet { key: PreferenceKey, value: serde_json::Value },
    #[serde(rename = "settings.chooseDownloadDir")]
    SettingsChooseDownloadDir {},
    #[serde(rename = "settings.config")]
    SettingsConfig {},
    /// Saves the whole file, only if it is still at `revision`.
    #[serde(rename = "settings.saveConfig")]
    SettingsSaveConfig { text: String, revision: String },
    /// Writes one `[options]` value; the reply is an error, empty when it saved.
    #[serde(rename = "settings.setOption")]
    SettingsSetOption(OptionValue),
    #[serde(rename = "settings.workspaces")]
    SettingsWorkspaces {},
    #[serde(rename = "settings.deleteWorkspace")]
    SettingsDeleteWorkspace { name: String },
    #[serde(rename = "settings.openPage")]
    SettingsOpenPage { key: String },
    #[serde(rename = "history.search")]
    HistorySearch {
        text: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        before: Option<f64>,
        /// Everything back to this moment, rather than a page of it.
        #[serde(skip_serializing_if = "Option::is_none")]
        until: Option<f64>,
    },
    /// How many pages were visited on each day there is history for.
    #[serde(rename = "history.days")]
    HistoryDays {},
    #[serde(rename = "history.remove")]
    HistoryRemove { urls: Vec<String> },
    #[serde(rename = "bookmarks.folder")]
    BookmarksFolder {
        #[serde(skip_serializing_if = "Option::is_none")]
        folder_id: Option<String>,
    },
    #[serde(rename = "bookmarks.search")]
    BookmarksSearch { text: String },
    #[serde(rename = "bookmarks.edit")]
    BookmarksEdit {
        id: String,
        title: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
    },
    #[serde(rename = "bookmarks.remove")]
    BookmarksRemove { id: String },
    /// Writes every bookmark to `path` as a bookmarks.html file.
    #[serde(rename = "bookmarks.export")]
    BookmarksExport { path: String },
    #[serde(rename = "bookmarks.createFolder")]
    BookmarksCreateFolder { parent_id: String, title: String },
    #[serde(rename = "bookmarks.move")]
    BookmarksMove { id: String, parent_id: String, index: i64 },
    /// A page's icon from the history as a PNG data URL.
    #[serde(rename = "favicons.page")]
    FaviconsPage { url: String },
    #[serde(rename = "extensions.list")]
    ExtensionsList {},
    #[serde(rename = "extensions.setEnabled")]
    ExtensionsSetEnabled { id: String, enabled: bool },
    #[serde(rename = "extensions.run")]
    ExtensionsRun { id: String },
    #[serde(rename = "extensions.manage")]
    ExtensionsManage {
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<String>,
    },
    /// The extension's picture on the active tab.
    #[serde(rename = "extensions.icon")]
    ExtensionsIcon { id: String },
    /// Keeps its button in the toolbar, or takes it out.
    #[serde(rename = "extensions.pin")]
    ExtensionsPin { id: String, pinned: bool },
    #[serde(rename = "extensions.move")]
    ExtensionsMove { id: String, index: usize },
    /// Why a blocking rule can't work; empty when it can.
    #[serde(rename = "adblock.checkRule")]
    AdblockCheckRule { rule: String },
    #[serde(rename = "adblock.setRules")]
    AdblockSetRules { rules: Vec<String> },
    /// Shows a hidden part of a site again.
    #[serde(rename = "adblock.putBack")]
    AdblockPutBack { site: String, selector: String },
    /// Downloads and adds a filter list.
    #[serde(rename = "adblock.addList")]
    AdblockAddList { url: String },
    #[serde(rename = "adblock.removeList")]
    AdblockRemoveList { url: String },
    /// Gives a site a look. `hidden` also replaces what is hidden there.
    #[serde(rename = "sites.setLook")]
    SitesSetLook {
        site: String,
        look: SiteLook,
        #[serde(skip_serializing_if = "Option::is_none")]
        hidden: Option<Vec<HiddenBlock>>,
    },
    /// Shows a site as it is until sent without one.
    #[serde(rename = "sites.compare")]
    SitesCompare {
        #[serde(skip_serializing_if = "Option::is_none")]
        site: Option<String>,
    },
    /// Runs a script of Merlin's own beside a page's, and answers with what
    /// it returned.
    #[serde(rename = "pages.run")]
    PagesRun { tab_id: String, script: String },
    /// Moves a compact window's page into a tab.
    #[serde(rename = "windows.openAsTab")]
    WindowsOpenAsTab {},
    #[serde(rename = "downloads.list")]
    DownloadsList {},
    /// The Library pages by stable ID. Clear still requests all IDs.
    #[serde(rename = "downloads.list")]
    DownloadsPage {
        page_size: usize,
        #[serde(skip_serializing_if = "Option::is_none")]
        after_id: Option<String>,
        query: String,
    },
    /// Clears Chromium's and WebKit's data together. `since`: seconds since
    /// the Unix epoch (0: all time). `site` limits it to one host.
    #[serde(rename = "privacy.clearData")]
    PrivacyClearData {
        since: f64,
        types: Vec<ClearDataType>,
        #[serde(skip_serializing_if = "Option::is_none")]
        site: Option<String>,
    },
    /// New data for a space; the result is its ID.
    #[serde(rename = "spaces.newData")]
    SpacesNewData { name: String },
    #[serde(rename = "spaces.showData")]
    SpacesShowData { space_id: String, data: String },
    #[serde(rename = "spaces.moveTabToData")]
    SpacesMoveTabToData { tab_id: String, space_id: String, data: String },
    #[serde(rename = "spaces.deleteData")]
    SpacesDeleteData { data: String },
}

/// The method name and the JSON object of a tagged call or request.
fn split(tagged: impl Serialize) -> (String, serde_json::Map<String, serde_json::Value>) {
    let value = serde_json::to_value(tagged).expect("calls always serialize");
    let serde_json::Value::Object(mut object) = value else { unreachable!("calls are tagged objects") };
    let Some(serde_json::Value::String(method)) = object.remove("method") else { unreachable!("calls name their method") };
    let args = match object.remove("args") {
        Some(serde_json::Value::Object(args)) => args,
        _ => serde_json::Map::new(),
    };
    (method, args)
}

impl Call {
    /// The method name and its arguments as JSON.
    pub fn encode(&self) -> (String, String) {
        let (method, args) = split(self);
        (method, serde_json::Value::Object(args).to_string())
    }

    /// The method name.
    pub fn method(&self) -> String {
        split(self).0
    }
}

impl Request {
    /// The method name and its arguments with `request_id` added, as JSON.
    pub fn encode(&self, request_id: &str) -> (String, String) {
        let (method, mut args) = split(self);
        args.insert("requestId".into(), request_id.into());
        (method, serde_json::Value::Object(args).to_string())
    }

    /// The method name.
    pub fn method(&self) -> String {
        split(self).0
    }
}

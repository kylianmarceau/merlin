//! Rejects what Chromium sends before anything draws it (`protocol.ts`,
//! `validateSnapshot`, `parseEngineEvent` and `validateResult`).
//!
//! Serde checks each field's shape and enumerated values; this checks what
//! types alone can't: that IDs refer to tabs that exist, splits sit
//! together, numbers are whole and in range, colours are colours.

use std::collections::{HashMap, HashSet};
use std::fmt;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::events::EngineEvent;
use crate::types::{
    BookmarkView, ConfigFile, ConfigSave, Download, ExtensionInfo, Favicon, HistoryDay, HistoryPage, NavigationHistory,
    Preferences, Snapshot, Workspace,
};

/// Something Chromium sent that the shell won't use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProtocolError(pub String);

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ProtocolError {}

fn fail<T>(message: &str) -> Result<T, ProtocolError> {
    Err(ProtocolError(message.to_owned()))
}

fn ensure(ok: bool, message: &str) -> Result<(), ProtocolError> {
    if ok { Ok(()) } else { fail(message) }
}

/// The largest integer a JavaScript number holds exactly.
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// `Number.isSafeInteger`.
pub fn is_safe_integer(value: f64) -> bool {
    value.is_finite() && value.fract() == 0.0 && value.abs() <= MAX_SAFE_INTEGER
}

/// `Number.isInteger`.
fn is_integer(value: f64) -> bool {
    value.is_finite() && value.fract() == 0.0
}

/// A space data ID: "Default" or "Profile <n>" (`merlin_space_data.cc`).
pub fn is_space_data(value: &str) -> bool {
    if value == "Default" {
        return true;
    }
    let Some(number) = value.strip_prefix("Profile ") else { return false };
    (1..=9).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit()) && !number.starts_with('0')
}

/// "#RRGGBB".
fn is_hex_colour(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// A space ID: letters, digits, '-' and '_', at most 64.
fn is_space_id(value: &str) -> bool {
    (1..=64).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn is_download(download: &Download) -> bool {
    download.received.is_finite() && download.received >= 0.0 && download.total.is_finite() && download.total >= 0.0
}

/// `validateSnapshot`: a snapshot for `window_id` whose references hold.
pub fn validate_snapshot(s: &Snapshot, window_id: &str) -> Result<(), ProtocolError> {
    const INVALID: &str = "Invalid browser snapshot";
    ensure(s.tab_update.is_none() && !s.session.is_empty() && s.window_id == window_id, INVALID)?;
    ensure(is_safe_integer(s.revision) && s.revision >= 0.0, INVALID)?;
    if let Some(data) = &s.data {
        ensure(data.is_empty() || is_space_data(data), "Invalid space data")?;
    }
    if let Some(data) = &s.private_data {
        ensure(data.is_empty() || (s.private && is_space_data(data)), "Invalid private profile")?;
    }
    if let Some(find) = &s.find {
        ensure([find.matches, find.ordinal, find.focus].iter().all(|&n| is_safe_integer(n) && n >= 0.0), "Invalid find state")?;
    }
    if let Some(palette) = &s.modal.palette {
        let rows = palette.rows.len() as f64;
        ensure(
            is_integer(palette.selected)
                && palette.selected >= -1.0
                && palette.selected < rows
                && palette.rows.iter().all(|row| is_safe_integer(row.indent) && row.indent >= 0.0),
            "Invalid command menu",
        )?;
    }
    if let Some(hints) = &s.modal.hints {
        ensure(hints.iter().all(|h| h.x.is_finite() && h.y.is_finite()), "Invalid link hints")?;
    }
    let mut ids = HashSet::with_capacity(s.tabs.len());
    for tab in &s.tabs {
        let ok = !tab.id.is_empty()
            && ids.insert(tab.id.as_str())
            && tab.color.as_deref().is_none_or(is_hex_colour)
            && tab.surface.as_deref().is_none_or(is_hex_colour)
            && tab.space.as_deref().is_none_or(is_space_id)
            && tab.split.as_deref().is_none_or(|split| !split.is_empty())
            && tab.zoom.is_none_or(|zoom| zoom.percent.is_finite() && zoom.percent > 0.0);
        ensure(ok, "Invalid tab snapshot")?;
    }
    if let Some(active) = &s.active_tab_id {
        ensure(ids.contains(active.as_str()), "Active tab is missing")?;
    }
    // A split's tabs sit together, and there are at least two of them.
    let mut split_at: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, tab) in s.tabs.iter().enumerate() {
        if let Some(split) = &tab.split {
            split_at.entry(split.as_str()).or_default().push(index);
        }
    }
    for at in split_at.values() {
        ensure(at.len() >= 2 && at.windows(2).all(|pair| pair[1] == pair[0] + 1), "Invalid split view")?;
    }
    if let Some(groups) = &s.groups {
        let group_ids: HashSet<&str> = groups.iter().map(|g| g.id.as_str()).collect();
        ensure(groups.iter().all(|g| !g.id.is_empty()) && group_ids.len() == groups.len(), "Invalid tab groups")?;
        ensure(s.tabs.iter().all(|t| t.group.as_deref().is_none_or(|g| group_ids.contains(g))), "Tab is in a missing group")?;
    }
    ensure(s.downloads.iter().all(|d| is_download(d)), "Invalid download snapshot")?;
    if let Some(split) = &s.split {
        let ok = split.tabs.len() >= 2
            && split.tabs.iter().all(|id| ids.contains(id.as_str()))
            && split.ratio.is_finite()
            && s.active_tab_id.as_ref().is_none_or(|active| split.tabs.contains(active));
        ensure(ok, "Invalid split view")?;
    }
    if let Some(switcher) = &s.switcher {
        let ok = is_integer(switcher.selected)
            && switcher.selected >= 0.0
            && switcher.selected < switcher.tabs.len() as f64
            && switcher.tabs.iter().all(|id| ids.contains(id.as_str()));
        ensure(ok, "Invalid tab switcher")?;
    }
    if let Some(popup) = &s.extension_popup {
        let size = |v: f64| v.is_finite() && v > 0.0 && v <= 4096.0;
        ensure(size(popup.width) && size(popup.height), "Invalid extension popup")?;
    }
    if let Some(pins) = &s.extensions {
        let mut ids = HashSet::new();
        let ok = pins
            .iter()
            .all(|pin| !pin.id.is_empty() && ids.insert(pin.id.as_str()) && pin.badge_color.as_deref().is_none_or(is_hex_colour));
        ensure(ok, "Invalid extensions")?;
    }
    if let Some(prompt) = &s.prompt {
        let mut action_ids = HashSet::new();
        let ok = !prompt.id.is_empty()
            && !prompt.actions.is_empty()
            && prompt.actions.iter().all(|a| !a.id.is_empty() && action_ids.insert(a.id.as_str()));
        ensure(ok, "Invalid prompt snapshot")?;
    }
    Ok(())
}

/// A snapshot from JSON, for `window_id`.
pub fn parse_snapshot(value: Value, window_id: &str) -> Result<Snapshot, ProtocolError> {
    let snapshot: Snapshot = serde_json::from_value(value).map_err(|_| ProtocolError("Invalid browser snapshot".into()))?;
    validate_snapshot(&snapshot, window_id)?;
    Ok(snapshot)
}

/// `parseEngineEvent`.
pub fn parse_engine_event(json: &str) -> Result<EngineEvent, ProtocolError> {
    let mut value: Value = serde_json::from_str(json).map_err(|_| ProtocolError("Invalid engine event".into()))?;
    if value.get("type").and_then(Value::as_str) == Some("snapshot") {
        let window = value
            .get("snapshot")
            .and_then(|s| s.get("windowId"))
            .and_then(Value::as_str)
            .ok_or_else(|| ProtocolError("Missing event window".into()))?
            .to_owned();
        let snapshot = parse_snapshot(value["snapshot"].take(), &window)?;
        return Ok(EngineEvent::Snapshot { snapshot: Box::new(snapshot) });
    }
    let event: EngineEvent = serde_json::from_value(value).map_err(|_| ProtocolError("Unknown engine event".into()))?;
    if let EngineEvent::HistorySwipe { progress, .. } = &event {
        ensure(progress.is_finite(), "Unknown engine event")?;
    }
    Ok(event)
}

/// What the event hub gives each window when an event doesn't parse.
pub fn invalid_update(window_id: &str) -> EngineEvent {
    EngineEvent::EngineError { window_id: window_id.to_owned(), message: "The browser sent an invalid state update.".into() }
}

/// A call's or request's answer, checked for its method.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// An acknowledgement with no value.
    Done,
    Snapshot(Box<Snapshot>),
    CanStartControlT(bool),
    Favicon(Option<Favicon>),
    NavigationHistory(NavigationHistory),
    /// A JPEG data URL, or none yet.
    Thumbnail(Option<String>),
    Preferences(Box<Preferences>),
    /// `settings.chooseDownloadDir` and `settings.setOption`.
    Text(String),
    ConfigSave(ConfigSave),
    ConfigFile(ConfigFile),
    Workspaces(Vec<Workspace>),
    History(HistoryPage),
    HistoryDays(Vec<HistoryDay>),
    Bookmarks(BookmarkView),
    Extensions(Vec<ExtensionInfo>),
    Downloads(Vec<Download>),
    /// A PNG data URL, or none.
    PageIcon(Option<String>),
    /// What is wrong with a blocking rule, or nothing.
    RuleProblem(String),
    /// A new space data ID.
    SpaceData(String),
    /// What a script in a page returned.
    Page(Value),
}

fn typed<T: DeserializeOwned>(value: Value, what: &str) -> Result<T, ProtocolError> {
    serde_json::from_value(value).map_err(|_| ProtocolError(format!("Invalid {what} from the browser")))
}

fn check(ok: bool, what: &str) -> Result<(), ProtocolError> {
    ensure(ok, &format!("Invalid {what} from the browser"))
}

/// `EngineClient.call`'s checks of a call's value.
pub fn decode_call_value(method: &str, value: Value, window_id: &str) -> Result<Answer, ProtocolError> {
    use crate::vocabulary::method::*;
    match method {
        WINDOW_SNAPSHOT => Ok(Answer::Snapshot(Box::new(parse_snapshot(value, window_id)?))),
        MODAL_CAN_START_CONTROL_T => Ok(Answer::CanStartControlT(typed(value, "Control-T state")?)),
        FAVICONS_GET => {
            let icon: Option<Favicon> =
                serde_json::from_value(value).map_err(|_| ProtocolError("Invalid icon from the browser".into()))?;
            ensure(icon.as_ref().is_none_or(|i| i.url.starts_with("data:image/png;base64,")), "Invalid icon from the browser")?;
            Ok(Answer::Favicon(icon))
        }
        NAVIGATION_HISTORY => {
            let history: NavigationHistory =
                serde_json::from_value(value).map_err(|_| ProtocolError("Invalid history from the browser".into()))?;
            ensure(
                is_safe_integer(history.current) && history.entries.iter().all(|e| is_safe_integer(e.index)),
                "Invalid history from the browser",
            )?;
            Ok(Answer::NavigationHistory(history))
        }
        TABS_THUMBNAIL => {
            let thumbnail: Option<String> =
                serde_json::from_value(value).map_err(|_| ProtocolError("Invalid thumbnail from the browser".into()))?;
            ensure(
                thumbnail.as_deref().is_none_or(|t| t.starts_with("data:image/jpeg;base64,")),
                "Invalid thumbnail from the browser",
            )?;
            Ok(Answer::Thumbnail(thumbnail))
        }
        _ if value.is_null() => Ok(Answer::Done),
        _ => fail("Invalid command acknowledgement"),
    }
}

/// `validateResult`: a request's reply value, checked for its method.
pub fn decode_request_value(method: &str, value: Value) -> Result<Answer, ProtocolError> {
    use crate::vocabulary::method::*;
    Ok(match method {
        SETTINGS_GET | SETTINGS_SET => {
            let preferences: Preferences = typed(value, "settings")?;
            check(
                matches!(preferences.tabs.as_str(), "side" | "top")
                    && matches!(preferences.ctrl_tab.as_str(), "recent" | "order")
                    && matches!(preferences.startup.as_str(), "last" | "start"),
                "settings",
            )?;
            Answer::Preferences(Box::new(preferences))
        }
        SETTINGS_CHOOSE_DOWNLOAD_DIR | SETTINGS_SET_OPTION => Answer::Text(typed(value, "reply")?),
        SETTINGS_SAVE_CONFIG => Answer::ConfigSave(typed(value, "save")?),
        SETTINGS_CONFIG => Answer::ConfigFile(typed(value, "configuration")?),
        SETTINGS_WORKSPACES | SETTINGS_DELETE_WORKSPACE => Answer::Workspaces(typed(value, "workspaces")?),
        HISTORY_SEARCH => Answer::History(typed(value, "history")?),
        HISTORY_DAYS => Answer::HistoryDays(typed(value, "history")?),
        BOOKMARKS_FOLDER | BOOKMARKS_SEARCH => Answer::Bookmarks(typed(value, "bookmarks")?),
        EXTENSIONS_LIST => Answer::Extensions(typed(value, "extensions")?),
        EXTENSIONS_ICON => {
            let icon: Option<Favicon> = typed(value, "icon")?;
            check(icon.as_ref().is_none_or(|i| i.url.starts_with("data:image/png;base64,")), "icon")?;
            Answer::Favicon(icon)
        }
        PAGES_RUN => Answer::Page(value),
        ADBLOCK_CHECK_RULE => {
            #[derive(serde::Deserialize)]
            struct Checked {
                problem: String,
            }
            Answer::RuleProblem(typed::<Checked>(value, "rule")?.problem)
        }
        DOWNLOADS_LIST => {
            let downloads: Vec<Download> = typed(value, "downloads")?;
            check(downloads.iter().all(is_download), "downloads")?;
            Answer::Downloads(downloads)
        }
        FAVICONS_PAGE => {
            let icon: Option<String> = typed(value, "icon")?;
            check(icon.as_deref().is_none_or(|i| i.starts_with("data:image/png;base64,")), "icon")?;
            Answer::PageIcon(icon)
        }
        SPACES_NEW_DATA => {
            let data: String = typed(value, "space data")?;
            check(is_space_data(&data), "space data")?;
            Answer::SpaceData(data)
        }
        _ => {
            check(value.is_null(), "acknowledgement")?;
            Answer::Done
        }
    })
}

/// A full window reply can contain hundreds of tabs. Read the typed rows
/// directly on success. Use the usual error path for everything else.
pub(crate) fn decode_call_reply(method: &str, raw: &str, window_id: &str) -> Result<Answer, ProtocolError> {
    #[derive(serde::Deserialize)]
    struct WindowReply {
        ok: bool,
        value: Box<Snapshot>,
    }
    if method == crate::vocabulary::method::WINDOW_SNAPSHOT
        && let Ok(WindowReply { ok: true, value }) = serde_json::from_str(raw)
    {
        validate_snapshot(&value, window_id)?;
        return Ok(Answer::Snapshot(value));
    }
    decode_call_value(method, decode_reply(raw)?, window_id)
}

/// A call's immediate reply: `{"ok": true, "value": …}` or `{"ok": false, "error": …}`.
pub fn decode_reply(raw: &str) -> Result<Value, ProtocolError> {
    let mut reply: Value = serde_json::from_str(raw).map_err(|_| ProtocolError("Invalid engine response".into()))?;
    let Some(ok) = reply.as_object().and_then(|o| o.get("ok")) else {
        return fail("Invalid engine response");
    };
    if ok != &Value::Bool(true) {
        let error = reply.get("error").and_then(Value::as_str).unwrap_or("Browser operation failed");
        return Err(ProtocolError(error.to_owned()));
    }
    reply.get_mut("value").map(Value::take).ok_or_else(|| ProtocolError("Missing engine response value".into()))
}

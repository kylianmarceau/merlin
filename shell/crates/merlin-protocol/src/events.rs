//! Events from Chromium (`protocol.ts`, `EngineEvent`).

use serde::{Deserialize, Serialize};

use crate::types::{Snapshot, Suggestion};
use crate::vocabulary::Panel;

/// `EngineEvent`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum EngineEvent {
    #[serde(rename = "snapshot")]
    Snapshot { snapshot: Box<Snapshot> },
    #[serde(rename = "address.focus", rename_all = "camelCase")]
    AddressFocus { window_id: String },
    #[serde(rename = "address.revert", rename_all = "camelCase")]
    AddressRevert { window_id: String },
    #[serde(rename = "command.open", rename_all = "camelCase")]
    CommandOpen { window_id: String },
    #[serde(rename = "engine.error", rename_all = "camelCase")]
    EngineError { window_id: String, message: String },
    #[serde(rename = "panel.open", rename_all = "camelCase")]
    PanelOpen { window_id: String, panel: Panel },
    #[serde(rename = "reply", rename_all = "camelCase")]
    Reply {
        window_id: String,
        request_id: String,
        ok: bool,
        #[serde(default)]
        value: Option<serde_json::Value>,
        #[serde(default)]
        error: Option<String>,
    },
    #[serde(rename = "omnibox.results", rename_all = "camelCase")]
    OmniboxResults { window_id: String, query_id: String, items: Vec<Suggestion> },
    #[serde(rename = "history.swipe", rename_all = "camelCase")]
    HistorySwipe { window_id: String, direction: SwipeDirection, progress: f64, ready: bool, ended: bool },
    /// The pointer came to a link in a tab's page, or left it (no text).
    #[serde(rename = "page.link", rename_all = "camelCase")]
    PageLink { window_id: String, tab_id: String, text: String },
    #[serde(rename = "space.command", rename_all = "camelCase")]
    SpaceCommand { window_id: String, verb: String, arg: String, space_id: String },
    /// A link opened in this window by one of the person's rules; `note` is
    /// what the shell answered `route_link` with.
    #[serde(rename = "link.routed", rename_all = "camelCase")]
    LinkRouted { window_id: String, note: serde_json::Value },
    /// The window is about to close: what it still has to say to the browser
    /// has to be said now.
    #[serde(rename = "window.closing", rename_all = "camelCase")]
    WindowClosing { window_id: String },
    /// Tests only: fail while drawing, or from a timer.
    #[serde(rename = "test.throw", rename_all = "camelCase")]
    TestThrow { window_id: String, r#where: ThrowSite },
    /// Tests only: open the compact window's field, as its shortcut does.
    #[serde(rename = "test.compactField", rename_all = "camelCase")]
    TestCompactField { window_id: String },
}

/// Which way a history swipe goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SwipeDirection {
    Back,
    Forward,
}

/// Where `test.throw` fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThrowSite {
    Render,
    Timer,
}

impl EngineEvent {
    /// Decode a delivery, including partial tab lists that the window must
    /// expand against its last revision before checking references.
    pub fn from_browser_json(json: &str) -> serde_json::Result<Self> {
        // The internally tagged enum buffers every nested field while it
        // looks for "type". Chromium normally puts "snapshot" first. Let
        // Serde build those rows directly and still check the actual tag.
        #[derive(Deserialize)]
        struct Delivery<'a> {
            #[serde(rename = "type")]
            kind: &'a str,
            snapshot: Box<Snapshot>,
        }

        if (json.starts_with(r#"{"snapshot":"#) || json.starts_with(r#"{"type":"snapshot","#))
            && let Ok(Delivery { kind: "snapshot", snapshot }) = serde_json::from_str(json)
        {
            return Ok(Self::Snapshot { snapshot });
        }
        serde_json::from_str(json)
    }

    /// The window the event is for.
    pub fn window_id(&self) -> &str {
        match self {
            Self::Snapshot { snapshot } => &snapshot.window_id,
            Self::AddressFocus { window_id }
            | Self::AddressRevert { window_id }
            | Self::CommandOpen { window_id }
            | Self::EngineError { window_id, .. }
            | Self::PanelOpen { window_id, .. }
            | Self::Reply { window_id, .. }
            | Self::OmniboxResults { window_id, .. }
            | Self::HistorySwipe { window_id, .. }
            | Self::PageLink { window_id, .. }
            | Self::SpaceCommand { window_id, .. }
            | Self::LinkRouted { window_id, .. }
            | Self::WindowClosing { window_id }
            | Self::TestThrow { window_id, .. }
            | Self::TestCompactField { window_id } => window_id,
        }
    }
}

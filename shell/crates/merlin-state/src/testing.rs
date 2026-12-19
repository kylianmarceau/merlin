//! Fixtures for the crate's tests.

use std::sync::Arc;

use merlin_protocol::vocabulary::{AppearanceAccent, AppearanceMode};
use merlin_protocol::{Appearance, Modal, Snapshot, Tab};

/// A loaded tab with nothing special about it.
pub fn tab(id: &str) -> Tab {
    Tab { id: id.into(), title: id.into(), url: format!("https://{id}.test/"), ..Tab::default() }
}

/// `protocol.test.ts`'s `snapshot()`.
pub fn snapshot_value() -> Snapshot {
    Snapshot {
        session: "session-one".into(),
        window_id: "window-one".into(),
        revision: 1.0,
        tab_update: None,
        bookmark_revision: None,
        private: false,
        data: None,
        private_data: None,
        kind: None,
        welcome: None,
        welcome_progress: None,
        welcome_tab_id: None,
        toolbar_hidden: None,
        extension_popup: None,
        tabs: vec![],
        active_tab_id: None,
        groups: None,
        peek: None,
        downloads: vec![],
        prompt: None,
        appearance: Appearance { mode: AppearanceMode::ALL[0], accent: AppearanceAccent::ALL[0], reduce_motion: false },
        find: None,
        split: None,
        switcher: None,
        fullscreen: None,
        modal: Modal { mode: "Normal".into(), ..Modal::default() },
    }
}

/// A snapshot of these tabs.
pub fn snapshot_with(tabs: Vec<Tab>, active: Option<&str>) -> Arc<Snapshot> {
    let mut s = snapshot_value();
    s.tabs = tabs.into_iter().map(Arc::new).collect();
    s.active_tab_id = active.map(Into::into);
    Arc::new(s)
}

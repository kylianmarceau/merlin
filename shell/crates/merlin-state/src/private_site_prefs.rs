//! Site choices in private windows (`state/privateSitePrefs.ts`). A private
//! session lasts until its profile's last private window closes, and its
//! choices live only in the shell process, never on disk.

use std::collections::HashMap;

use merlin_protocol::Snapshot;

use crate::engines::SiteEngines;
use crate::favourite_folders::FavouriteFolder;
use crate::prefs::ShellPrefs;

/// `SitePrefs`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SitePrefs {
    pub favourite_folders: Vec<FavouriteFolder>,
    pub site_engines: SiteEngines,
}

/// A session's own choices; `None` inherits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SitePrefsChange {
    pub favourite_folders: Option<Vec<FavouriteFolder>>,
    pub site_engines: Option<SiteEngines>,
}

/// `PrivateSitePrefs`: choices by private session.
pub type PrivateSitePrefs = HashMap<String, SitePrefsChange>;

/// The private session a window belongs to: its profile's data, else itself.
pub fn private_session(snapshot: Option<&Snapshot>) -> Option<String> {
    let snapshot = snapshot.filter(|s| s.private)?;
    Some(snapshot.private_data.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| snapshot.window_id.clone()))
}

/// Only routing needs these choices, so don't copy the sites or folders.
pub fn site_engines<'a>(prefs: &'a ShellPrefs, session: Option<&str>) -> &'a SiteEngines {
    session
        .and_then(|id| prefs.private_sessions.get(id))
        .and_then(|choices| choices.site_engines.as_ref())
        .unwrap_or(&prefs.site_engines)
}

/// The choices that apply: on disk, or a private session's copy.
pub fn site_prefs(prefs: &ShellPrefs, session: Option<&str>) -> SitePrefs {
    let Some(session) = session else {
        return SitePrefs { favourite_folders: prefs.favourite_folders.clone(), site_engines: prefs.site_engines.clone() };
    };
    let choices = prefs.private_sessions.get(session);
    // Routing keeps working in private windows; editing it makes a copy
    // for the session. Folders start empty.
    SitePrefs {
        site_engines: site_engines(prefs, Some(session)).clone(),
        favourite_folders: choices.and_then(|c| c.favourite_folders.clone()).unwrap_or_default(),
    }
}

/// `sessions` with `change` applied to `session`.
pub fn change_private_site_prefs(sessions: &PrivateSitePrefs, session: &str, change: SitePrefsChange) -> PrivateSitePrefs {
    let mut next = sessions.clone();
    let entry = next.entry(session.to_owned()).or_default();
    if change.favourite_folders.is_some() {
        entry.favourite_folders = change.favourite_folders;
    }
    if change.site_engines.is_some() {
        entry.site_engines = change.site_engines;
    }
    next
}

/// Which private windows hold which session.
#[derive(Clone, Debug, Default)]
pub struct PrivateSessionWindows {
    windows: HashMap<String, String>,
}

impl PrivateSessionWindows {
    pub fn open(&mut self, window: &str, session: &str) {
        self.windows.insert(window.to_owned(), session.to_owned());
    }

    /// The session to discard when this was its last window.
    pub fn close(&mut self, window: &str) -> Option<String> {
        let session = self.windows.remove(window)?;
        (!self.windows.values().any(|s| *s == session)).then_some(session)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::PageEngine;
    use crate::testing::snapshot_value;

    fn folder() -> FavouriteFolder {
        FavouriteFolder {
            id: "f".into(),
            name: "Private".into(),
            members: vec!["https://a.test".into(), "https://b.test".into()],
        }
    }

    #[test]
    fn private_folder_and_engine_changes_belong_to_their_originating_profile_only() {
        let sessions = change_private_site_prefs(
            &PrivateSitePrefs::new(),
            "Profile 1",
            SitePrefsChange { favourite_folders: Some(vec![folder()]), site_engines: None },
        );
        let engines = SiteEngines::from([("https://a.test".to_owned(), PageEngine::Webkit)]);
        let prefs = ShellPrefs {
            private_sessions: change_private_site_prefs(
                &sessions,
                "Profile 1",
                SitePrefsChange { favourite_folders: None, site_engines: Some(engines.clone()) },
            ),
            ..ShellPrefs::default()
        };
        assert_eq!(site_prefs(&prefs, Some("Profile 1")), SitePrefs { favourite_folders: vec![folder()], site_engines: engines });
        assert_eq!(site_prefs(&prefs, Some("Default")), SitePrefs::default());
        assert!(site_prefs(&prefs, None).favourite_folders.is_empty());
        assert!(site_prefs(&prefs, None).site_engines.is_empty());
    }

    #[test]
    fn private_choices_end_with_the_last_window_from_the_same_profile() {
        let mut windows = PrivateSessionWindows::default();
        windows.open("a", "Profile 1");
        windows.open("b", "Profile 1");
        windows.open("c", "Default");
        assert_eq!(windows.close("a"), None);
        assert_eq!(windows.close("c").as_deref(), Some("Default"));
        assert_eq!(windows.close("b").as_deref(), Some("Profile 1"));
        let window = |private: bool, data: Option<&str>| {
            let mut s = snapshot_value();
            s.window_id = "a".into();
            s.private = private;
            s.private_data = data.map(Into::into);
            s
        };
        assert_eq!(private_session(Some(&window(true, None))).as_deref(), Some("a"));
        assert_eq!(private_session(Some(&window(true, Some("Profile 1")))).as_deref(), Some("Profile 1"));
        assert_eq!(private_session(Some(&window(false, None))), None);
    }

    #[test]
    fn private_sessions_inherit_routing_until_a_local_change_independently_of_folders() {
        let site = "https://video.test";
        let prefs = ShellPrefs {
            site_engines: SiteEngines::from([(site.to_owned(), PageEngine::Webkit)]),
            private_sessions: change_private_site_prefs(
                &PrivateSitePrefs::new(),
                "Default",
                SitePrefsChange { favourite_folders: Some(vec![]), site_engines: None },
            ),
            ..ShellPrefs::default()
        };
        assert_eq!(site_prefs(&prefs, Some("Default")).site_engines.get(site), Some(&PageEngine::Webkit));
        assert!(std::ptr::eq(site_engines(&prefs, Some("Default")), &prefs.site_engines));
        let edited = ShellPrefs {
            private_sessions: change_private_site_prefs(
                &prefs.private_sessions,
                "Default",
                SitePrefsChange { favourite_folders: None, site_engines: Some(SiteEngines::new()) },
            ),
            ..prefs
        };
        assert!(site_engines(&edited, Some("Default")).is_empty());
        assert!(std::ptr::eq(site_engines(&edited, Some("Profile 1")), &edited.site_engines));
        assert_eq!(site_prefs(&edited, Some("Default")).site_engines.get(site), None);
        assert_eq!(site_prefs(&edited, Some("Profile 1")).site_engines.get(site), Some(&PageEngine::Webkit));
        assert_eq!(site_prefs(&edited, None).site_engines.get(site), Some(&PageEngine::Webkit));
    }
}

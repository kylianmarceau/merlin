//! Which tab the sidebar's player is for (`state/mediaPlayer.ts`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Weak};

use merlin_protocol::{Snapshot, Tab};

use crate::BrowserState;

/// Keep only the active tab (for split detection) and possible players
/// between renders. A presented snapshot and its all-spaces tabs change
/// together. A weak reference lets old snapshots go immediately.
#[derive(Debug, Default)]
pub struct Player {
    snapshot: Weak<Snapshot>,
    candidates: Vec<Arc<Tab>>,
    dismissed: BTreeSet<String>,
    was_playing: BTreeMap<String, bool>,
}

impl Player {
    pub fn tab(&mut self, state: &BrowserState) -> Option<Arc<Tab>> {
        let Some(snapshot) = &state.snapshot else {
            *self = Self::default();
            return None;
        };
        let active = snapshot.active_tab_id.as_deref();
        if self.snapshot.as_ptr() != Arc::as_ptr(snapshot) {
            self.snapshot = Arc::downgrade(snapshot);
            let tabs = if state.all_tabs.is_empty() { &snapshot.tabs } else { &state.all_tabs };
            self.dismissed = keep_dismissed(&self.dismissed, tabs, &self.was_playing);
            self.was_playing.clear();
            self.candidates.clear();
            for tab in tabs {
                if tab.media.is_some() || tab.audible || Some(tab.id.as_str()) == active {
                    self.candidates.push(tab.clone());
                }
                if self.dismissed.contains(&tab.id) {
                    self.was_playing.insert(tab.id.clone(), media_playing(tab));
                }
            }
        }
        // Recency can change independently of the snapshot.
        player_tab(&self.candidates, active, &state.recent_tabs, &self.dismissed).cloned()
    }

    pub fn dismiss(&mut self, id: String) {
        let playing = self.candidates.iter().find(|t| t.id == id).is_some_and(|t| media_playing(t));
        self.was_playing.insert(id.clone(), playing);
        self.dismissed.insert(id);
    }
}

/// Whether the tab's media plays: its media session's word, else whether it
/// makes sound.
pub fn media_playing(tab: &Tab) -> bool {
    tab.media.as_ref().map_or(tab.audible, |media| media.playing)
}

/// The tab the sidebar's player is for: one in the background (not the
/// active tab or the one beside it in a split) with media to play or pause,
/// or, from an engine that doesn't describe media, sound. One that plays
/// comes before a paused one, and among those the one used most recently.
/// Dismissed tabs aren't offered.
pub fn player_tab<'a>(
    tabs: &'a [Arc<Tab>],
    active_id: Option<&str>,
    recent: &[String],
    dismissed: &BTreeSet<String>,
) -> Option<&'a Arc<Tab>> {
    let active = tabs.iter().find(|tab| Some(tab.id.as_str()) == active_id);
    let shown = |tab: &Tab| {
        Some(tab.id.as_str()) == active_id
            || active.and_then(|a| a.split.as_ref()).is_some_and(|split| tab.split.as_ref() == Some(split))
    };
    let rank = |tab: &Tab| recent.iter().position(|id| *id == tab.id).unwrap_or(recent.len());
    tabs.iter()
        .filter(|tab| !shown(tab) && !dismissed.contains(&tab.id) && (tab.media.is_some() || tab.audible))
        // A stable minimum, as JavaScript's sort keeps ties in order.
        .min_by_key(|tab| (!media_playing(tab), rank(tab)))
}

/// Dismissals that still hold: a tab's is dropped once it starts playing
/// again after a pause (or has gone), so the player comes back for it.
pub fn keep_dismissed(dismissed: &BTreeSet<String>, tabs: &[Arc<Tab>], was_playing: &BTreeMap<String, bool>) -> BTreeSet<String> {
    dismissed
        .iter()
        .filter(|id| {
            tabs.iter()
                .find(|tab| tab.id == **id)
                .is_some_and(|tab| !(media_playing(tab) && was_playing.get(*id) == Some(&false)))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::tab;
    use merlin_protocol::TabMedia;

    fn media(playing: bool) -> Option<TabMedia> {
        Some(TabMedia { playing, ..TabMedia::default() })
    }

    fn with(id: &str, change: impl FnOnce(&mut Tab)) -> Arc<Tab> {
        let mut tab = tab(id);
        change(&mut tab);
        Arc::new(tab)
    }

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    fn id(tab: Option<&Arc<Tab>>) -> Option<&str> {
        tab.map(|tab| tab.id.as_str())
    }

    #[test]
    fn player_tracks_background_tabs_across_spaces_and_dismissals_between_renders() {
        let active = with("active", |t| t.split = Some("s".into()));
        let mut state = BrowserState::default();
        state.snapshot = Some(Arc::new(Snapshot {
            tabs: vec![active.clone()],
            active_tab_id: Some(active.id.clone()),
            ..crate::testing::snapshot_value()
        }));
        state.all_tabs = vec![
            active,
            with("split", |t| {
                t.split = Some("s".into());
                t.audible = true;
            }),
            with("silent", |_| {}),
            with("a", |t| t.media = media(true)),
            with("b", |t| t.audible = true),
        ];
        let mut player = Player::default();
        assert_eq!(id(player.tab(&state).as_ref()), Some("a"));
        assert_eq!(player.candidates.len(), 4);
        state.recent_tabs = vec!["b".into()];
        assert_eq!(id(player.tab(&state).as_ref()), Some("b"));
        player.dismiss("b".into());
        assert_eq!(id(player.tab(&state).as_ref()), Some("a"));
        for (audible, expected) in [(true, "a"), (false, "a"), (true, "b")] {
            state.all_tabs[4] = with("b", |t| t.audible = audible);
            state.snapshot = state.snapshot.as_deref().cloned().map(Arc::new);
            assert_eq!(id(player.tab(&state).as_ref()), Some(expected));
        }
        state.all_tabs.clear();
        state.snapshot = Some(crate::testing::snapshot_with(vec![Tab { audible: true, ..tab("c") }], None));
        assert_eq!(id(player.tab(&state).as_ref()), Some("c"));
    }

    #[test]
    fn the_player_is_for_a_background_tab_with_media_playing_before_paused_then_the_most_recent() {
        let tabs = [
            with("a", |t| t.media = media(false)),
            with("b", |t| t.audible = true),
            with("c", |t| t.media = media(true)),
            with("d", |_| {}),
        ];
        let recent = ["c".to_owned(), "b".to_owned()];
        assert_eq!(id(player_tab(&tabs, Some("d"), &[], &set(&[]))), Some("b"));
        assert_eq!(id(player_tab(&tabs, Some("d"), &recent, &set(&[]))), Some("c"));
        assert_eq!(id(player_tab(&tabs, Some("c"), &recent, &set(&[]))), Some("b"));
        assert_eq!(id(player_tab(&tabs, Some("d"), &[], &set(&["b", "c"]))), Some("a"));
        assert_eq!(id(player_tab(&[with("d", |_| {})], Some("d"), &[], &set(&[]))), None);
    }

    #[test]
    fn the_tab_beside_the_active_one_in_a_split_is_on_screen_so_has_no_player() {
        let tabs = [
            with("a", |t| t.split = Some("s".into())),
            with("b", |t| {
                t.split = Some("s".into());
                t.audible = true;
            }),
        ];
        assert_eq!(id(player_tab(&tabs, Some("a"), &[], &set(&[]))), None);
    }

    #[test]
    fn a_dismissal_holds_until_the_tab_plays_again_after_a_pause() {
        let paused = [with("a", |t| t.media = media(false))];
        let playing = [with("a", |t| t.media = media(true))];
        let was = |value: bool| BTreeMap::from([("a".to_owned(), value)]);
        assert_eq!(keep_dismissed(&set(&["a"]), &playing, &was(true)), set(&["a"]));
        assert_eq!(keep_dismissed(&set(&["a"]), &paused, &was(true)), set(&["a"]));
        assert_eq!(keep_dismissed(&set(&["a"]), &playing, &was(false)), set(&[]));
        assert_eq!(keep_dismissed(&set(&["a"]), &[], &BTreeMap::new()), set(&[]));
    }
}

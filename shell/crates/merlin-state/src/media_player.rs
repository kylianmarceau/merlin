//! Which tab the sidebar's player is for (`state/mediaPlayer.ts`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Weak};

use merlin_protocol::{Snapshot, Tab, TabMedia};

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
    /// Tabs muted from the player, and what they were playing. Chromium
    /// ends a muted tab's media session, but the player stays to unmute it.
    muted: BTreeMap<String, Option<TabMedia>>,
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
            let tabs = state.all_tabs();
            self.dismissed = keep_dismissed(&self.dismissed, tabs, &self.was_playing);
            self.was_playing.clear();
            self.candidates.clear();
            self.muted.retain(|id, _| tabs.iter().any(|tab| tab.id == *id && (heard(tab) || tab.muted == Some(true))));
            for tab in tabs {
                if heard(tab) || self.muted.contains_key(&tab.id) || Some(tab.id.as_str()) == active {
                    self.candidates.push(tab.clone());
                }
                if self.dismissed.contains(&tab.id) {
                    self.was_playing.insert(tab.id.clone(), media_playing(tab));
                }
            }
        }
        // Recency can change independently of the snapshot.
        player_tab(&self.candidates, active, &state.recent_tabs, &self.dismissed, &self.muted).cloned()
    }

    /// The player muted this tab.
    pub fn muted(&mut self, tab: &Tab) {
        self.muted.insert(tab.id.clone(), tab.media.clone());
    }

    /// What a tab the player muted was playing.
    pub fn muted_media(&self, id: &str) -> Option<&TabMedia> {
        self.muted.get(id)?.as_ref()
    }

    pub fn dismiss(&mut self, id: String) {
        self.muted.remove(&id);
        let playing = self.candidates.iter().find(|t| t.id == id).is_some_and(|t| media_playing(t));
        self.was_playing.insert(id.clone(), playing);
        self.dismissed.insert(id);
    }
}

/// Whether the tab has media to play or pause, or makes sound.
fn heard(tab: &Tab) -> bool {
    tab.media.is_some() || tab.audible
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
/// Dismissed tabs aren't offered; ones the player `muted` stay.
pub fn player_tab<'a>(
    tabs: &'a [Arc<Tab>],
    active_id: Option<&str>,
    recent: &[String],
    dismissed: &BTreeSet<String>,
    muted: &BTreeMap<String, Option<TabMedia>>,
) -> Option<&'a Arc<Tab>> {
    let active = tabs.iter().find(|tab| Some(tab.id.as_str()) == active_id);
    let shown = |tab: &Tab| {
        Some(tab.id.as_str()) == active_id
            || active.and_then(|a| a.split.as_ref()).is_some_and(|split| tab.split.as_ref() == Some(split))
    };
    let rank = |tab: &Tab| recent.iter().position(|id| *id == tab.id).unwrap_or(recent.len());
    tabs.iter()
        .filter(|tab| !shown(tab) && !dismissed.contains(&tab.id) && (heard(tab) || muted.contains_key(&tab.id)))
        // A stable minimum, as JavaScript's sort keeps ties in order.
        .min_by_key(|tab| (!media_playing(tab), rank(tab)))
}

/// Where a track is at `now`, in milliseconds since 1970: as many seconds in
/// as its page last said, and what it has gone on since.
pub fn place(media: &TabMedia, now: f64) -> Option<f64> {
    let said = media.position?;
    let on = if media.playing { said.rate * (now - said.since).max(0.0) / 1000.0 } else { 0.0 };
    Some((said.at + on).clamp(0.0, said.length.max(0.0)))
}

/// Seconds as a clock has them: 0:07, 12:04, 1:02:03.
pub fn clock(seconds: f64) -> String {
    let whole = seconds.max(0.0) as u64;
    let (hours, minutes, seconds) = (whole / 3600, whole / 60 % 60, whole % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

/// How far along a track is, in words.
pub fn time_words(place: f64, length: f64) -> String {
    format!("{} of {}", clock(place), clock(length))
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
    use merlin_protocol::MediaPosition;

    use super::*;
    use crate::testing::tab;

    fn media(playing: bool) -> Option<TabMedia> {
        Some(TabMedia { playing, ..TabMedia::default() })
    }

    #[test]
    fn a_track_goes_on_by_itself_while_it_plays() {
        let said = MediaPosition { at: 60.0, since: 1000.0, length: 180.0, rate: 1.5, winds: true };
        let mut media = TabMedia { playing: true, position: Some(said), ..TabMedia::default() };
        assert_eq!(place(&media, 1000.0), Some(60.0));
        assert_eq!(place(&media, 11_000.0), Some(75.0));
        assert_eq!(place(&media, 900_000.0), Some(180.0), "never past its end");
        assert_eq!(place(&media, 0.0), Some(60.0), "nor back from a clock set earlier");
        media.playing = false;
        assert_eq!(place(&media, 11_000.0), Some(60.0));
        assert_eq!(place(&TabMedia::default(), 1000.0), None);
    }

    #[test]
    fn time_reads_as_on_a_clock() {
        assert_eq!(time_words(724.9, 2640.0), "12:04 of 44:00");
        assert_eq!([7.0, 59.99, 60.0, 3723.0, -1.0].map(clock), ["0:07", "0:59", "1:00", "1:02:03", "0:00"]);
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
        state.tabs_before_space_filter = vec![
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
            state.tabs_before_space_filter[4] = with("b", |t| t.audible = audible);
            state.snapshot = state.snapshot.as_deref().cloned().map(Arc::new);
            assert_eq!(id(player.tab(&state).as_ref()), Some(expected));
        }
        // Muted from the player, its session goes but the player stays, and
        // knows what it was, until the tab is heard no more.
        let song = with("a", |t| t.media = media(true));
        player.muted(&song);
        let show = |state: &mut BrowserState, tab: Arc<Tab>| {
            state.tabs_before_space_filter = vec![tab];
            state.snapshot = state.snapshot.as_deref().cloned().map(Arc::new);
        };
        show(&mut state, with("a", |t| t.muted = Some(true)));
        assert_eq!(id(player.tab(&state).as_ref()), Some("a"));
        assert_eq!(player.muted_media("a"), song.media.as_ref());
        show(&mut state, song);
        assert_eq!(id(player.tab(&state).as_ref()), Some("a"));
        show(&mut state, with("a", |_| {}));
        assert_eq!(id(player.tab(&state).as_ref()), None);
        assert_eq!(player.muted_media("a"), None);
        state.tabs_before_space_filter.clear();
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
        assert_eq!(id(player_tab(&tabs, Some("d"), &[], &set(&[]), &BTreeMap::new())), Some("b"));
        assert_eq!(id(player_tab(&tabs, Some("d"), &recent, &set(&[]), &BTreeMap::new())), Some("c"));
        assert_eq!(id(player_tab(&tabs, Some("c"), &recent, &set(&[]), &BTreeMap::new())), Some("b"));
        assert_eq!(id(player_tab(&tabs, Some("d"), &[], &set(&["b", "c"]), &BTreeMap::new())), Some("a"));
        assert_eq!(id(player_tab(&[with("d", |_| {})], Some("d"), &[], &set(&[]), &BTreeMap::new())), None);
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
        assert_eq!(id(player_tab(&tabs, Some("a"), &[], &set(&[]), &BTreeMap::new())), None);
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

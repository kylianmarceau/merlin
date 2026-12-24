//! One Control-Tab gesture. Freeze the order until Control goes up, even
//! when activating each tab changes the window's most recent tabs.

use std::collections::HashSet;

use merlin_protocol::{Snapshot, TabSwitcher};

use crate::prefs::CtrlTabMode;

#[derive(Clone, Debug, PartialEq)]
pub struct TabCycle {
    cards: TabSwitcher,
    mode: CtrlTabMode,
    /// False between presses in the two modes that activate on every Tab.
    pending: bool,
    /// The previews are up. A quick press switches without a flash of them.
    shown: bool,
}

impl TabCycle {
    /// Use the whole window, including its other spaces. Activating a tab
    /// shared from another window would move it out of that window.
    pub fn begin(snapshot: &Snapshot, history: &[String], recent: bool, mode: CtrlTabMode) -> Option<Self> {
        // A second gesture can start before the first one's snapshot arrives.
        // Successful activations are already at the front of the history.
        let active = history.first().map_or(snapshot.active_tab_id.as_deref()?, String::as_str);
        let owned = snapshot.tabs.iter().filter(|t| t.shared_from.is_none()).map(|t| t.id.as_str());
        let mut tabs = Vec::with_capacity(snapshot.tabs.len());
        if recent {
            let mut remaining: HashSet<_> = owned.clone().collect();
            if !remaining.remove(active) {
                return None;
            }
            tabs.push(active.to_owned());
            // Tabs we haven't visited (e.g. on session restore) follow in strip order.
            tabs.extend(history.iter().filter(|id| remaining.remove(id.as_str())).cloned());
            tabs.extend(owned.filter(|id| remaining.contains(id)).map(str::to_owned));
        } else {
            tabs.extend(owned.map(str::to_owned));
            let at = tabs.iter().position(|id| id == active)?;
            tabs.rotate_left(at);
        }
        (tabs.len() >= 2).then_some(Self {
            cards: TabSwitcher { tabs, selected: 0.0, recent },
            mode,
            pending: false,
            shown: false,
        })
    }

    pub fn preview(&self) -> Option<&TabSwitcher> {
        self.pending.then_some(&self.cards)
    }

    /// The previews to draw: none while a first press may yet be a quick one.
    pub fn shown(&self) -> Option<&TabSwitcher> {
        self.preview().filter(|_| self.shown)
    }

    /// The key has been held a moment, so the previews come up.
    pub fn show(&mut self) {
        self.shown = self.pending;
    }

    fn selected(&self) -> String {
        self.cards.tabs[self.cards.selected as usize].clone()
    }

    /// Each operation returns a tab ID only when the page should change.
    pub fn step(&mut self, forward: bool) -> Option<String> {
        let count = self.cards.tabs.len();
        let offset = if forward { 1 } else { count - 1 };
        self.cards.selected = ((self.cards.selected as usize + offset) % count) as f64;
        // Pressing again while choosing means looking for something.
        self.shown = self.pending;
        self.pending = self.mode != CtrlTabMode::Immediate;
        (!self.pending).then(|| self.selected())
    }

    pub fn tab_up(&mut self) -> Option<String> {
        if self.mode != CtrlTabMode::OnTabRelease || !self.pending {
            return None;
        }
        self.pending = false;
        self.shown = false;
        Some(self.selected())
    }

    /// Control can come up before Tab. Never activate a committed tab twice.
    pub fn end(self) -> Option<String> {
        self.pending.then(|| self.selected())
    }

    /// Keep a selection by ID when other tabs close. If it closed, take
    /// the next card at its position. False means there is no choice left.
    pub fn retain(&mut self, open: &HashSet<&str>) -> bool {
        let selected = self.cards.selected as usize;
        let removed_before = self.cards.tabs[..selected].iter().filter(|id| !open.contains(id.as_str())).count();
        self.cards.tabs.retain(|id| open.contains(id.as_str()));
        self.cards.selected = (selected - removed_before).min(self.cards.tabs.len().saturating_sub(1)) as f64;
        self.cards.tabs.len() >= 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{snapshot_with, tab};
    use crate::{BrowserStore, ShellPrefs};

    fn cycle(mode: CtrlTabMode, recent: bool) -> TabCycle {
        let mut other = tab("other");
        other.space = Some("work".into());
        let mut shared = tab("shared");
        shared.shared_from = Some("second-window".into());
        let snapshot = snapshot_with(vec![tab("a"), tab("b"), shared, other, tab("d")], Some("b"));
        let history = ["b", "d", "closed", "shared", "a"].map(String::from);
        TabCycle::begin(&snapshot, &history, recent, mode).unwrap()
    }

    #[test]
    fn holding_control_walks_the_whole_window_and_commits_only_on_release() {
        let mut cycle = cycle(CtrlTabMode::Preview, true);
        for selected in [1.0, 2.0, 3.0, 0.0] {
            assert_eq!(cycle.step(true), None);
            assert_eq!(cycle.tab_up(), None);
            let cards = cycle.preview().unwrap();
            assert_eq!(cards.tabs, ["b", "d", "a", "other"]);
            assert_eq!(cards.selected, selected);
        }
        assert_eq!(cycle.step(false), None);
        assert_eq!(cycle.end().as_deref(), Some("other"));
    }

    #[test]
    fn tab_release_activates_once_and_preserves_order_until_control_goes_up() {
        let mut cycle = cycle(CtrlTabMode::OnTabRelease, false);
        for id in ["other", "d", "a", "b"] {
            assert_eq!(cycle.step(true), None);
            assert!(cycle.preview().is_some());
            assert_eq!(cycle.tab_up().as_deref(), Some(id));
            assert!(cycle.preview().is_none());
            assert_eq!(cycle.tab_up(), None);
        }
        assert_eq!(cycle.end(), None);
    }

    #[test]
    fn a_quick_press_never_shows_the_previews() {
        let mut held = cycle(CtrlTabMode::Preview, true);
        held.step(true);
        assert!(held.preview().is_some() && held.shown().is_none(), "chosen already, not drawn yet");
        held.show();
        assert!(held.shown().is_some(), "held a moment");
        let mut twice = cycle(CtrlTabMode::Preview, true);
        twice.step(true);
        twice.step(true);
        assert_eq!(twice.shown().map(|cards| cards.selected), Some(2.0), "a second press shows them at once");
        let mut taps = cycle(CtrlTabMode::OnTabRelease, true);
        for _ in 0..3 {
            taps.step(true);
            assert!(taps.shown().is_none(), "each tap switches on its own");
            taps.tab_up();
        }
        let mut now = cycle(CtrlTabMode::Immediate, true);
        now.step(true);
        now.show();
        assert!(now.shown().is_none());
    }

    #[test]
    fn releasing_control_before_tab_still_commits_the_pending_selection() {
        let mut cycle = cycle(CtrlTabMode::OnTabRelease, false);
        assert_eq!(cycle.step(false), None);
        assert_eq!(cycle.end().as_deref(), Some("a"));
    }

    #[test]
    fn immediate_mode_does_not_wait_for_key_up_or_new_snapshots() {
        let mut cycle = cycle(CtrlTabMode::Immediate, true);
        assert_eq!(cycle.step(true).as_deref(), Some("d"));
        assert!(cycle.preview().is_none());
        assert_eq!(cycle.step(true).as_deref(), Some("a"));
        assert_eq!(cycle.step(false).as_deref(), Some("d"));
        assert_eq!(cycle.tab_up(), None);
        assert_eq!(cycle.end(), None);
    }

    #[test]
    fn an_open_switcher_tracks_closures_by_id_and_stops_with_one_tab() {
        let mut cycle = cycle(CtrlTabMode::Preview, false);
        cycle.step(true);
        cycle.step(true);
        assert!(cycle.retain(&HashSet::from(["b", "d", "a"])));
        assert_eq!(cycle.selected(), "d");
        assert_eq!(cycle.preview().unwrap().selected, 1.0);
        assert!(cycle.retain(&HashSet::from(["b", "a"])));
        assert_eq!(cycle.selected(), "a");
        assert!(!cycle.retain(&HashSet::from(["b"])));
        let one = snapshot_with(vec![tab("a")], Some("a"));
        assert!(TabCycle::begin(&one, &[], true, CtrlTabMode::Preview).is_none());
    }

    #[test]
    fn a_new_gesture_can_start_before_the_last_activation_is_drawn() {
        let snapshot = snapshot_with(vec![tab("a"), tab("b"), tab("c")], Some("a"));
        let mut history = vec!["a".to_owned()];
        crate::tab_drag::record_activation(&mut history, "b");
        for (recent, next) in [(true, "a"), (false, "c")] {
            let mut cycle = TabCycle::begin(&snapshot, &history, recent, CtrlTabMode::Immediate).unwrap();
            assert_eq!(cycle.step(true).as_deref(), Some(next));
        }
    }

    #[test]
    fn activations_update_history_without_reordering_the_current_gesture() {
        let mut store = BrowserStore::new("w");
        let prefs = ShellPrefs::default();
        let mut snapshot = (*snapshot_with(vec![tab("a"), tab("b"), tab("c")], Some("a"))).clone();
        for active in ["a", "b", "c"] {
            snapshot.revision += 1.0;
            snapshot.active_tab_id = Some(active.into());
            store.accept_snapshot(snapshot.clone(), &prefs);
        }
        store.state.tab_cycle = TabCycle::begin(&snapshot, &store.state.recent_tabs, true, CtrlTabMode::Immediate);
        for id in ["b", "a", "c"] {
            assert_eq!(store.state.tab_cycle.as_mut().unwrap().step(true).as_deref(), Some(id));
            snapshot.revision += 1.0;
            snapshot.active_tab_id = Some(id.into());
            store.accept_snapshot(snapshot.clone(), &prefs);
        }
        assert_eq!(store.state.recent_tabs, ["c", "a", "b"]);
        snapshot.session = "new-session".into();
        store.accept_snapshot(snapshot, &prefs);
        assert!(store.state.tab_cycle.is_none());
        assert_eq!(store.state.recent_tabs, ["c"]);
    }
}

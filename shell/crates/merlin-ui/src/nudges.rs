//! Which buttons a shortcut has moved, and how often: ⌘[ and ⌘] send the
//! arrows off as a click does, ⌘R turns Reload and ⌘T spins the plus.

use std::time::{Duration, Instant};

use merlin_protocol::Tab;
use merlin_theme::motion::duration;

/// A button that answers a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nudged {
    Back,
    Forward,
    Reload,
    NewTab,
}

/// How often each has gone, by click or by key.
#[derive(Debug, Default)]
pub struct Nudges {
    counts: [u64; 4],
    /// A key Chromium or the page may yet take for something else (⌘[ is
    /// also Outdent): it only counts once the tab has set off.
    awaited: Option<Awaited>,
}

#[derive(Debug)]
struct Awaited {
    button: Nudged,
    since: Instant,
    tab: String,
    url: String,
}

/// How long a tab has to set off.
const PATIENCE: Duration = duration::NUDGE_WAIT;

impl Nudges {
    pub fn count(&self, button: Nudged) -> u64 {
        self.counts[button as usize]
    }

    /// It moves now.
    pub fn go(&mut self, button: Nudged) {
        self.counts[button as usize] += 1;
        self.awaited = None;
    }

    /// It moves if `tab` sets off.
    pub fn wait(&mut self, button: Nudged, tab: &Tab, now: Instant) {
        self.awaited = Some(Awaited { button, since: now, tab: tab.id.clone(), url: tab.url.clone() });
    }

    /// Whether the tab awaited has set off, given the one showing now.
    pub fn follow(&mut self, tab: Option<&Tab>, now: Instant) {
        let Some(awaited) = &self.awaited else { return };
        let button = awaited.button;
        match tab.filter(|tab| tab.id == awaited.tab && now.duration_since(awaited.since) < PATIENCE) {
            None => self.awaited = None,
            Some(tab) if tab.loading || (tab.url != awaited.url && button != Nudged::Reload) => self.go(button),
            Some(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_moves_its_button_only_when_the_tab_sets_off() {
        let (mut nudges, now) = (Nudges::default(), Instant::now());
        let mut tab = Tab { id: "1".into(), url: "https://a.test/".into(), ..Default::default() };
        // A page that took ⌘[ for itself goes nowhere.
        nudges.wait(Nudged::Back, &tab, now);
        nudges.follow(Some(&tab), now + PATIENCE);
        assert_eq!((nudges.count(Nudged::Back), nudges.awaited.is_none()), (0, true));
        nudges.wait(Nudged::Back, &tab, now);
        nudges.follow(Some(&tab), now);
        tab.url = "https://b.test/".into();
        nudges.follow(Some(&tab), now + Duration::from_millis(80));
        nudges.follow(Some(&tab), now + Duration::from_millis(90));
        assert_eq!(nudges.count(Nudged::Back), 1, "once");
        // Another tab moving is not this one's.
        nudges.wait(Nudged::Forward, &tab, now);
        nudges.follow(Some(&Tab { id: "2".into(), loading: true, ..Default::default() }), now);
        assert_eq!(nudges.count(Nudged::Forward), 0);
        // Reload keeps its address: it goes as the page starts to load.
        nudges.wait(Nudged::Reload, &tab, now);
        tab.url = "https://b.test/#there".into();
        nudges.follow(Some(&tab), now);
        assert_eq!(nudges.count(Nudged::Reload), 0);
        tab.loading = true;
        nudges.follow(Some(&tab), now);
        assert_eq!(nudges.count(Nudged::Reload), 1);
    }
}

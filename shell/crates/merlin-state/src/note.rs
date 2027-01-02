//! A note over the foot of the page: something was done that can be undone
//! or changed from there. It goes by itself.

use merlin_protocol::HideMode;
use merlin_protocol::types::{HiddenBlock, SiteLook};

/// What a note's button does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteAct {
    /// Brings back this part of a page, or what was hidden last when the
    /// engine didn't say which it was.
    PutBack(Option<HiddenBlock>),
    /// Shows the link rules in Settings.
    EditRules,
    /// Gives a site the look it had, with what was hidden there.
    Restyle(Box<SiteAsItWas>),
    /// Opens this page in a tab.
    Open(String),
}

/// The symbol of a note for a big moment: it comes as a seal, and petals
/// leave it.
pub const SEAL: &str = "checkmark.seal.fill";

/// A site as the person had made it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteAsItWas {
    pub site: String,
    pub look: SiteLook,
    pub hidden: Vec<HiddenBlock>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// Tells notes with the same words apart.
    pub serial: u64,
    pub symbol: &'static str,
    pub text: String,
    pub act: Option<(&'static str, NoteAct)>,
}

/// The notes over the foot of the page, the newest first. Each goes by itself
/// after a while; while the pointer is on them their clocks stand still.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    /// Each with when it goes, in milliseconds, once its clock runs.
    list: Vec<(Note, Option<u64>)>,
    held: Option<u64>,
}

impl Notes {
    /// The oldest makes way for one more.
    pub const MOST: usize = 5;

    pub fn add(&mut self, note: Note) {
        self.list.insert(0, (note, None));
        self.list.truncate(Self::MOST);
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Note> {
        self.list.iter().map(|(note, _)| note)
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn take(&mut self, serial: u64) -> Option<Note> {
        let at = self.list.iter().position(|(note, _)| note.serial == serial)?;
        let taken = self.list.remove(at).0;
        if self.list.is_empty() {
            self.held = None;
        }
        Some(taken)
    }

    /// The pointer is on them.
    pub fn held(&self) -> bool {
        self.held.is_some()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Starts the clocks of those that just came, lets those go whose time is
    /// up, and says how long until the next one's is.
    pub fn tick(&mut self, now: u64, stay: u64) -> Option<u64> {
        let begins = self.held.unwrap_or(now);
        for (_, ends) in &mut self.list {
            ends.get_or_insert(begins + stay);
        }
        if self.held.is_some() {
            return None;
        }
        self.list.retain(|(_, ends)| ends.is_none_or(|ends| ends > now));
        self.list.iter().filter_map(|(_, ends)| *ends).min().map(|ends| ends - now)
    }

    /// The pointer is on them, or has left.
    pub fn hold(&mut self, held: bool, now: u64) {
        if held {
            self.held.get_or_insert(now);
        } else if let Some(since) = self.held.take() {
            for ends in self.list.iter_mut().filter_map(|(_, ends)| ends.as_mut()) {
                *ends += now.saturating_sub(since);
            }
        }
    }

    /// How much of its time the note has left, 1 to 0.
    pub fn left(&self, serial: u64, now: u64, stay: u64) -> f64 {
        let ends = self.list.iter().find(|(note, _)| note.serial == serial).and_then(|(_, ends)| *ends);
        ends.map_or(1.0, |ends| ends.saturating_sub(self.held.unwrap_or(now)) as f64 / stay as f64)
    }
}

/// What changed about hiding parts of pages, from one snapshot to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hiding {
    /// The last one hidden that this window knows of.
    known: Option<i64>,
    /// The last one hidden before the letters came up.
    before: i64,
    on: bool,
}

/// What is to be said about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HideNews {
    /// The letters are over the page: the bar takes the note's place.
    Started,
    /// Hidden from the page's menu.
    Hidden {
        text: String,
        /// The part itself, from an engine that names it.
        block: Option<HiddenBlock>,
    },
    Nothing,
}

impl Hiding {
    pub fn follow(&mut self, next: Option<&HideMode>) -> HideNews {
        let on = next.is_some_and(|hide| hide.on);
        let last = next.and_then(|hide| hide.last.as_ref());
        let serial = last.map_or(0, |last| last.serial);
        // A window opened again says nothing of what it hid before.
        let new = self.known.is_some_and(|known| serial > known);
        let started = on && !self.on;
        if started {
            self.before = serial;
        }
        self.known = Some(self.known.unwrap_or(0).max(serial));
        self.on = on;
        match last {
            _ if started => HideNews::Started,
            Some(last) if new && !on => HideNews::Hidden {
                text: format!("{} is hidden on {}", last.label, last.site),
                block: last.selector.clone().map(|selector| HiddenBlock {
                    site: last.site.clone(),
                    selector,
                    label: last.label.clone(),
                }),
            },
            _ => HideNews::Nothing,
        }
    }

    /// What was hidden since the letters came up, for the bar.
    pub fn just_hidden<'a>(&self, hide: &'a HideMode) -> Option<&'a str> {
        hide.last.as_ref().filter(|last| hide.on && last.serial > self.before).map(|last| last.label.as_str())
    }
}

/// What a link sent somewhere by a rule says: `note` is what the shell
/// answered when it was asked where the link goes.
pub fn routed_text(note: &serde_json::Value) -> Option<String> {
    let part = |key| note.get(key).and_then(serde_json::Value::as_str).filter(|text| !text.is_empty());
    Some(format!("Opened in {}, by your rule for {} links", part("place")?, part("rule")?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use merlin_protocol::LastHidden;

    fn hide(on: bool, serial: i64) -> HideMode {
        let selector = Some(format!("#n{serial}"));
        let last = (serial > 0).then(|| LastHidden { serial, label: "Newsletter".into(), site: "a.test".into(), selector });
        HideMode { on, last }
    }

    #[test]
    fn what_the_menu_hides_is_said_once() {
        let mut hiding = Hiding::default();
        assert_eq!(hiding.follow(None), HideNews::Nothing);
        let said = |serial: i64| HideNews::Hidden {
            text: "Newsletter is hidden on a.test".into(),
            block: Some(HiddenBlock { site: "a.test".into(), selector: format!("#n{serial}"), label: "Newsletter".into() }),
        };
        assert_eq!(hiding.follow(Some(&hide(false, 1))), said(1));
        assert_eq!(hiding.follow(Some(&hide(false, 1))), HideNews::Nothing);
        assert_eq!(hiding.follow(Some(&hide(false, 2))), said(2));
        // Brought back, then nothing left.
        assert_eq!(hiding.follow(None), HideNews::Nothing);
        assert_eq!(hiding.follow(Some(&hide(false, 3))), said(3));
    }

    fn note(serial: u64) -> Note {
        Note { serial, symbol: "eye.slash", text: String::new(), act: None }
    }

    fn serials(notes: &Notes) -> Vec<u64> {
        notes.iter().map(|note| note.serial).collect()
    }

    #[test]
    fn notes_go_one_by_one_when_their_time_is_up() {
        let mut notes = Notes::default();
        assert_eq!(notes.tick(0, 6000), None);
        notes.add(note(1));
        assert_eq!(notes.tick(1000, 6000), Some(6000));
        notes.add(note(2));
        assert_eq!(notes.tick(3000, 6000), Some(4000));
        assert_eq!((serials(&notes), notes.left(1, 4000, 6000), notes.left(2, 6000, 6000)), (vec![2, 1], 0.5, 0.5));
        assert_eq!(notes.tick(7000, 6000), Some(2000));
        assert_eq!(serials(&notes), [2]);
        assert_eq!(notes.tick(9000, 6000), None);
        assert!(notes.is_empty());
    }

    #[test]
    fn their_clocks_stand_still_under_the_pointer() {
        let mut notes = Notes::default();
        notes.add(note(1));
        notes.tick(0, 6000);
        notes.hold(true, 2000);
        assert_eq!(notes.tick(9000, 6000), None, "nothing to wait for");
        notes.add(note(2));
        notes.tick(9000, 6000);
        assert_eq!((notes.left(1, 9000, 6000) * 6.0).round(), 4.0);
        assert_eq!(notes.left(2, 9000, 6000), 1.0);
        notes.hold(false, 10_000);
        assert_eq!(notes.tick(10_000, 6000), Some(4000));
        assert_eq!(notes.take(1).map(|note| note.serial), Some(1));
        assert_eq!(notes.tick(10_000, 6000), Some(6000), "it has all its time yet");
        notes.hold(true, 11_000);
        notes.take(2);
        assert!(!notes.held(), "nothing is left to point at");
    }

    #[test]
    fn the_oldest_makes_way_for_a_sixth() {
        let mut notes = Notes::default();
        (1..=6).for_each(|serial| notes.add(note(serial)));
        assert_eq!(serials(&notes), [6, 5, 4, 3, 2]);
    }

    #[test]
    fn a_window_first_heard_of_says_nothing_of_the_past() {
        let mut hiding = Hiding::default();
        assert_eq!(hiding.follow(Some(&hide(false, 4))), HideNews::Nothing);
    }

    #[test]
    fn the_bar_names_only_what_went_since_it_came() {
        let mut hiding = Hiding::default();
        hiding.follow(Some(&hide(false, 1)));
        assert_eq!(hiding.follow(Some(&hide(true, 1))), HideNews::Started);
        assert_eq!(hiding.just_hidden(&hide(true, 1)), None);
        assert_eq!(hiding.follow(Some(&hide(true, 2))), HideNews::Nothing);
        assert_eq!(hiding.just_hidden(&hide(true, 2)), Some("Newsletter"));
        // Leaving says nothing: the person saw it go.
        assert_eq!(hiding.follow(Some(&hide(false, 2))), HideNews::Nothing);
    }

    #[test]
    fn a_routed_link_says_where_and_why() {
        let note = serde_json::json!({ "place": "Work", "rule": "Slack" });
        assert_eq!(routed_text(&note).as_deref(), Some("Opened in Work, by your rule for Slack links"));
        assert_eq!(routed_text(&serde_json::json!({})), None);
    }
}

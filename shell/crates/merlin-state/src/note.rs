//! A note over the foot of the page: something was done that can be undone
//! or changed from there. It goes by itself.

use merlin_protocol::HideMode;
use merlin_protocol::types::{HiddenBlock, SiteLook};

/// What a note's button does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteAct {
    /// Brings back what was hidden last.
    PutBack,
    /// Shows the link rules in Settings.
    EditRules,
    /// Gives a site the look it had, with what was hidden there.
    Restyle(Box<SiteAsItWas>),
}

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
            Some(last) if new && !on => HideNews::Hidden { text: format!("{} is hidden on {}", last.label, last.site) },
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
        let last = (serial > 0).then(|| LastHidden { serial, label: "Newsletter".into(), site: "a.test".into() });
        HideMode { on, last }
    }

    #[test]
    fn what_the_menu_hides_is_said_once() {
        let mut hiding = Hiding::default();
        assert_eq!(hiding.follow(None), HideNews::Nothing);
        let said = HideNews::Hidden { text: "Newsletter is hidden on a.test".into() };
        assert_eq!(hiding.follow(Some(&hide(false, 1))), said);
        assert_eq!(hiding.follow(Some(&hide(false, 1))), HideNews::Nothing);
        assert_eq!(hiding.follow(Some(&hide(false, 2))), said);
        // Brought back, then nothing left.
        assert_eq!(hiding.follow(None), HideNews::Nothing);
        assert_eq!(hiding.follow(Some(&hide(false, 3))), said);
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

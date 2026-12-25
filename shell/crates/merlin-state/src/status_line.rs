//! What the status line says: Merlin's key mode and the keys typed so far,
//! the keys that can follow, and briefly a command's result.

use merlin_protocol::{Modal, WhichKey};

use crate::store::StatusMessage;

#[derive(Clone, Debug, PartialEq)]
pub struct StatusLine {
    /// The key mode, unless it is Normal with nothing typed.
    pub mode: Option<String>,
    pub pending: String,
    /// The keys that can follow and what each does.
    pub next: Vec<WhichKey>,
    pub message: Option<StatusMessage>,
}

impl StatusLine {
    /// `None` when there is nothing to say.
    pub fn of(modal: &Modal, message: Option<&StatusMessage>) -> Option<Self> {
        let next = modal.which_key.clone().unwrap_or_default();
        let show_mode = modal.mode != "Normal" || !modal.pending.is_empty() || !next.is_empty();
        (show_mode || message.is_some()).then(|| Self {
            mode: show_mode.then(|| modal.mode.clone()),
            pending: modal.pending.clone(),
            next,
            message: message.cloned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modal(mode: &str, pending: &str) -> Modal {
        Modal { mode: mode.into(), pending: pending.into(), ..Default::default() }
    }

    #[test]
    fn it_shows_only_with_something_to_say() {
        assert_eq!(StatusLine::of(&modal("Normal", ""), None), None);
        assert_eq!(StatusLine::of(&modal("Insert", ""), None).unwrap().mode.as_deref(), Some("Insert"));
        let typing = StatusLine::of(&modal("Normal", "g"), None).unwrap();
        assert_eq!((typing.mode.as_deref(), typing.pending.as_str()), (Some("Normal"), "g"));
    }

    #[test]
    fn a_message_comes_without_the_mode() {
        let message = StatusMessage { serial: 1, text: "No match".into(), is_error: true };
        let line = StatusLine::of(&modal("Normal", ""), Some(&message)).unwrap();
        assert_eq!((line.mode, line.message), (None, Some(message)));
    }

    #[test]
    fn it_lists_the_keys_that_can_follow() {
        let next = vec![WhichKey { keys: "g".into(), description: "Top of page".into() }];
        let line = StatusLine::of(&Modal { which_key: Some(next.clone()), ..modal("Normal", "g") }, None).unwrap();
        assert_eq!(line.next, next);
    }
}

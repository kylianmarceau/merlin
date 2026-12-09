//! How a browser prompt is labelled (`lib/prompts.ts`): plain data in,
//! plain data out.

use merlin_protocol::vocabulary::Security;
use merlin_protocol::{Prompt, PromptKind};

use crate::security::security_badge;

/// The parts of a browser prompt these helpers read.
#[derive(Clone, Copy, Debug)]
pub struct PromptFacts<'a> {
    pub kind: PromptKind,
    pub origin: &'a str,
    pub title: &'a str,
    pub security: Option<Security>,
}

impl<'a> From<&'a Prompt> for PromptFacts<'a> {
    fn from(prompt: &'a Prompt) -> Self {
        Self { kind: prompt.kind, origin: &prompt.origin, title: &prompt.title, security: prompt.security }
    }
}

/// The symbol a prompt leads with, from what native code says it is.
pub fn prompt_icon(prompt: PromptFacts) -> &'static str {
    // Site information leads with the same badge as the address field.
    if prompt.security.is_some() {
        return security_badge(prompt.security).icon;
    }
    match prompt.kind {
        PromptKind::Permission => return "hand.raised",
        PromptKind::SignIn => return "key",
        _ => {}
    }
    let title = prompt.title.to_lowercase();
    if prompt.origin == "Translate" || title.contains("translat") {
        "character.bubble"
    } else if title.contains("password") {
        "key"
    } else if title.contains("card") {
        "creditcard"
    } else if title.contains("address") {
        "mappin.and.ellipse"
    } else if title.contains("bookmark") {
        "bookmark.fill"
    } else if title.contains("app") {
        "arrow.up.forward.app"
    } else {
        "bell.badge"
    }
}

/// A short name for a waiting request, shown on its toolbar chip.
pub fn prompt_chip_label(prompt: PromptFacts) -> &'static str {
    match prompt.kind {
        PromptKind::Permission => return "Permission",
        PromptKind::SignIn => return "Sign in",
        _ => {}
    }
    if prompt.origin == "Translate" {
        return "Translate";
    }
    let title = prompt.title.to_lowercase();
    if title.contains("password") {
        "Password"
    } else if title.contains("card") || title.contains("address") {
        "Autofill"
    } else {
        "Request"
    }
}

/// The answer that only puts a site question away (Done, Not now, Cancel),
/// given when it is closed by Escape or a press outside it; `None` when the
/// question has none and must be answered.
pub fn light_dismiss_action<'a>(actions: impl IntoIterator<Item = &'a str> + Clone) -> Option<&'static str> {
    ["done", "dismiss", "cancel"].into_iter().find(|id| actions.clone().into_iter().any(|action| action == *id))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: PromptFacts =
        PromptFacts { kind: PromptKind::Confirm, origin: "Merlin", title: "Save password?", security: None };

    #[test]
    fn prompts_lead_with_a_symbol_for_what_they_ask() {
        assert_eq!(prompt_icon(BASE), "key");
        assert_eq!(prompt_icon(PromptFacts { kind: PromptKind::Permission, title: "Site permission", ..BASE }), "hand.raised");
        assert_eq!(prompt_icon(PromptFacts { security: Some(Security::Secure), title: "About this site", ..BASE }), "lock");
        assert_eq!(prompt_icon(PromptFacts { origin: "Translate", title: "Translate this page?", ..BASE }), "character.bubble");
        assert_eq!(prompt_chip_label(PromptFacts { kind: PromptKind::Permission, ..BASE }), "Permission");
        assert_eq!(prompt_chip_label(BASE), "Password");
        assert_eq!(prompt_icon(PromptFacts { kind: PromptKind::SignIn, title: "Sign in", ..BASE }), "key");
        assert_eq!(prompt_chip_label(PromptFacts { kind: PromptKind::SignIn, title: "Sign in", ..BASE }), "Sign in");
    }

    #[test]
    fn site_information_leads_with_the_address_fields_badge() {
        let site = PromptFacts { kind: PromptKind::Alert, origin: "evil.test", title: "About this site", security: None };
        assert_eq!(prompt_icon(PromptFacts { security: Some(Security::Dangerous), ..site }), "exclamationmark.octagon");
        assert_eq!(prompt_icon(PromptFacts { security: Some(Security::Pending), ..site }), "info.circle");
        assert_eq!(prompt_icon(PromptFacts { security: Some(Security::Secure), ..site }), "lock");
    }

    #[test]
    fn a_site_question_closed_by_escape_or_a_press_outside_gets_its_quiet_answer() {
        assert_eq!(light_dismiss_action(["blocking", "settings", "forget", "done"]), Some("done"));
        assert_eq!(light_dismiss_action(["allow", "block", "dismiss"]), Some("dismiss"));
        assert_eq!(light_dismiss_action(["never", "dismiss", "translate"]), Some("dismiss"));
        assert_eq!(light_dismiss_action(["cancel", "close"]), Some("cancel"));
        assert_eq!(light_dismiss_action(["allow", "block"]), None);
    }
}

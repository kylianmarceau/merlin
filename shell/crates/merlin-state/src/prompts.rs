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
    pub message: &'a str,
    pub security: Option<Security>,
}

impl<'a> From<&'a Prompt> for PromptFacts<'a> {
    fn from(prompt: &'a Prompt) -> Self {
        Self {
            kind: prompt.kind,
            origin: &prompt.origin,
            title: &prompt.title,
            message: &prompt.message,
            security: prompt.security,
        }
    }
}

/// The symbol a prompt leads with, from what native code says it is.
pub fn prompt_icon(prompt: PromptFacts) -> &'static str {
    // Site information leads with the same badge as the address field.
    if prompt.security.is_some() {
        return security_badge(prompt.security).icon;
    }
    match prompt.kind {
        PromptKind::Permission => return asked_for(prompt.message).symbol,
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

/// What a site asks to be allowed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// What it is about.
    pub symbol: &'static str,
    /// The end of the sentence that begins with the site: "wants to know
    /// your location".
    pub wants: String,
    /// What else there is to know: whose page the site is in.
    pub note: Option<String>,
}

/// A symbol for what is named in Chromium's words for a permission.
const ASKED: &[(&str, &str)] = &[
    ("notification", "bell"),
    ("location", "mappin"),
    ("camera position", "cube.transparent"),
    ("virtual reality", "cube.transparent"),
    ("camera", "video"),
    ("microphone", "mic"),
    ("clipboard", "doc.on.clipboard"),
    ("multiple files", "arrow.down.to.line"),
    ("store files", "internaldrive"),
    ("edit files", "folder"),
    ("fonts", "textformat"),
    ("midi", "pianokeys"),
    ("your mouse", "cursorarrow"),
    ("keyboard", "keyboard"),
    ("local network", "network"),
    ("on this device", "macwindow"),
    ("displays", "macwindow.on.rectangle"),
    ("shared tab", "macwindow.on.rectangle"),
    ("sensors", "gyroscope"),
    ("actively using", "clock"),
    ("web apps", "square.and.arrow.down"),
    ("printers", "printer"),
];

/// Reads what Chromium says a site asks for, one permission a line ("Know
/// your location"), as the end of one sentence. It names the devices of
/// every kind there are; a person has the one in mind.
pub fn asked_for(message: &str) -> Asked {
    let (notes, asks): (Vec<&str>, Vec<&str>) =
        message.lines().map(str::trim).filter(|line| !line.is_empty()).partition(|line| line.starts_with("Embedded by "));
    let all = message.to_lowercase();
    let named = |word: &str| all.contains(word);
    let symbol = ASKED.iter().find(|(word, _)| named(word)).map_or("hand.raised", |(_, symbol)| *symbol);
    let mut phrases: Vec<String> = asks.into_iter().map(phrase).collect();
    // "use your camera and use your microphone" says the same twice.
    const USE: &str = "use your ";
    if phrases.len() > 1 && phrases.iter().all(|phrase| phrase.starts_with(USE)) {
        phrases[1..].iter_mut().for_each(|phrase| *phrase = phrase[USE.len()..].to_owned());
    }
    let wants = match phrases.split_last() {
        None => "is asking for permission".to_owned(),
        Some((last, [])) => format!("wants to {last}"),
        Some((last, first)) => format!("wants to {} and {last}", first.join(", ")),
    };
    let note = (!notes.is_empty()).then(|| notes.join("\n"));
    Asked { symbol, wants, note }
}

/// One of Chromium's lines, in the middle of a sentence.
fn phrase(line: &str) -> String {
    let mut line = line.trim_end_matches('.').to_owned();
    for (theirs, ours) in
        [("Use your cameras", "Use your camera"), ("Use your microphones", "Use your microphone"), (" & ", " and ")]
    {
        line = line.replace(theirs, ours);
    }
    // How near it is told comes at the end, in brackets.
    for how in ["precise", "approximate"] {
        if let Some(start) = line.strip_suffix(&format!("your location ({how} location)")) {
            line = format!("{start}your {how} location");
        }
    }
    let mut letters = line.chars();
    match (letters.next(), letters.clone().next()) {
        (Some(first), Some(next)) if !next.is_uppercase() => first.to_lowercase().chain(letters).collect(),
        _ => line,
    }
}

/// A site as a question names it: in full, and without the scheme only when
/// it is the secure one. A page with no address of its own is "This page".
pub fn asker(origin: &str) -> String {
    match origin.strip_prefix("https://").unwrap_or(origin) {
        "" | "null" => "This page".to_owned(),
        site => site.to_owned(),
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
        PromptFacts { kind: PromptKind::Confirm, origin: "Merlin", title: "Save password?", message: "", security: None };

    #[test]
    fn prompts_lead_with_a_symbol_for_what_they_ask() {
        assert_eq!(prompt_icon(BASE), "key");
        let asks = PromptFacts { kind: PromptKind::Permission, title: "Site permission", ..BASE };
        assert_eq!(prompt_icon(asks), "hand.raised");
        assert_eq!(prompt_icon(PromptFacts { message: "Show notifications", ..asks }), "bell");
        assert_eq!(prompt_icon(PromptFacts { security: Some(Security::Secure), title: "About this site", ..BASE }), "lock");
        assert_eq!(prompt_icon(PromptFacts { origin: "Translate", title: "Translate this page?", ..BASE }), "character.bubble");
        assert_eq!(prompt_chip_label(PromptFacts { kind: PromptKind::Permission, ..BASE }), "Permission");
        assert_eq!(prompt_chip_label(BASE), "Password");
        assert_eq!(prompt_icon(PromptFacts { kind: PromptKind::SignIn, title: "Sign in", ..BASE }), "key");
        assert_eq!(prompt_chip_label(PromptFacts { kind: PromptKind::SignIn, title: "Sign in", ..BASE }), "Sign in");
    }

    #[test]
    fn a_permission_reads_as_the_end_of_a_sentence() {
        for (message, symbol, wants) in [
            ("Know your location", "mappin", "wants to know your location"),
            ("Know your location (precise location)", "mappin", "wants to know your precise location"),
            ("Know your location (approximate location)", "mappin", "wants to know your approximate location"),
            ("Show notifications", "bell", "wants to show notifications"),
            ("Use your cameras", "video", "wants to use your camera"),
            ("Use your microphones", "mic", "wants to use your microphone"),
            ("Use your cameras\nUse your microphones", "video", "wants to use your camera and microphone"),
            ("Use & move your camera", "video", "wants to use and move your camera"),
            ("Use your microphones\nKnow your location", "mappin", "wants to use your microphone and know your location"),
            (
                "See text and images copied to the clipboard",
                "doc.on.clipboard",
                "wants to see text and images copied to the clipboard",
            ),
            (
                "Create a 3D map of your surroundings and track camera position",
                "cube.transparent",
                "wants to create a 3D map of your surroundings and track camera position",
            ),
            ("Access cookies and site data.", "hand.raised", "wants to access cookies and site data"),
            ("", "hand.raised", "is asking for permission"),
        ] {
            let asked = asked_for(message);
            assert_eq!((asked.symbol, asked.wants.as_str(), asked.note), (symbol, wants, None), "{message}");
        }
        let embedded = asked_for("Use your cameras\nEmbedded by https://tide.example");
        assert_eq!(embedded.wants, "wants to use your camera");
        assert_eq!(embedded.note.as_deref(), Some("Embedded by https://tide.example"));
    }

    #[test]
    fn a_question_names_the_whole_site_and_says_when_it_is_not_secure() {
        assert_eq!(asker("https://www.skylark.example"), "www.skylark.example");
        assert_eq!(asker("https://skylark.example:8443"), "skylark.example:8443");
        assert_eq!(asker("http://skylark.example"), "http://skylark.example");
        assert_eq!(asker("null"), "This page");
        assert_eq!(asker(""), "This page");
    }

    #[test]
    fn site_information_leads_with_the_address_fields_badge() {
        let site =
            PromptFacts { kind: PromptKind::Alert, origin: "evil.test", title: "About this site", message: "", security: None };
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

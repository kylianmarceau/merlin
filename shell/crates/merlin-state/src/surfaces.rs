//! Which overlays a window shows (`state/surfaces.ts`). Browser decisions
//! (permission, password and page prompts) are never covered by the shell's
//! own panels or popovers, and only one popover is open at a time: site
//! questions beat page and window dialogs, which beat the command menu,
//! which beats the shell's popovers.

use merlin_protocol::{Prompt, PromptAnchor, PromptKind, Snapshot};

use crate::store::{Panel, PopoverName};

/// How a browser question shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptAs {
    /// Beside the address.
    Popover,
    Dialog,
}

/// The popover layer's occupant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopoverLayer {
    Shell(PopoverName),
    ExtensionPopup,
}

/// `Overlays`.
#[derive(Clone, Debug, PartialEq)]
pub struct Overlays<'a> {
    /// The browser's current decision.
    pub prompt: Option<(&'a Prompt, PromptAs)>,
    /// Merlin's command menu.
    pub palette: bool,
    /// A full sheet or the command dialog.
    pub panel: Option<Panel>,
    pub popover: Option<PopoverLayer>,
}

/// Site questions sit beside the address; page and window ones are dialogs.
pub fn prompt_presentation(prompt: &Prompt) -> PromptAs {
    if prompt.anchor == Some(PromptAnchor::Site) && prompt.kind != PromptKind::BeforeUnload {
        PromptAs::Popover
    } else {
        PromptAs::Dialog
    }
}

pub fn overlays<'a>(
    snapshot: &'a Snapshot,
    panel: Option<Panel>,
    popover: Option<PopoverName>,
    revealed_prompt_id: Option<&str>,
) -> Overlays<'a> {
    let shown = snapshot.prompt.as_ref().filter(|p| !p.quiet.unwrap_or(false) || Some(p.id.as_str()) == revealed_prompt_id);
    let prompt = shown.map(|p| (p, prompt_presentation(p)));
    // A browser question is answered before the command menu returns.
    let palette = snapshot.modal.palette.as_ref().is_some_and(|p| p.visible) && prompt.is_none();
    let popover = if prompt.is_none() && !palette {
        if snapshot.extension_popup.is_some() { Some(PopoverLayer::ExtensionPopup) } else { popover.map(PopoverLayer::Shell) }
    } else {
        None
    };
    Overlays { prompt, palette, panel, popover }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::snapshot_value;
    use merlin_protocol::{CommandPalette, Emphasis, ExtensionPopup, PromptAction};

    fn permission() -> Prompt {
        Prompt {
            id: "native-request".into(),
            kind: PromptKind::Permission,
            anchor: Some(PromptAnchor::Site),
            origin: "https://example.com".into(),
            title: "Site permission".into(),
            message: "Use your camera".into(),
            hidden: None,
            actions: vec![PromptAction { id: "deny".into(), label: "Block".into(), emphasis: Emphasis::Normal }],
            quiet: None,
            can_suppress: None,
            input: None,
            secret: None,
            failed: None,
            security: None,
            protection: None,
        }
    }

    fn state() -> Snapshot {
        let mut s = snapshot_value();
        s.modal.palette = Some(CommandPalette {
            visible: true,
            prompt: "Commands".into(),
            placeholder: String::new(),
            text: String::new(),
            rows: vec![],
            selected: -1.0,
            error: String::new(),
            status: String::new(),
        });
        s.prompt = Some(permission());
        s
    }

    fn idle() -> Snapshot {
        let mut s = state();
        s.prompt = None;
        s.modal.palette = None;
        s
    }

    #[test]
    fn site_questions_are_popovers_and_page_and_window_questions_are_dialogs() {
        assert_eq!(prompt_presentation(&permission()), PromptAs::Popover);
        let page = Prompt { anchor: Some(PromptAnchor::Page), kind: PromptKind::Alert, ..permission() };
        assert_eq!(prompt_presentation(&page), PromptAs::Dialog);
        assert_eq!(prompt_presentation(&Prompt { anchor: None, ..permission() }), PromptAs::Dialog);
        assert_eq!(prompt_presentation(&Prompt { kind: PromptKind::BeforeUnload, ..permission() }), PromptAs::Dialog);
    }

    #[test]
    fn a_browser_prompt_takes_the_popover_layer_and_stays_above_settings() {
        let s = state();
        let o = overlays(&s, Some(Panel::Settings), Some(PopoverName::Extensions), None);
        assert_eq!(o.prompt.map(|p| p.1), Some(PromptAs::Popover));
        assert_eq!(o.popover, None);
        assert_eq!(o.panel, Some(Panel::Settings));
        assert!(!o.palette);
    }

    #[test]
    fn a_page_dialog_hides_the_command_menu_and_a_site_popover_does_too() {
        let mut s = state();
        s.prompt = Some(Prompt { anchor: Some(PromptAnchor::Page), kind: PromptKind::Confirm, ..permission() });
        let dialog = overlays(&s, None, None, None);
        assert_eq!(dialog.prompt.map(|p| p.1), Some(PromptAs::Dialog));
        assert!(!dialog.palette);
    }

    #[test]
    fn quiet_requests_wait_for_an_explicit_reveal() {
        let mut quiet = state();
        quiet.prompt = Some(Prompt { quiet: Some(true), ..permission() });
        assert!(overlays(&quiet, None, None, None).prompt.is_none());
        assert!(overlays(&quiet, None, None, None).palette);
        assert_eq!(overlays(&quiet, None, None, Some("native-request")).prompt.unwrap().0.id, "native-request");
        assert!(overlays(&quiet, None, None, Some("stale-request")).prompt.is_none());
    }

    #[test]
    fn one_popover_at_a_time_and_an_extension_popup_replaces_the_list_it_came_from() {
        let s = idle();
        assert_eq!(
            overlays(&s, None, Some(PopoverName::Extensions), None).popover,
            Some(PopoverLayer::Shell(PopoverName::Extensions))
        );
        let mut popup = idle();
        popup.extension_popup =
            Some(ExtensionPopup { extension_id: "e".into(), name: "E".into(), width: 300.0, height: 200.0, ready: true });
        assert_eq!(overlays(&popup, None, Some(PopoverName::Extensions), None).popover, Some(PopoverLayer::ExtensionPopup));
    }
}

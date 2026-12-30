//! Settings › General › Translation: when it is offered, the language to read
//! in, what was chosen from the pill's menu, and the languages kept here.

use gpui::{AnyElement, App, ElementId, SharedString, Window, prelude::*};
use merlin_state::prefs::{ShellPrefs, SimpleKey};
use merlin_state::translation::{TranslationRules, language, language_name, megabytes};
use merlin_ui::button::{Button, ButtonSize, IconButton, IconButtonSize};
use merlin_ui::controls::PopUp;
use merlin_ui::overlay::FormRow;
use merlin_ui::tooltip::TooltipSpec;

use crate::settings::{Pane, row_id, toggle_row};
use crate::translate::change_rules;
use crate::translator;

/// The languages kept on this Mac and their size, read when Settings opens.
pub type Kept = Option<(Vec<&'static str>, u64)>;

pub fn group(pane: &Pane, prefs: &ShellPrefs, window: &mut Window, cx: &mut App) -> AnyElement {
    let mut rows = vec![
        toggle_row(
            pane,
            "Offer to translate pages",
            Some("Those in a language you don’t read. It is done on this Mac: nothing you read is sent anywhere.".into()),
            prefs.offer_translation,
            false,
            |on, cx| crate::prefs::set(cx, SimpleKey::offer_translation, |prefs| prefs.offer_translation = on),
        ),
        target(pane, &prefs.translation, cx),
    ];
    let rules = &prefs.translation;
    let name = |code: &String| language_name(code).to_owned();
    rows.extend(rules.always.iter().map(|code| {
        let gone = code.clone();
        chosen(name(code), "Always translated", move |rules| rules.set_always(&gone, false))
    }));
    rows.extend(rules.never.iter().map(|code| {
        let gone = code.clone();
        chosen(name(code), "Never offered", move |rules| rules.set_never(&gone, false))
    }));
    rows.extend(rules.sites.iter().map(|site| {
        let gone = site.clone();
        chosen(site.clone(), "Never offered there", move |rules| rules.set_site(&gone, false))
    }));
    rows.extend(kept(pane, cx));
    pane.group("translation", Some("Translation"), None, rows, window, cx)
}

fn target(pane: &Pane, rules: &TranslationRules, cx: &mut App) -> AnyElement {
    let title = "Translate pages into";
    let models = translator::models(cx);
    let own = models.as_ref().map(|models| {
        let own = TranslationRules::default().target(&merlin_macos::system::preferred_languages(), models);
        (SharedString::default(), SharedString::from(format!("Your Mac’s language ({})", language_name(own))))
    });
    let others = models.iter().flat_map(|models| models.targets()).map(|(code, name)| (code.into(), name.into()));
    let options = own.into_iter().chain(others).collect();
    let popup = PopUp::new("settings-translate-to", title, rules.to.clone().unwrap_or_default(), options);
    FormRow::new(row_id(title), title)
        .lit(pane.lit(title))
        .control(popup.on_change(|code, _, cx| change_rules(cx, |rules| rules.to = language(&code).map(str::to_owned))))
        .into_any_element()
}

/// Something chosen from the pill's menu, to take back.
fn chosen(title: String, says: &'static str, undo: impl Fn(&mut TranslationRules) + 'static) -> AnyElement {
    let id = |part: &str| ElementId::Name(format!("settings-translation-{part}-{title}").into());
    let remove = IconButton::new(id("remove"), format!("Remove {title}"), "xmark")
        .size(IconButtonSize::Small)
        .tip(Some(TooltipSpec::new("Remove")))
        .on_click(move |_, _, cx| change_rules(cx, &undo));
    FormRow::new(id("row"), title.clone()).detail(says).control(remove).into_any_element()
}

/// The languages kept here, when there are any.
fn kept(pane: &Pane, cx: &mut App) -> Option<AnyElement> {
    let known = pane.data.read(cx).translations.clone();
    let (languages, bytes) = known.unwrap_or_else(|| {
        let found = translator::kept_languages();
        pane.data.update(cx, |data, _| data.translations = Some(found.clone()));
        found
    });
    if languages.is_empty() {
        return None;
    }
    let title = "Languages on this Mac";
    let names: Vec<&str> = languages.iter().map(|code| language_name(code)).collect();
    let data = pane.data.clone();
    let remove = Button::new("settings-translation-forget", "Remove").size(ButtonSize::Small).on_click(move |_, _, cx| {
        translator::forget_languages(cx);
        data.update(cx, |data, cx| {
            data.translations = Some(translator::kept_languages());
            cx.notify();
        });
    });
    let says = format!("{}. {} MB, downloaded again when a page needs one.", names.join(", "), megabytes(bytes));
    Some(FormRow::new(row_id(title), title).lit(pane.lit(title)).detail(says).control(remove).into_any_element())
}

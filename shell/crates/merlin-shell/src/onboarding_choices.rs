//! Commit the reviewed first-run choices through the same APIs as Settings.
//! Opening tabs comes last, after all fallible settings writes have succeeded.

use std::rc::Rc;

use gpui::{AsyncApp, Entity};
use merlin_protocol::calls::OptionValue;
use merlin_protocol::vocabulary::{BooleanOption, PreferenceKey};
use merlin_protocol::{Answer, Call, Request};
use merlin_state::onboarding::{Choices, engine_change};
use merlin_state::prefs::SimpleKey;
use merlin_theme::palette::{ACCENTS, accent_label};
use serde_json::{Value, json};

use crate::engine::Engine;
use crate::model::WindowModel;

async fn ask(engine: &Rc<Engine>, request: Request, cx: &mut AsyncApp) -> Result<Answer, String> {
    cx.update(|cx| engine.request(&request, cx)).await.map_err(|error| error.0)
}

pub async fn apply(model: &Entity<WindowModel>, choices: &Value, cx: &mut AsyncApp) -> Result<(), String> {
    let choices = Choices::parse(choices)?;
    // The Settings labels Sage and Ember still have the original fern and iris IDs.
    let accent = ACCENTS.into_iter().find(|&id| accent_label(id) == choices.color).ok_or("Choose a Space colour.")?;
    let engine = cx.update(|cx| model.read(cx).engine().clone());
    let Answer::Snapshot(initial) = engine
        .call(&Call::WindowSnapshot { tab_updates: false, tab_splices: false, tab_ranges: false })
        .map_err(|error| error.0)?
    else {
        return Err("Merlin couldn’t read the browser window.".into());
    };
    if initial.private || !initial.onboarding {
        return Err("Setup is not open in this window.".into());
    }
    let Answer::Preferences(now) = ask(&engine, Request::SettingsGet {}, cx).await? else {
        return Err("Merlin couldn’t read the browser settings.".into());
    };
    let search = engine_change(choices.engine, &now.engines, &now.engine, now.engine_managed)?;

    // Modal browsing lives in config.toml. Let the engine merge just this
    // option and reload the file, preserving unrelated bindings and comments.
    if initial.modal.modal_browsing != Some(choices.modal) {
        let option = OptionValue::Boolean { name: BooleanOption::ModalBrowsing, value: choices.modal };
        match ask(&engine, Request::SettingsSetOption(option), cx).await? {
            Answer::Text(error) if error.is_empty() => {}
            Answer::Text(error) => return Err(error),
            _ => return Err("Merlin couldn’t save the Vim keys setting.".into()),
        }
    }

    let changes = [
        (PreferenceKey::Engine, search.map(Value::from)),
        (PreferenceKey::Tabs, (now.tabs != choices.tabs).then(|| Value::from(choices.tabs))),
        (PreferenceKey::Startup, (now.startup != choices.startup).then(|| Value::from(choices.startup))),
        (PreferenceKey::Adblock, (now.adblock.enabled != choices.block).then_some(Value::Bool(choices.block))),
        (PreferenceKey::AdblockUpdates, (now.adblock.automatic != choices.filters).then_some(Value::Bool(choices.filters))),
    ];
    for (key, value) in changes {
        if let Some(value) = value {
            ask(&engine, Request::SettingsSet { key, value }, cx).await?;
        }
    }

    let mut look = initial.appearance;
    look.mode = choices.mode;
    look.accent = accent;
    if look != initial.appearance {
        engine.call(&Call::AppearanceSet(look)).map_err(|error| error.0)?;
    }
    let pins = cx.update(|cx| {
        crate::prefs::set(cx, SimpleKey::new_tab_design, |p| p.new_tab_design = choices.design);
        crate::prefs::set(cx, SimpleKey::update_checks, |p| p.update_checks = choices.updates);
        // The batch handles open URLs. Keep retries idempotent even when
        // an earlier pin has since redirected to a sign-in page.
        let homes = &model.read(cx).state().pinned_homes;
        choices
            .pins
            .into_iter()
            .filter(|url| !homes.values().any(|home| home.url == *url))
            .map(|url| json!({"url":url, "pinned":true}))
            .collect::<Vec<_>>()
    });
    if !pins.is_empty() {
        crate::onboarding_import::batch(&engine, "tabs", &pins)?;
    }
    Ok(())
}

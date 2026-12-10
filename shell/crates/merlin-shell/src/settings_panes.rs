//! Settings' larger sections: General, Appearance and the config file.
//! Each is ported in its own step; until then the section is empty.

use gpui::{AnyElement, App, Entity, Window, div, prelude::*};
use merlin_protocol::Request;
use merlin_protocol::validate::Answer;
use merlin_theme::tokens::{geometry, radius, space};
use merlin_ui::button::{Button, ButtonVariant};
use merlin_ui::feedback::{NoticeTone, notice, shake};
use merlin_ui::field::{Field, TextField};
use merlin_ui::overlay::section_header;
use merlin_ui::style::{pt, theme};

use crate::settings::{Pane, ask, load_config};

pub fn general(_pane: &Pane, _window: &mut Window, _cx: &mut App) -> Vec<AnyElement> {
    Vec::new()
}

pub fn appearance(_pane: &Pane, _window: &mut Window, _cx: &mut App) -> Vec<AnyElement> {
    Vec::new()
}

/// The config file in an editor (`ConfigEditor`): Save and Reload names
/// the version it was edited from and is refused if the file changed since;
/// a file that doesn't parse shakes the editor, every time.
pub fn config(pane: &Pane, field: &Entity<TextField>, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let theme = theme(cx).settings();
    let (file, error, result, refused, busy, action_error) = {
        let d = pane.data.read(cx);
        (d.config.clone(), d.config_error.clone(), d.config_result.clone(), d.config_refused, d.busy, d.action_error.clone())
    };
    if file.is_none() && error.is_none() {
        let (data, model, field) = (pane.data.clone(), pane.model.clone(), field.clone());
        cx.defer(move |cx| {
            if data.read(cx).config.is_none() && data.read(cx).config_error.is_none() {
                // Asked once: a stand-in until the answer comes.
                data.update(cx, |d, _| d.config_error = Some(String::new()));
                load_config(&data, &model, &field, cx);
            }
        });
    }
    let text = field.read(cx).text().to_owned();
    let dirty = file.as_ref().is_some_and(|f| f.text != text);
    let loaded = file.is_some();
    field.update(cx, |f, cx| f.set_editable(loaded && !busy, cx));
    let (revert_data, revert_model, revert_field) = (pane.data.clone(), pane.model.clone(), field.clone());
    let (save_data, save_model, save_field) = (pane.data.clone(), pane.model.clone(), field.clone());
    let revision = file.as_ref().map(|f| f.revision.clone()).unwrap_or_default();
    let buttons = div()
        .flex()
        .flex_row()
        .gap(pt(space::SM))
        .child(Button::new("settings-config-revert", "Revert").disabled(!dirty || busy).on_click(move |_, _, cx| {
            // Reads the file again: it may have changed since it was opened here.
            revert_data.update(cx, |d, _| d.config_result = None);
            load_config(&revert_data, &revert_model, &revert_field, cx);
        }))
        .child(
            Button::new("settings-config-save", "Save and Reload")
                .variant(ButtonVariant::Primary)
                .disabled(!dirty || busy)
                .on_click(move |_, _, cx| {
                    let text = save_field.read(cx).text().to_owned();
                    let saved_text = text.clone();
                    ask(
                        &save_data,
                        &save_model,
                        Request::SettingsSaveConfig { text, revision: revision.clone() },
                        move |d, answer| {
                            if let Answer::ConfigSave(saved) = answer {
                                if saved.error.is_empty() {
                                    if let Some(file) = d.config.as_mut() {
                                        file.text = saved_text;
                                        file.found = true;
                                        file.error.clear();
                                        file.revision = saved.revision;
                                    }
                                    // Every window rereads the config; Settings shows what it now says.
                                    d.reload_prefs = true;
                                } else {
                                    d.config_refused += 1;
                                }
                                d.config_result = Some(saved.error);
                            }
                        },
                        cx,
                    );
                }),
        )
        .into_any_element();
    let detail =
        file.as_ref().map_or_else(|| "Merlin reads keys, commands and options from this file.".to_owned(), |f| f.path.clone());
    let mut notes: Vec<AnyElement> = Vec::new();
    if let Some(error) = error.filter(|e| !e.is_empty()) {
        notes.push(notice("settings-config-error", NoticeTone::Error, error, window, cx).into_any_element());
    }
    if let Some(error) = file.as_ref().map(|f| f.error.clone()).filter(|e| !e.is_empty()) {
        notes.push(notice("settings-config-file-error", NoticeTone::Error, error, window, cx).into_any_element());
    }
    match result {
        Some(error) if !error.is_empty() => {
            notes.push(notice("settings-config-result", NoticeTone::Error, error, window, cx).into_any_element())
        }
        Some(_) => notes.push(
            notice("settings-config-saved", NoticeTone::Info, "Saved. Every window has reloaded the config.", window, cx)
                .into_any_element(),
        ),
        None => {}
    }
    if let Some(error) = action_error {
        notes.push(notice("settings-config-action-error", NoticeTone::Error, error, window, cx).into_any_element());
    }
    if file.as_ref().is_some_and(|f| !f.found) && text.is_empty() {
        field.update(cx, |f, cx| f.set_placeholder("# No config file yet. Anything you write here creates it.", cx));
    }
    let editor = shake(
        "settings-config-shake",
        refused,
        radius::FIELD,
        Field::new(field.clone()).mono(true).min_height(geometry::SHEET_HEIGHT / 2.0),
        window,
        cx,
    );
    vec![
        section_header("Configuration", Some(detail.into()), Some(buttons), &theme).into_any_element(),
        div().flex().flex_col().gap(pt(space::MD)).children(notes).child(editor).into_any_element(),
    ]
}

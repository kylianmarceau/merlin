//! Settings' larger sections: General, Appearance and the config file.
//! Each is ported in its own step; until then the section is empty.

use gpui::{AnyElement, App, Entity, SharedString, Window, div, prelude::*};
use merlin_macos::services::{LoginItem, choose_save_file, is_default_browser, login_item, make_default_browser, set_login_item};
use merlin_protocol::Request;
use merlin_protocol::validate::Answer;
use merlin_protocol::vocabulary::{BooleanOption, PreferenceKey};
use merlin_state::bookmarks::{ExportOutcome, export_status};
use merlin_state::prefs::{
    Choice, ExternalLinks, PeekModifier, SearchPreference, ShellPrefs, SimpleKey, TabTidyHours, UpdateChannel,
};
use merlin_state::private_site_prefs::{private_session, site_prefs};
use merlin_state::settings::tilde;
use merlin_theme::Role;
use merlin_theme::tokens::{geometry, radius, space};
use merlin_ui::button::{Button, ButtonVariant};
use merlin_ui::controls::Segment;
use merlin_ui::feedback::{NoticeTone, notice, shake};
use merlin_ui::field::{Field, TextField};
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::overlay::{FormRow, section_header};
use merlin_ui::style::{pt, theme};

use crate::settings::{
    Pane, ask, ask_within, load_config, now_ms, open_page, page_link, popup_row, row_id, segmented_row, set, set_option,
    toggle_row,
};

/// A shell preference saved for every window.
fn shell<T: 'static>(key: SimpleKey, edit: impl Fn(&mut ShellPrefs, T) + 'static) -> impl Fn(T, &mut App) + 'static {
    move |value, cx| crate::prefs::set(cx, key, |prefs| edit(prefs, value))
}

/// A shell preference's choice from a pop-up's value.
fn shell_choice<C: Choice>(
    key: SimpleKey,
    edit: impl Fn(&mut ShellPrefs, C) + 'static,
) -> impl Fn(SharedString, &mut App) + 'static {
    move |value, cx| {
        if let Some(choice) = C::parse(&value) {
            crate::prefs::set(cx, key, |prefs| edit(prefs, choice));
        }
    }
}

fn options<C: Choice>(titles: &[&'static str]) -> Vec<(&'static str, &'static str)> {
    C::ALL.iter().zip(titles).map(|(c, t)| (c.as_str(), *t)).collect()
}

/// Settings › General (`GeneralPane.tsx`): updates, the default browser,
/// launching and quitting, tabs and links, the command bar, downloads,
/// import and export, protected video, the command line and Chromium's
/// other pages.
pub fn general(pane: &Pane, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let Some(p) = pane.prefs.clone() else { return Vec::new() };
    let prefs = crate::prefs::get(cx);
    let mut parts = vec![updates(pane, &prefs, window, cx), default_browser(pane, window, cx)];

    let (login, login_error) = {
        let d = pane.data.read(cx);
        (d.login, d.login_error.clone())
    };
    let login = login.unwrap_or_else(|| {
        let status = login_item();
        pane.data.update(cx, |d, _| d.login = Some(status));
        status
    });
    let login_data = pane.data.clone();
    let mut launch = vec![toggle_row(
        pane,
        "Open Merlin at login",
        (login == LoginItem::RequiresApproval).then(|| "Allow it in System Settings › General › Login Items.".to_owned()),
        matches!(login, LoginItem::Enabled | LoginItem::RequiresApproval),
        false,
        move |on, cx| {
            let result = set_login_item(on);
            login_data.update(cx, |d, cx| {
                d.login_error = result.err();
                d.login = Some(login_item());
                cx.notify();
            });
        },
    )];
    if let Some(error) = login_error {
        launch.push(notice("settings-login-error", NoticeTone::Error, error, window, cx).into_any_element());
    }
    launch.push(toggle_row(
        pane,
        "Warn before quitting",
        Some("Asks before Merlin quits with ⌘Q.".into()),
        prefs.warn_before_quitting,
        false,
        shell(SimpleKey::warn_before_quitting, |p, on| p.warn_before_quitting = on),
    ));
    launch.push(toggle_row(
        pane,
        "Warn before closing a window with multiple tabs",
        Some("Asks before ⇧⌘W or the close button closes its tabs.".into()),
        prefs.warn_before_closing_window,
        false,
        shell(SimpleKey::warn_before_closing_window, |p, on| p.warn_before_closing_window = on),
    ));
    let (data, model) = (pane.data.clone(), pane.model.clone());
    launch.push(segmented_row(
        pane,
        "Control-Tab switches",
        "Control-Tab order",
        Some("Between tabs in the order they appear, or most recently used first.".into()),
        false,
        p.ctrl_tab.clone(),
        vec![Segment::new("recent".to_owned(), "Recent first"), Segment::new("order".to_owned(), "In order")],
        move |value, cx| set(&data, &model, PreferenceKey::CtrlTab, serde_json::json!(value), cx),
    ));
    if let Some(auto_pip) = p.auto_pip {
        launch.push(toggle_row(
            pane,
            "Automatic Picture in Picture",
            Some("A video playing with sound floats when you switch tabs or its window goes out of view. It returns when the page is visible again.".into()),
            auto_pip,
            false,
            pane.setter(PreferenceKey::AutoPip),
        ));
    }
    parts.push(pane.group("launch", Some("Launch and quit"), None, launch, window, cx));

    let (data, model) = (pane.data.clone(), pane.model.clone());
    parts.push(pane.group(
        "session",
        Some("Session restore"),
        None,
        vec![popup_row(
            pane,
            "Windows and tabs",
            Some("What you see the next time you open it. Closed windows stay in History.".into()),
            &p.startup,
            &[("last", "Preserve tabs and windows"), ("start", "Start fresh")],
            false,
            move |value, cx| set(&data, &model, PreferenceKey::Startup, serde_json::json!(value.as_ref()), cx),
        )],
        window,
        cx,
    ));

    let tabs = vec![
        popup_row(
            pane,
            "Tidy inactive tabs",
            Some("Inactive tabs can be recovered from History › Recently Closed.".into()),
            prefs.tab_tidy_hours.as_str(),
            &options::<TabTidyHours>(&["Keep them open", "After 12 hours", "After one day", "After one week"]),
            false,
            shell_choice(SimpleKey::tab_tidy_hours, |p, v| p.tab_tidy_hours = v),
        ),
        toggle_row(
            pane,
            "Share normal tabs across windows",
            None,
            prefs.shared_tabs,
            false,
            shell(SimpleKey::shared_tabs, |p, on| p.shared_tabs = on),
        ),
        popup_row(
            pane,
            "Peek at a link with",
            None,
            prefs.peek_modifier.as_str(),
            &options::<PeekModifier>(&["Off", "Shift-click", "Option-click"]),
            false,
            shell_choice(SimpleKey::peek_modifier, |p, v| p.peek_modifier = v),
        ),
        toggle_row(
            pane,
            "⌘Z reopens closed tabs outside text fields",
            None,
            prefs.undo_reopens_tab,
            false,
            shell(SimpleKey::undo_reopens_tab, |p, on| p.undo_reopens_tab = on),
        ),
        toggle_row(
            pane,
            "⌘-click groups related tabs",
            None,
            prefs.group_link_tabs,
            false,
            shell(SimpleKey::group_link_tabs, |p, on| p.group_link_tabs = on),
        ),
        popup_row(
            pane,
            "Links from other apps open in",
            None,
            prefs.external_links.as_str(),
            &options::<ExternalLinks>(&["A new tab", "A compact window"]),
            false,
            shell_choice(SimpleKey::external_links, |p, v| p.external_links = v),
        ),
    ];
    parts.push(pane.group("tabs", Some("Tabs and links"), None, tabs, window, cx));

    let (data, model) = (pane.data.clone(), pane.model.clone());
    let engines: Vec<(String, String)> = p.engines.iter().map(|e| (e.id.clone(), e.name.clone())).collect();
    let engine_options: Vec<(&str, &str)> = engines.iter().map(|(id, name)| (id.as_str(), name.as_str())).collect();
    let command_bar = vec![
        popup_row(
            pane,
            "When input looks like a website",
            None,
            prefs.search_preference.as_str(),
            &options::<SearchPreference>(&["Use Website First", "Prefer Search Engine"]),
            false,
            shell_choice(SimpleKey::search_preference, |p, v| p.search_preference = v),
        ),
        popup_row(
            pane,
            "Search engine",
            p.engine_managed.then(|| "Your organisation manages the search engine.".to_owned()),
            &p.engine,
            &engine_options,
            p.engine_managed,
            move |id, cx| set(&data, &model, PreferenceKey::Engine, serde_json::json!(id.as_ref()), cx),
        ),
        page_link(pane, "search-engines", "Manage search engines", window, cx),
    ];
    parts.push(pane.group(
        "command-bar",
        Some("Command bar"),
        Some("What happens when what you type could be a website or a search.".into()),
        command_bar,
        window,
        cx,
    ));

    let (data, model) = (pane.data.clone(), pane.model.clone());
    let folder = if p.download_dir.is_empty() { "Not set".to_owned() } else { tilde(&p.download_dir) };
    let downloads = vec![
        FormRow::new(row_id("Downloads folder"), "Downloads folder")
            .lit(pane.lit("Downloads folder"))
            .detail(folder)
            .control(Button::new("settings-download-dir", "Change…").on_click(move |_, _, cx| {
                ask_within(
                    &data,
                    &model,
                    Request::SettingsChooseDownloadDir {},
                    merlin_protocol::client::PICKER_TIMEOUT,
                    |d, _| d.reload_prefs = true,
                    cx,
                );
            }))
            .into_any_element(),
        toggle_row(pane, "Ask where to save each file", None, p.ask_where, false, pane.setter(PreferenceKey::AskWhere)),
    ];
    parts.push(pane.group("downloads", Some("Downloads"), None, downloads, window, cx));

    parts.push(import_export(pane, window, cx));
    parts.push(protected_video(pane, &prefs, window, cx));
    parts.push(command_line(pane, window, cx));
    let more: Vec<AnyElement> = [
        ("languages", "Languages"),
        ("fonts", "Fonts"),
        ("accessibility", "Accessibility"),
        ("system", "System"),
        ("reset", "Reset settings"),
    ]
    .iter()
    .map(|(key, title)| page_link(pane, key, title, window, cx))
    .collect();
    parts.push(pane.group("more", Some("More"), None, more, window, cx));
    parts
}

/// Merlin's version and its updates. Checking and installing come with
/// updates (3.10); a development build has neither.
fn updates(pane: &Pane, prefs: &ShellPrefs, window: &mut Window, cx: &mut App) -> AnyElement {
    let version = merlin_macos::system::release_version();
    let ready = version.is_some();
    let title = version.as_ref().map_or_else(|| "Merlin".to_owned(), |v| format!("Merlin {v}"));
    let channel = merlin_state::updates::effective_channel(
        match prefs.update_channel {
            UpdateChannel::Auto => None,
            UpdateChannel::Stable => Some(merlin_state::updates::Channel::Stable),
            UpdateChannel::Beta => Some(merlin_state::updates::Channel::Beta),
        },
        version.as_deref(),
    );
    let channel = if channel == merlin_state::updates::Channel::Beta { "beta" } else { "stable" };
    let rows = vec![
        FormRow::new(row_id("Merlin"), title)
            .detail(if ready { "Not checked yet." } else { "Development build" })
            .control(Button::new("settings-check-updates", "Check Now").disabled(true))
            .into_any_element(),
        toggle_row(
            pane,
            "Check for updates automatically",
            Some("Checks GitHub Releases every eight hours while Merlin is open.".into()),
            ready && prefs.update_checks,
            !ready,
            shell(SimpleKey::update_checks, |p, on| p.update_checks = on),
        ),
        popup_row(
            pane,
            "Update channel",
            Some("Beta gets every pre-release first. Switching back to Stable never offers an older version.".into()),
            channel,
            &[("stable", "Stable"), ("beta", "Beta")],
            !ready,
            shell_choice(SimpleKey::update_channel, |p, v| p.update_channel = v),
        ),
    ];
    pane.group("updates", None, None, rows, window, cx)
}

fn default_browser(pane: &Pane, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx).settings();
    // Asked again a moment later: macOS confirms with the person first.
    let known = pane.data.read(cx).default_browser;
    let now = now_ms();
    let is_default = match known {
        Some((value, at)) if now - at < DEFAULT_RECHECK_MS => value,
        _ => {
            let value = is_default_browser();
            pane.data.update(cx, |d, _| d.default_browser = Some((value, now)));
            value
        }
    };
    let mut row = FormRow::new(
        row_id("Default browser"),
        if is_default { "Merlin is your default browser" } else { "Use Merlin as your default browser" },
    );
    if is_default {
        row =
            row.control(icon("checkmark.seal.fill", Role::TextSuccess, IconSize::Large, IconWeight::Regular, &theme, window, cx));
    } else {
        let data = pane.data.clone();
        row = row.detail("Links from other apps open in Merlin. macOS asks you to confirm.").control(
            Button::new("settings-make-default", "Set Merlin as Default").on_click(move |_, _, cx| {
                make_default_browser();
                data.update(cx, |d, cx| {
                    d.default_browser = None;
                    cx.notify();
                });
            }),
        );
    }
    pane.group("default-browser", Some("Default browser"), None, vec![row.into_any_element()], window, cx)
}

/// How long a default-browser answer is trusted before asking macOS again.
const DEFAULT_RECHECK_MS: f64 = 1000.0;

fn import_export(pane: &Pane, window: &mut Window, cx: &mut App) -> AnyElement {
    let (outcome, busy) = {
        let d = pane.data.read(cx);
        (d.export.clone(), d.busy)
    };
    let (detail, error) = export_status(outcome.as_ref());
    let (import_data, import_model) = (pane.data.clone(), pane.model.clone());
    let (data, model) = (pane.data.clone(), pane.model.clone());
    let mut rows = vec![
        FormRow::new(row_id("Import from another browser"), "Import from another browser")
            .lit(pane.lit("Import from another browser"))
            .detail("Bookmarks, history, passwords and settings from Chrome, Safari, Firefox and more.")
            .control(
                Button::new("settings-import", "Import…")
                    .on_click(move |_, _, cx| open_page(&import_data, &import_model, "import", cx)),
            )
            .into_any_element(),
        FormRow::new(row_id("Export bookmarks"), "Export bookmarks")
            .lit(pane.lit("Export bookmarks"))
            .detail(detail)
            .control(Button::new("settings-export", "Export…").disabled(busy).on_click(move |_, _, cx| {
                let Some(path) = choose_save_file("bookmarks.html") else { return };
                let saved = path.clone();
                data.update(cx, |d, _| d.export = None);
                let answer = model.read(cx).engine().clone().request(&Request::BookmarksExport { path }, cx);
                let data = data.clone();
                cx.spawn(async move |cx| {
                    let answer = answer.await;
                    data.update(cx, |d, cx| {
                        d.export = Some(match answer {
                            Ok(_) => ExportOutcome::Saved(saved),
                            Err(error) => ExportOutcome::Failed(error.0),
                        });
                        cx.notify();
                    });
                })
                .detach();
            }))
            .into_any_element(),
    ];
    if let Some(error) = error {
        rows.push(notice("settings-export-error", NoticeTone::Error, error, window, cx).into_any_element());
    }
    pane.group("import-export", Some("Import and Export"), None, rows, window, cx)
}

/// Sites Chromium can't play open in WebKit.
fn protected_video(pane: &Pane, prefs: &ShellPrefs, window: &mut Window, cx: &mut App) -> AnyElement {
    let session = private_session(pane.model.read(cx).snapshot().map(|s| &**s));
    let moved = site_prefs(prefs, session.as_deref()).site_engines.len();
    let rows = vec![
        toggle_row(pane, "Open protected video sites in WebKit", None, prefs.protected_video_in_webkit, false, |on, cx| {
            crate::prefs::set_protected_video_in_webkit(cx, on)
        }),
        FormRow::new(row_id("Sites you moved"), "Sites you moved")
            .lit(pane.lit("Sites you moved"))
            .detail(if moved > 0 {
                format!("{moved} site{} open in the engine you chose from the tab menu.", if moved == 1 { "" } else { "s" })
            } else {
                "Right-click a tab to open its site in the other engine.".to_owned()
            })
            .control(
                Button::new("settings-forget-engines", "Forget")
                    .disabled(moved == 0)
                    .on_click(move |_, _, cx| crate::prefs::set_site_engines(cx, Default::default(), session.as_deref())),
            )
            .into_any_element(),
    ];
    pane.group(
        "protected-video",
        Some("Protected video"),
        Some("Netflix, Disney+, Prime Video, Spotify and similar services need DRM that Merlin’s Chromium doesn’t have. WebKit, Safari’s engine, plays them. WebKit keeps its own sign-ins.".into()),
        rows,
        window,
        cx,
    )
}

/// Command-line access. Like modal browsing, the value lives in the config
/// file (`browserctl`); every window rereads it and the socket opens or
/// closes at once.
fn command_line(pane: &Pane, window: &mut Window, cx: &mut App) -> AnyElement {
    let on = pane.model.read(cx).snapshot().and_then(|s| s.modal.browserctl).unwrap_or(true);
    let (busy, error) = {
        let d = pane.data.read(cx);
        (d.busy, d.option_error.clone())
    };
    let (data, model) = (pane.data.clone(), pane.model.clone());
    let mut rows = vec![toggle_row(
        pane,
        "Allow command-line access",
        Some("Programs on this Mac running as you can list your tabs, read the selected text and run commands in Merlin. Private windows are never visible to them.".into()),
        on,
        busy,
        move |value, cx| set_option(&data, &model, BooleanOption::Browserctl, value, cx),
    )];
    if let Some(error) = error {
        rows.push(notice("settings-browserctl-error", NoticeTone::Error, error, window, cx).into_any_element());
    }
    pane.group("command-line", Some("Command line"), None, rows, window, cx)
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

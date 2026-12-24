//! Settings' larger sections: General, Appearance and the config file.

use gpui::{AnyElement, App, Entity, SharedString, Window, div, prelude::*};
use merlin_macos::services::{LoginItem, choose_save_file, is_default_browser, login_item, make_default_browser, set_login_item};
use merlin_protocol::Request;
use merlin_protocol::validate::Answer;
use merlin_protocol::vocabulary::{BooleanOption, PreferenceKey};
use merlin_state::app_icons::VARIANTS;
use merlin_state::bookmarks::{ExportOutcome, export_status};
use merlin_state::prefs::{
    Choice, CtrlTabMode, ExternalLinks, PeekModifier, SearchPreference, ShellPrefs, SimpleKey, TabTidyHours,
};
use merlin_state::private_site_prefs::{private_session, site_prefs};
use merlin_state::settings::tilde;
use merlin_theme::Role;
use merlin_theme::tokens::{geometry, radius, space};
use std::rc::Rc;

use gpui::{ElementId, FontWeight, MouseButton};
use merlin_protocol::calls::Call;
use merlin_protocol::vocabulary::{AppearanceAccent as Accent, AppearanceMode};
use merlin_state::prefs::{
    AddressBarPlace, BarSize, BookmarksBarWhen, CommandBarPlace, GLASS_DEFAULTS, InterfaceStyle, NewTabDesign, NewTabPosition,
    PAGE_FRAME, SIDEBAR_WIDTH, ScrollBars, TabGlow, ToolbarColor,
};
use merlin_state::workspace_theme::{MOST_STOPS, TEXTURES, WorkspaceTheme, to_hex, to_hsl};
use merlin_theme::Theme;
use merlin_theme::color::Rgba;
use merlin_theme::palette::{ACCENTS, accent_label, accent_swatch};
use merlin_theme::tokens::{font, settings_art, settings_geometry};
use merlin_ui::artwork::{picture, picture_element};
use merlin_ui::button::{Button, ButtonSize, ButtonVariant};
use merlin_ui::controls::{PopUp, Slider};
use merlin_ui::press::Interaction;
use merlin_ui::style::{TextVariant, color, text};

use crate::model::WindowModel;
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

    let (data, model) = (pane.data.clone(), pane.model.clone());
    let tabs = vec![
        segmented_row(
            pane,
            "Control-Tab order",
            "Control-Tab order",
            Some("Visit recently used tabs first or follow the order they appear in.".into()),
            false,
            p.ctrl_tab.clone(),
            vec![Segment::new("recent".to_owned(), "Recent first"), Segment::new("order".to_owned(), "In order")],
            move |value, cx| set(&data, &model, PreferenceKey::CtrlTab, serde_json::json!(value), cx),
        ),
        segmented_row(
            pane,
            "Control-Tab timing",
            "Control-Tab timing",
            Some("Hold Control and tap Tab to preview tabs, or switch on each Tab release or press.".into()),
            true,
            prefs.ctrl_tab_mode,
            vec![
                Segment::new(CtrlTabMode::Preview, "On Control release"),
                Segment::new(CtrlTabMode::OnTabRelease, "On Tab release"),
                Segment::new(CtrlTabMode::Immediate, "Immediately"),
            ],
            shell(SimpleKey::ctrl_tab_mode, |p, mode| p.ctrl_tab_mode = mode),
        ),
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

/// Merlin's version and its updates: checking, installing, the release,
/// automatic checks and the channel. A development build has neither.
fn updates(pane: &Pane, prefs: &ShellPrefs, window: &mut Window, cx: &mut App) -> AnyElement {
    use merlin_state::updates::Status;
    let state = crate::updates::state(cx);
    let ready = state.version.is_some();
    let installing = state.status == Status::Installing;
    let busy = installing || state.status == Status::Checking;
    let channel = if crate::updates::channel(cx) == merlin_state::updates::Channel::Beta { "beta" } else { "stable" };
    let detail = state.detail(|ms| merlin_macos::dates::date_and_time(ms as f64));
    let action = if state.installable().is_some() {
        Button::new("settings-install-update", "Update and Restart")
            .variant(ButtonVariant::Primary)
            .on_click(|_, _, cx| crate::updates::install(cx))
    } else {
        Button::new("settings-check-updates", "Check Now").disabled(!ready || busy).on_click(|_, _, cx| crate::updates::check(cx))
    };
    let control = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::SM))
        .when(busy, |d| d.child(merlin_ui::feedback::spinner("settings-updates-spinner", true)))
        .child(action);
    // The app's icon leads it, as the one chosen in Appearance.
    let leading = crate::app_icon::picture(crate::app_icon::current())
        .map(|path| gpui::img(std::path::PathBuf::from(path)).size(pt(geometry::CONTROL_LARGE)).flex_none().into_any_element());
    let mut row = FormRow::new(row_id("Merlin"), state.title()).detail(detail).control(control);
    if let Some(leading) = leading {
        row = row.leading(leading);
    }
    let mut rows = vec![row.into_any_element()];
    if let Some(error) = &state.install_error {
        rows.push(notice("settings-update-error", NoticeTone::Error, error.clone(), window, cx).into_any_element());
    }
    if let Some(update) = state.update.as_ref().filter(|_| state.status == Status::Available) {
        let (url, model) = (update.url.clone(), pane.model.clone());
        rows.push(
            FormRow::new(row_id("Release notes and disk image"), "Release notes and disk image")
                .control(Button::new("settings-view-release", "View Release").on_click(move |_, _, cx| {
                    model.update(cx, |model, cx| {
                        model.new_tab(Some(url.clone()), cx);
                        model.close_panel(cx);
                    });
                }))
                .into_any_element(),
        );
    }
    rows.push(toggle_row(
        pane,
        "Check for updates automatically",
        Some("Checks GitHub Releases every eight hours while Merlin is open.".into()),
        ready && prefs.update_checks,
        !ready,
        shell(SimpleKey::update_checks, |p, on| p.update_checks = on),
    ));
    rows.push(popup_row(
        pane,
        "Update channel",
        Some("Beta gets every pre-release first. Switching back to Stable never offers an older version.".into()),
        channel,
        &[("stable", "Stable"), ("beta", "Beta")],
        !ready || installing,
        shell_choice(SimpleKey::update_channel, |p, v| p.update_channel = v),
    ));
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

/// Settings › Appearance (`AppearancePane.tsx`): the colour scheme and
/// Reduce Motion, the toolbar, tabs, bookmarks, the page frame, the
/// selected tab's glow, scroll bars, the space colour and its gradient.
/// The interface style and its glass rows come with glass windows.
pub fn appearance(pane: &Pane, card_width: f32, top: bool, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let prefs = crate::prefs::get(cx);
    let Some(look) = pane.model.read(cx).snapshot().map(|s| s.appearance) else { return Vec::new() };
    let mut parts = Vec::new();

    // Liquid Glass needs macOS 26: before it the style isn't offered.
    let liquid = merlin_macos::system::liquid_glass();
    let expand = liquid && card_width >= settings_geometry::GALLERY_WIDTH;
    let schemes = [
        (AppearanceMode::System, "Auto", SCHEME_ART[0]),
        (AppearanceMode::Light, "Light", SCHEME_ART[1]),
        (AppearanceMode::Dark, "Dark", SCHEME_ART[2]),
    ];
    let tiles: Vec<AnyElement> = schemes
        .iter()
        .map(|(mode, title, (name, bytes))| {
            let (model, mode) = (pane.model.clone(), *mode);
            let art = picture(name, bytes, None, cx).map(|image| {
                picture_element(image)
                    .w(pt(settings_geometry::MINI_WINDOW))
                    .h(pt(settings_geometry::MINI_HEIGHT))
                    .into_any_element()
            });
            preview_tile(
                title,
                look.mode == mode,
                expand,
                Preview::Wallpaper(art),
                move |cx| set_look(&model, cx, |a| a.mode = mode),
                window,
                cx,
            )
        })
        .collect();
    let theme = theme(cx).settings();
    let gallery = div()
        .id("settings-colour-scheme")
        .role(gpui::Role::RadioGroup)
        .aria_label("Colour scheme")
        .flex()
        .flex_col()
        .gap(pt(space::XS))
        .py(pt(space::MD))
        .child(
            div().ml(pt(space::XS)).child(
                text("Colour scheme", TextVariant::Label, Some(Role::TextSecondary), &theme)
                    .font_weight(FontWeight(font::weight::SEMIBOLD)),
            ),
        )
        .child(div().flex().flex_row().when(!expand, |row| row.flex_wrap()).gap(pt(space::XS)).children(tiles))
        .when(expand, |group| group.flex_grow(3.0).flex_basis(pt(0.0)).min_w_0())
        .into_any_element();
    let styles = liquid.then(|| interface_styles(prefs.interface_style, expand, window, cx));
    let rule = expand.then(|| div().w(pt(geometry::HAIRLINE)).bg(color(theme.colors.get(Role::BorderSubtle))));
    let galleries = div()
        .relative()
        .flex()
        .flex_row()
        .when(!expand, |row| row.flex_wrap())
        .gap(pt(space::SM))
        .child(gallery)
        .children(rule)
        .children(styles)
        .into_any_element();
    let mut rows = vec![galleries];
    if liquid && prefs.interface_style == InterfaceStyle::Glass {
        rows.push(percent_row(
            pane,
            "Transparency",
            prefs.glass_transparency,
            Some(GLASS_DEFAULTS.1),
            |v, cx| crate::prefs::set(cx, SimpleKey::glass_transparency, |p| p.glass_transparency = v),
            cx,
        ));
        rows.push(percent_row(
            pane,
            "Dropdown blur",
            prefs.glass_blur,
            Some(GLASS_DEFAULTS.2),
            |v, cx| crate::prefs::set(cx, SimpleKey::glass_blur, |p| p.glass_blur = v),
            cx,
        ));
        rows.push(toggle_row(pane, "Tint glass with the space colour", None, prefs.glass_tint_with_theme, false, |on, cx| {
            crate::prefs::set(cx, SimpleKey::glass_tint_with_theme, |p| p.glass_tint_with_theme = on)
        }));
        if prefs.glass_tint_with_theme {
            rows.push(percent_row(
                pane,
                "Tint amount",
                prefs.glass_tint_amount,
                None,
                |v, cx| crate::prefs::set(cx, SimpleKey::glass_tint_amount, |p| p.glass_tint_amount = v),
                cx,
            ));
        }
    }
    let model = pane.model.clone();
    rows.push(toggle_row(pane, "Reduce motion", None, look.reduce_motion, false, move |on, cx| {
        set_look(&model, cx, |a| a.reduce_motion = on)
    }));
    parts.push(pane.group("appearance", Some("Appearance"), None, rows, window, cx));

    let new_tab = vec![
        new_tab_designs(prefs.new_tab_design, window, cx),
        toggle_row(
            pane,
            "Open new tabs as a pop-up",
            Some("Press ⌘T to search over the current page. Turn this off to see your design.".into()),
            prefs.new_tab_popup,
            false,
            shell(SimpleKey::new_tab_popup, |p, on| p.new_tab_popup = on),
        ),
        toggle_row(
            pane,
            "Quiet New Tab",
            Some("Reduce animation on the New Tab page.".into()),
            prefs.quiet_new_tab,
            false,
            shell(SimpleKey::quiet_new_tab, |p, on| p.quiet_new_tab = on),
        ),
    ];
    parts.push(pane.group("new-tab", Some("New Tab design"), None, new_tab, window, cx));

    let address = if top {
        FormRow::new(row_id("Address Bar"), "Address Bar")
            .lit(pane.lit("Address Bar"))
            .detail("Top tabs keep the address in the toolbar.")
            .control(text("Toolbar", TextVariant::Body, Some(Role::TextSecondary), &theme))
            .into_any_element()
    } else {
        segmented_row(
            pane,
            "Address Bar",
            "Address bar",
            Some("Hiding the sidebar moves the address into the toolbar.".into()),
            false,
            prefs.address_bar,
            vec![
                Segment::new(AddressBarPlace::Toolbar, "Toolbar").icon("rectangle.topthird.inset.filled"),
                Segment::new(AddressBarPlace::Sidebar, "Sidebar").icon("sidebar.left"),
            ],
            move |place, cx| crate::prefs::set(cx, SimpleKey::address_bar, |p| p.address_bar = place),
        )
    };
    parts.push(pane.group(
        "toolbar",
        Some("Toolbar"),
        None,
        vec![
            address,
            popup_row(
                pane,
                "⌘L opens the command bar",
                Some("Choose where to edit the address with ⌘L.".into()),
                prefs.command_bar_placement.as_str(),
                &options::<CommandBarPlace>(&["At the address", "In the centre"]),
                false,
                shell_choice(SimpleKey::command_bar_placement, |p, v| p.command_bar_placement = v),
            ),
            toggle_row(
                pane,
                "Compact toolbar",
                None,
                prefs.compact_toolbar,
                false,
                shell(SimpleKey::compact_toolbar, |p, on| p.compact_toolbar = on),
            ),
        ],
        window,
        cx,
    ));

    let mut tabs = Vec::new();
    if pane.prefs.is_some() {
        let (data, model) = (pane.data.clone(), pane.model.clone());
        tabs.push(segmented_row(
            pane,
            "Tab position",
            "Tab position",
            Some("Press ⌘S to show or hide your tabs.".into()),
            false,
            if top { "top" } else { "side" }.to_owned(),
            vec![
                Segment::new("side".to_owned(), "Sidebar").icon("sidebar.left"),
                Segment::new("top".to_owned(), "Top").icon("rectangle.topthird.inset.filled"),
            ],
            move |value, cx| set(&data, &model, PreferenceKey::Tabs, serde_json::json!(value), cx),
        ));
    }
    tabs.push(segmented_row(
        pane,
        "Site colour",
        "Site colour",
        Some(if top {
            "Match extends the page into the toolbar and active tab. Soft and Vivid use the site's brand colour. Space uses your Space colour."
        } else {
            "Match extends the page into the toolbar. Soft and Vivid use the site's brand colour. Space uses your Space colour."
        }
        .into()),
        true,
        prefs.toolbar_color,
        ToolbarColor::ALL.iter().zip(["Match", "Soft", "Vivid", "Space", "White"]).map(|(c, l)| Segment::new(*c, l)).collect(),
        move |value, cx| crate::prefs::set(cx, SimpleKey::toolbar_color, |p| p.toolbar_color = value),
    ));
    if !matches!(prefs.toolbar_color, ToolbarColor::White | ToolbarColor::Workspace) {
        tabs.push(toggle_row(
            pane,
            "Tint the window with the site colour",
            Some("The space around the page follows the site's colour in Light and Dark mode.".into()),
            prefs.shell_follows_site,
            false,
            shell(SimpleKey::shell_follows_site, |p, on| p.shell_follows_site = on),
        ));
    }
    tabs.push(segmented_row(
        pane,
        "New tabs open",
        "New tabs open",
        Some("Choose where a new blank tab lands. Links you open keep their place.".into()),
        false,
        prefs.new_tab_position,
        NewTabPosition::ALL.iter().zip(["Last", "First", "After current"]).map(|(c, l)| Segment::new(*c, l)).collect(),
        move |value, cx| crate::prefs::set(cx, SimpleKey::new_tab_position, |p| p.new_tab_position = value),
    ));
    tabs.push(toggle_row(
        pane,
        "Favorite tiles adapt to the sidebar",
        None,
        prefs.adaptive_favorites,
        false,
        shell(SimpleKey::adaptive_favorites, |p, on| p.adaptive_favorites = on),
    ));
    tabs.push(toggle_row(
        pane,
        "Hide toolbar while scrolling",
        Some("Applies when the toolbar contains the address. Scroll up or press ⌘L to show it again.".into()),
        prefs.hide_toolbar_on_scroll,
        false,
        shell(SimpleKey::hide_toolbar_on_scroll, |p, on| p.hide_toolbar_on_scroll = on),
    ));
    let sidebar_width = crate::prefs::sidebar_width(cx);
    if !top {
        tabs.push(
            FormRow::new(row_id("Sidebar width"), "Sidebar width")
                .lit(pane.lit("Sidebar width"))
                .detail(format!("{} points. Drag the sidebar's edge to change it.", sidebar_width.round()))
                .control(
                    Button::new("settings-sidebar-width", "Reset")
                        .size(ButtonSize::Small)
                        .disabled(sidebar_width == SIDEBAR_WIDTH.2)
                        .on_click(|_, _, cx| {
                            crate::prefs::set(cx, SimpleKey::sidebar_width, |p| p.sidebar_width = SIDEBAR_WIDTH.2)
                        }),
                )
                .into_any_element(),
        );
    }
    if let Some(p) = &pane.prefs {
        let zooms: Vec<(String, String)> =
            p.zoom_choices.iter().filter(|z| (75.0..=150.0).contains(*z)).map(|z| (format!("{z}"), format!("{z}%"))).collect();
        let zoom_options: Vec<(&str, &str)> = zooms.iter().map(|(v, t)| (v.as_str(), t.as_str())).collect();
        let (data, model) = (pane.data.clone(), pane.model.clone());
        tabs.push(popup_row(pane, "Default page zoom", None, &format!("{}", p.zoom), &zoom_options, false, move |value, cx| {
            if let Ok(zoom) = value.parse::<f64>() {
                set(&data, &model, PreferenceKey::Zoom, serde_json::json!(zoom), cx);
            }
        }));
    }
    parts.push(pane.group("tabs", Some("Tabs"), None, tabs, window, cx));

    let mut bookmarks = vec![toggle_row(
        pane,
        "Show bookmarks",
        Some("Off hides the bookmark star, the bookmarks bar, the sidebar's Bookmarks and the Bookmarks menu. Your bookmarks stay.".into()),
        prefs.show_bookmarks,
        false,
        shell(SimpleKey::show_bookmarks, |p, on| p.show_bookmarks = on),
    )];
    if prefs.show_bookmarks {
        bookmarks.push(segmented_row(
            pane,
            "Bookmarks bar",
            "Bookmarks bar",
            Some("The Bookmarks bar folder over the page, where the star saves. New Tab only shows it on new tabs and the start page.".into()),
            false,
            prefs.bookmarks_bar,
            BookmarksBarWhen::ALL.iter().zip(["Always", "New Tab only", "Never"]).map(|(c, l)| Segment::new(*c, l)).collect(),
            move |value, cx| crate::prefs::set(cx, SimpleKey::bookmarks_bar, |p| p.bookmarks_bar = value),
        ));
        if !top {
            bookmarks.push(toggle_row(
                pane,
                "Bookmarks in the sidebar",
                Some("The Bookmarks bar folder under your pinned tabs.".into()),
                prefs.sidebar_bookmarks,
                false,
                shell(SimpleKey::sidebar_bookmarks, |p, on| p.sidebar_bookmarks = on),
            ));
        }
        if prefs.bookmarks_bar != BookmarksBarWhen::Never {
            bookmarks.push(popup_row(
                pane,
                "Size",
                Some("Large makes the bar, its icons and its text bigger.".into()),
                prefs.bookmarks_bar_size.as_str(),
                &options::<BarSize>(&["Default", "Large"]),
                false,
                shell_choice(SimpleKey::bookmarks_bar_size, |p, v| p.bookmarks_bar_size = v),
            ));
        }
    }
    parts.push(pane.group("bookmarks", Some("Bookmarks"), None, bookmarks, window, cx));

    let mut frame = vec![toggle_row(
        pane,
        "Borderless mode",
        Some("Remove the page frame and rounded corners. Turn off to restore your frame thickness.".into()),
        prefs.borderless_mode,
        false,
        shell(SimpleKey::borderless_mode, |p, on| p.borderless_mode = on),
    )];
    if !prefs.borderless_mode {
        let amount = if prefs.page_frame > 0.0 { format!("{} pt", prefs.page_frame) } else { "None".to_owned() };
        let spoken = if prefs.page_frame > 0.0 { format!("{} points", prefs.page_frame) } else { "None".to_owned() };
        frame.push(
            FormRow::new(row_id("Frame around the page"), "Frame around the page")
                .lit(pane.lit("Frame around the page"))
                .detail(format!(
                    "The room between the page and the window's edges. At 0 the page goes edge to edge with square corners; {} pt is the default.",
                    PAGE_FRAME.2
                ))
                .control(amount_control(
                    Slider::new("settings-page-frame", "Frame around the page", prefs.page_frame / PAGE_FRAME.1, spoken).on_change(
                        |v, _, cx| {
                            let frame = (v * PAGE_FRAME.1).round();
                            crate::prefs::set(cx, SimpleKey::page_frame, |p| p.page_frame = frame)
                        },
                    ),
                    amount,
                    &theme,
                ))
                .into_any_element(),
        );
    }
    frame.push(toggle_row(
        pane,
        "Zero in full screen",
        Some("In macOS full screen the page goes edge to edge with square corners, whatever the frame above is set to.".into()),
        prefs.page_frame_zero_in_full_screen,
        prefs.borderless_mode,
        |on, cx| {
            crate::prefs::set(cx, SimpleKey::page_frame_zero_in_full_screen, |p| p.page_frame_zero_in_full_screen = on);
            if on {
                crate::prefs::set(cx, SimpleKey::page_frame_zero_when_tabs_hidden, |p| p.page_frame_zero_when_tabs_hidden = true);
            }
        },
    ));
    frame.push(toggle_row(
        pane,
        "Zero in full screen when tabs are hidden",
        Some("In macOS full screen with the tabs hidden (⌘S), the page goes edge to edge. Show the tabs, or leave full screen, and the frame comes back.".into()),
        prefs.page_frame_zero_in_full_screen || prefs.page_frame_zero_when_tabs_hidden,
        prefs.borderless_mode || prefs.page_frame_zero_in_full_screen,
        shell(SimpleKey::page_frame_zero_when_tabs_hidden, |p, on| p.page_frame_zero_when_tabs_hidden = on),
    ));
    parts.push(pane.group("page-frame", Some("Page Frame"), None, frame, window, cx));

    parts.push(pane.group(
        "selected-tab",
        Some("Selected Tab"),
        None,
        vec![
            popup_row(
                pane,
                "Glow around the selected tab",
                Some("The soft light around the selected tab in the sidebar.".into()),
                prefs.selected_tab_glow.as_str(),
                &options::<TabGlow>(&["Full", "Soft", "Off"]),
                false,
                shell_choice(SimpleKey::selected_tab_glow, |p, v| p.selected_tab_glow = v),
            ),
            toggle_row(
                pane,
                "Glide to the tab you pick",
                Some("The highlight moves from one tab to the next in the sidebar. Off, it jumps.".into()),
                prefs.selected_tab_glides,
                false,
                shell(SimpleKey::selected_tab_glides, |p, on| p.selected_tab_glides = on),
            ),
        ],
        window,
        cx,
    ));
    parts.push(pane.group(
        "scroll-bars",
        Some("Scroll Bars"),
        None,
        vec![popup_row(
            pane,
            "Scroll bars",
            Some("Follow macOS uses System Settings › Appearance › Show scroll bars. Thin shows slim scroll bars over the page only while you scroll, even with a mouse.".into()),
            prefs.page_scroll_bars.as_str(),
            &options::<ScrollBars>(&["Follow macOS", "Thin"]),
            false,
            shell_choice(SimpleKey::page_scroll_bars, |p, v| p.page_scroll_bars = v),
        )],
        window,
        cx,
    ));

    let model = pane.model.clone();
    let swatches = div()
        .id("settings-space-colour")
        .role(gpui::Role::RadioGroup)
        .aria_label("Space colour")
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_y(pt(space::MD))
        .children(ACCENTS.iter().map(|accent| {
            let (model, accent) = (model.clone(), *accent);
            swatch(accent, look.accent == accent, move |cx| set_look(&model, cx, |a| a.accent = accent), &theme)
        }));
    parts.push(pane.group(
        "window-colour",
        Some("Window colour"),
        None,
        vec![
            FormRow::new(row_id("Space colour"), "Space colour")
                .lit(pane.lit("Space colour"))
                .stacked(true)
                .detail("Colours highlights and tints the sidebar and top tabs in both modes. A Space gradient or site tint takes priority.")
                .control(swatches)
                .into_any_element(),
        ],
        window,
        cx,
    ));
    parts.push(gradient(pane, &prefs, look, window, cx));
    parts.extend(app_icons(pane, window, cx));
    parts
}

/// The app icon (`AppIconSection`), shown in the Dock and the app switcher.
fn app_icons(pane: &Pane, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let current = crate::app_icon::current();
    let tiles: Vec<AnyElement> = VARIANTS
        .iter()
        .filter_map(|(id, name)| {
            let path = crate::app_icon::picture(id)?;
            let data = pane.data.clone();
            let art = gpui::img(std::path::PathBuf::from(path)).size(pt(geometry::APP_ICON)).into_any_element();
            let tile = preview_tile(
                name,
                *id == current,
                true,
                Preview::Wallpaper(Some(art)),
                move |cx| {
                    crate::app_icon::set(id);
                    data.update(cx, |_, cx| cx.notify());
                },
                window,
                cx,
            );
            Some(
                div()
                    .flex_basis(gpui::relative(0.25))
                    .min_w(pt(settings_geometry::PREVIEW))
                    .px(pt(space::XS))
                    .flex()
                    .child(tile)
                    .into_any_element(),
            )
        })
        .collect();
    if tiles.len() < 2 {
        return None;
    }
    let icons = div()
        .id("settings-app-icons")
        .role(gpui::Role::RadioGroup)
        .aria_label("App icon")
        .flex()
        .flex_row()
        .flex_wrap()
        .mx(pt(-space::XS))
        .gap_y(pt(space::MD))
        .py(pt(space::MD))
        .children(tiles)
        .into_any_element();
    Some(pane.group(
        "app-icon",
        Some("App Icon"),
        Some("Shown in the Dock and the app switcher. The Dock keeps it after you quit.".into()),
        vec![icons],
        window,
        cx,
    ))
}

/// The colour-scheme pictures.
const SCHEME_ART: [(&str, &[u8]); 3] = [
    ("settings-scheme-system", include_bytes!("../../../assets/settings/art/system.png")),
    ("settings-scheme-light", include_bytes!("../../../assets/settings/art/light.png")),
    ("settings-scheme-dark", include_bytes!("../../../assets/settings/art/dark.png")),
];
const WALLPAPER: &[u8] = include_bytes!("../../../assets/settings/art/wallpaper.png");
const HUE_WHEEL: &[u8] = include_bytes!("../../../assets/settings/hue-wheel.png");

/// Changes Merlin's appearance (scheme, accent, Reduce Motion) in Chromium,
/// which every window then shows.
fn set_look(model: &Entity<WindowModel>, cx: &mut App, edit: impl FnOnce(&mut merlin_protocol::Appearance)) {
    let Some(mut look) = model.read(cx).snapshot().map(|s| s.appearance) else { return };
    edit(&mut look);
    model.update(cx, |model, cx| {
        model.run(Call::AppearanceSet(look), cx);
    });
}

/// The existing scheme and material samples sit over wallpaper. A New Tab
/// preview fills the tile with the page's own background.
enum Preview {
    Wallpaper(Option<AnyElement>),
    Page(NewTabDesign),
}

/// A picture to choose, with a ring when chosen or hovered and its title below.
fn preview_tile(
    title: &'static str,
    selected: bool,
    expand: bool,
    preview: Preview,
    choose: impl Fn(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx).settings();
    let id = ElementId::Name(format!("settings-preview-{title}").into());
    let interaction = Interaction::of(&id, window, cx);
    let ring = if selected {
        Role::Accent
    } else if interaction.hovered(cx) {
        Role::BorderDefault
    } else {
        Role::FillTransparent
    };
    let (name, bytes, fit, surface, art) = match preview {
        Preview::Wallpaper(art) => ("settings-wallpaper", WALLPAPER, gpui::ObjectFit::Fill, None, art),
        Preview::Page(design) => {
            let (name, bytes) = new_tab_preview(design, theme.mode);
            let surface = merlin_theme::color::c(crate::start_page::palette(design, theme.mode).surface);
            (name, bytes, gpui::ObjectFit::Contain, Some(surface), None)
        }
    };
    let background = picture(name, bytes, None, cx).map(|image| {
        gpui::img(gpui::ImageSource::Render(image))
            .object_fit(fit)
            .rounded(pt(radius::CARD))
            .absolute()
            .inset_0()
            .size_full()
            .into_any_element()
    });
    let tile = div()
        .id(id)
        .role(gpui::Role::RadioButton)
        .aria_label(title)
        .aria_selected(selected)
        .cursor_pointer()
        .map(|tile| if expand { tile.flex_1().min_w_0() } else { tile.w(pt(settings_geometry::PREVIEW)) })
        .flex()
        .flex_col()
        .gap(pt(space::XS))
        .child(
            div()
                .p(pt(space::HAIR))
                .border(pt(geometry::FOCUS_RING))
                .border_color(color(theme.colors.get(ring)))
                .rounded(pt(radius::PANEL))
                .child(
                    div()
                        .relative()
                        .h(pt(settings_geometry::PREVIEW_HEIGHT))
                        .when_some(surface, |d, surface| d.bg(color(surface)))
                        .rounded(pt(radius::CARD))
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .justify_center()
                        .children(background)
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(pt(radius::CARD))
                                .border(pt(geometry::HAIRLINE))
                                .border_color(color(settings_art::PREVIEW_EDGE)),
                        )
                        .children(art),
                ),
        )
        .child(
            div().flex().justify_center().child(
                text(title, TextVariant::Caption, Some(if selected { Role::TextPrimary } else { Role::TextSecondary }), &theme)
                    .font_weight(FontWeight(if selected { font::weight::SEMIBOLD } else { font::weight::MEDIUM })),
            ),
        )
        .on_click(move |_, _, cx| choose(cx));
    interaction.wire(tile, true).into_any_element()
}

/// The artwork cache is keyed by name, so each finish needs its own key.
fn new_tab_preview(design: NewTabDesign, mode: merlin_theme::Mode) -> (&'static str, &'static [u8]) {
    use merlin_theme::Mode::{Dark, Light};
    match (design, mode) {
        (NewTabDesign::Echo, Light) => ("preview-echo-light", include_bytes!("start_page/art/previews/echo-light.png")),
        (NewTabDesign::Echo, Dark) => ("preview-echo", include_bytes!("start_page/art/previews/echo.png")),
        (NewTabDesign::Keycap, Light) => ("preview-keycap", include_bytes!("start_page/art/previews/keycap.png")),
        (NewTabDesign::Keycap, Dark) => ("preview-keycap-dark", include_bytes!("start_page/art/previews/keycap-dark.png")),
        (NewTabDesign::Merlin98, Light) => ("preview-merlin98", include_bytes!("start_page/art/previews/merlin98.png")),
        (NewTabDesign::Merlin98, Dark) => ("preview-merlin98-dark", include_bytes!("start_page/art/previews/merlin98-dark.png")),
        (NewTabDesign::Signal, Light) => ("preview-signal-light", include_bytes!("start_page/art/previews/signal-light.png")),
        (NewTabDesign::Signal, Dark) => ("preview-signal", include_bytes!("start_page/art/previews/signal.png")),
    }
}

fn new_tab_designs(chosen: NewTabDesign, window: &mut Window, cx: &mut App) -> AnyElement {
    let mut tile = |&design: &NewTabDesign| {
        let title = match design {
            NewTabDesign::Echo => "Echo",
            NewTabDesign::Keycap => "Keycap",
            NewTabDesign::Merlin98 => "Merlin 98",
            NewTabDesign::Signal => "Signal",
        };
        preview_tile(
            title,
            design == chosen,
            true,
            Preview::Page(design),
            move |cx| crate::prefs::set(cx, SimpleKey::new_tab_design, |p| p.new_tab_design = design),
            window,
            cx,
        )
    };
    div()
        .id("settings-new-tab-design")
        .role(gpui::Role::RadioGroup)
        .aria_label("New Tab design")
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(pt(space::XS))
        .py(pt(space::MD))
        // Each pair wraps as a unit, so a narrow pane gets a balanced
        // two-by-two grid instead of a single orphaned tile.
        .children(NewTabDesign::ALL.chunks(2).map(|pair| {
            div()
                .flex()
                .flex_row()
                .flex_grow(1.)
                .flex_basis(pt(settings_geometry::PREVIEW * 2. + space::XS))
                .gap(pt(space::XS))
                .children(pair.iter().map(&mut tile))
        }))
        .into_any_element()
}

/// A space colour to choose (`Swatch`): its fill with its accent as a dot.
fn swatch(accent: Accent, selected: bool, choose: impl Fn(&mut App) + 'static, theme: &Theme) -> AnyElement {
    let (fill, base) = accent_swatch(theme.mode, accent);
    let label = accent_label(accent);
    div()
        .id(ElementId::Name(format!("settings-swatch-{label}").into()))
        .role(gpui::Role::RadioButton)
        .aria_label(label)
        .aria_selected(selected)
        .cursor_pointer()
        .flex_basis(gpui::relative(0.2))
        .min_w(pt(settings_geometry::PREVIEW - space::LG))
        .flex()
        .flex_col()
        .items_center()
        .gap(pt(space::XS + space::HAIR))
        .child(
            div()
                .p(pt(space::HAIR))
                .rounded(pt(radius::PILL))
                .border(pt(geometry::FOCUS_RING))
                .border_color(color(theme.colors.get(if selected { Role::Accent } else { Role::FillTransparent })))
                .child(
                    div()
                        .size(pt(geometry::SWATCH))
                        .rounded(pt(radius::PILL))
                        .bg(color(fill))
                        .flex()
                        .items_end()
                        .justify_end()
                        .child(
                            div()
                                .size(pt(geometry::DOT + space::HAIR))
                                .rounded(pt(radius::PILL))
                                .bg(color(base))
                                .border(pt(geometry::HAIRLINE))
                                .border_color(color(theme.colors.get(Role::ContentBackground))),
                        ),
                ),
        )
        .child(text(label, TextVariant::Label, Some(if selected { Role::TextPrimary } else { Role::TextSecondary }), theme))
        .on_click(move |_, _, cx| choose(cx))
        .into_any_element()
}

/// Interface style: Classic's solid panels or Glass, each as a disc of its
/// material (`PreviewGroup` in `AppearancePane.tsx`).
fn interface_styles(chosen: InterfaceStyle, expand: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx).settings();
    let tiles: Vec<AnyElement> = [(InterfaceStyle::Classic, "Classic"), (InterfaceStyle::Glass, "Glass")]
        .into_iter()
        .map(|(style, title)| {
            let glass = style == InterfaceStyle::Glass;
            let disc = div()
                .size(pt(settings_geometry::MATERIAL))
                .rounded(pt(radius::PILL))
                .bg(color(if glass { settings_art::GLASS } else { settings_art::CLASSIC }))
                .border(pt(geometry::HAIRLINE))
                .border_color(color(if glass { settings_art::GLASS_EDGE } else { theme.colors.get(Role::SurfaceSheet) }))
                .into_any_element();
            preview_tile(
                title,
                chosen == style,
                expand,
                Preview::Wallpaper(Some(disc)),
                move |cx| crate::prefs::set(cx, SimpleKey::interface_style, |p| p.interface_style = style),
                window,
                cx,
            )
        })
        .collect();
    div()
        .id("settings-interface-style")
        .role(gpui::Role::RadioGroup)
        .aria_label("Interface style")
        .flex()
        .flex_col()
        .gap(pt(space::XS))
        .py(pt(space::MD))
        .child(
            div().ml(pt(space::XS)).child(
                text("Interface style", TextVariant::Label, Some(Role::TextSecondary), &theme)
                    .font_weight(FontWeight(font::weight::SEMIBOLD)),
            ),
        )
        .child(div().flex().flex_row().when(!expand, |row| row.flex_wrap()).gap(pt(space::XS)).children(tiles))
        .when(expand, |group| group.flex_grow(2.0).flex_basis(pt(0.0)).min_w_0())
        .into_any_element()
}

/// A share from 0 to 100% on a slider (`AmountRow`); with `reset`, a press
/// on the amount puts the default back.
fn percent_row(
    pane: &Pane,
    title: &'static str,
    value: f64,
    reset: Option<f64>,
    set: impl Fn(f64, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let theme = theme(cx).settings();
    let percent = format!("{}%", (value * 100.0).round());
    let set = Rc::new(set);
    let slide = set.clone();
    let slider = Slider::new(
        ElementId::Name(format!("settings-amount-{title}").into()),
        title,
        value,
        format!("{} percent", (value * 100.0).round()),
    )
    .on_change(move |v, _, cx| slide((v * 100.0).round() / 100.0, cx));
    let amount =
        text(percent, TextVariant::Label, Some(Role::TextSecondary), &theme).font_weight(FontWeight(font::weight::REGULAR));
    let amount = div()
        .id(ElementId::Name(format!("settings-amount-reset-{title}").into()))
        // Reserve room for 100% and the reset target's two insets.
        // This keeps adjacent tracks aligned as the values change.
        .w(pt(space::XL + space::MD + if reset.is_some() { 2.0 * space::XS } else { 0.0 }))
        .flex_none()
        .flex()
        .justify_end()
        .child(amount)
        .when_some(reset, |amount, reset| {
            let hover = color(theme.colors.get(Role::FillHover));
            amount
                .role(gpui::Role::Button)
                .aria_label(SharedString::from(format!("Reset {title} to {}%", (reset * 100.0).round())))
                .cursor_pointer()
                .py(pt(space::XS))
                .px(pt(space::XS))
                .mr(pt(-space::XS))
                .rounded(pt(radius::CONTROL))
                .hover(move |d| d.bg(hover))
                .on_click(move |_, _, cx| set(reset, cx))
        });
    FormRow::new(row_id(title), title)
        .lit(pane.lit(title))
        .control(div().flex().flex_row().items_center().gap(pt(space::MD)).child(slider).child(amount))
        .into_any_element()
}

/// A slider with its amount beside it (`AmountRow`).
fn amount_control(slider: Slider, amount: String, theme: &Theme) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::MD))
        .child(slider)
        .child(div().min_w(pt(space::XL + space::MD)).flex().justify_end().child(
            text(amount, TextVariant::Label, Some(Role::TextSecondary), theme).font_weight(FontWeight(font::weight::REGULAR)),
        ))
        .into_any_element()
}

/// The gradient over the window (`WorkspaceColourEditor`, `ThemeEditor`):
/// the showing space's own, or Appearance's in a window without spaces.
fn gradient(pane: &Pane, prefs: &ShellPrefs, look: merlin_protocol::Appearance, window: &mut Window, cx: &mut App) -> AnyElement {
    let active_id = pane.model.read(cx).state().active_space.clone();
    let active = active_id.as_ref().and_then(|id| prefs.spaces.iter().find(|s| &s.id == id)).cloned();
    let current = match &active {
        Some(space) => space.theme.clone().or_else(|| prefs.workspace_theme.clone()),
        None => prefs.workspace_theme.clone(),
    };
    let title = active.as_ref().map_or_else(|| "Window gradient".to_owned(), |s| format!("{} gradient", s.name));
    let model = pane.model.clone();
    let space_id = active.map(|s| s.id);
    let apply: ApplyTheme = Rc::new(move |value, cx| match &space_id {
        Some(id) => {
            let id = id.clone();
            model.update(cx, |model, cx| model.with_spaces(cx, |manager, facts| manager.update(facts, &id, |s| s.theme = value)));
        }
        None => crate::prefs::set(cx, SimpleKey::workspace_theme, |p| p.workspace_theme = value),
    });
    let model = pane.model.clone();
    let set_accent: SetAccent = Rc::new(move |accent, cx| set_look(&model, cx, |a| a.accent = accent));
    let rows = theme_editor(current, look.accent, set_accent, apply, window, cx);
    let body = div().flex().flex_col().gap(pt(space::SM)).py(pt(space::MD)).children(rows).into_any_element();
    pane.group("gradient", Some(title.as_str()), None, vec![body], window, cx)
}

/// Chooses the workspace colour (an accent).
pub type SetAccent = Rc<dyn Fn(Accent, &mut App)>;

/// The workspace colour and gradient editor's rows (`ThemeEditor.tsx`):
/// the accents, then the gradient's stops, colour and texture once it is
/// customised.
pub fn theme_editor(
    current: Option<WorkspaceTheme>,
    accent_now: Accent,
    set_accent: SetAccent,
    apply: ApplyTheme,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let theme = theme(cx).settings();
    let chosen = window.use_keyed_state("settings-gradient-stop", cx, |_, _| 0usize);
    let fill = |accent: Accent| accent_swatch(theme.mode, accent).0.to_hex();

    let accents = div()
        .id("settings-gradient-accents")
        .role(gpui::Role::RadioGroup)
        .aria_label("Space colour")
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(pt(space::SM))
        .children(ACCENTS.iter().map(|accent| {
            let accent = *accent;
            let on = current.is_none() && accent_now == accent;
            let (set_accent, apply) = (set_accent.clone(), apply.clone());
            div()
                .id(ElementId::Name(format!("settings-gradient-accent-{}", accent_label(accent)).into()))
                .role(gpui::Role::RadioButton)
                .aria_label(accent_label(accent))
                .aria_selected(on)
                .cursor_pointer()
                .size(pt(geometry::SWATCH))
                .rounded(pt(radius::PILL))
                .flex()
                .items_center()
                .justify_center()
                .border(pt(if on { geometry::FOCUS_RING } else { geometry::HAIRLINE }))
                .border_color(color(theme.colors.get(if on { Role::Accent } else { Role::BorderSubtle })))
                .bg(color(accent_swatch(theme.mode, accent).0))
                .when(on, |d| {
                    d.child(icon("checkmark", Role::TextPrimary, IconSize::Small, IconWeight::Semibold, &theme, window, cx))
                })
                .on_click(move |_, _, cx| {
                    set_accent(accent, cx);
                    apply(None, cx);
                })
        }));
    let mut rows: Vec<AnyElement> = vec![accents.into_any_element()];
    match current {
        None => {
            let (apply, chosen, start) = (apply.clone(), chosen.clone(), fill(accent_now));
            rows.push(
                div()
                    .flex()
                    .child(Button::new("settings-gradient-customize", "Customize colour…").size(ButtonSize::Small).on_click(
                        move |_, _, cx| {
                            chosen.update(cx, |c, _| *c = 0);
                            apply(Some(WorkspaceTheme::new(start.clone())), cx);
                        },
                    ))
                    .into_any_element(),
            );
        }
        Some(gradient) => {
            let stop = (*chosen.read(cx)).min(gradient.stops.len().saturating_sub(1));
            let (hue, saturation, lightness) = to_hsl(&gradient.stops[stop]);
            let stops = gradient.stops.iter().enumerate().map(|(index, hex)| {
                let chosen = chosen.clone();
                let on = index == stop;
                div()
                    .id(ElementId::Name(format!("settings-gradient-stop-{index}").into()))
                    .role(gpui::Role::Button)
                    .aria_label(SharedString::from(format!("Colour stop {}", index + 1)))
                    .aria_selected(on)
                    .cursor_pointer()
                    .size(pt(geometry::CONTROL))
                    .rounded(pt(radius::PILL))
                    .bg(color(Rgba::parse_opaque_hex(hex).unwrap_or(Rgba::hex(0))))
                    .border(pt(if on { geometry::FOCUS_RING } else { geometry::HAIRLINE }))
                    .border_color(color(theme.colors.get(if on { Role::FocusRing } else { Role::BorderSubtle })))
                    .on_click(move |_, _, cx| {
                        chosen.update(cx, |c, cx| {
                            *c = index;
                            cx.notify();
                        })
                    })
            });
            let (add_apply, add_theme, add_chosen, ocean) =
                (apply.clone(), gradient.clone(), chosen.clone(), fill(Accent::Ocean));
            let (remove_apply, remove_theme, remove_chosen) = (apply.clone(), gradient.clone(), chosen.clone());
            let reset_apply = apply.clone();
            rows.push(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(pt(space::SM))
                    .children(stops)
                    .child(
                        Button::new("settings-gradient-add", "Add colour")
                            .size(ButtonSize::Small)
                            .disabled(gradient.stops.len() >= MOST_STOPS)
                            .on_click(move |_, _, cx| {
                                add_chosen.update(cx, |c, _| *c = add_theme.stops.len());
                                add_apply(Some(add_theme.with_added(ocean.clone())), cx);
                            }),
                    )
                    .child(
                        Button::new("settings-gradient-remove", "Remove")
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Ghost)
                            .disabled(gradient.stops.len() <= 1)
                            .on_click(move |_, _, cx| {
                                remove_chosen.update(cx, |c, _| *c = stop.saturating_sub(1));
                                remove_apply(Some(remove_theme.without(stop)), cx);
                            }),
                    )
                    .child(
                        Button::new("settings-gradient-reset", "Reset")
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Ghost)
                            .on_click(move |_, _, cx| reset_apply(None, cx)),
                    )
                    .into_any_element(),
            );
            let edit = {
                let (apply, gradient) = (apply.clone(), gradient.clone());
                Rc::new(move |hue: f64, saturation: f64, lightness: f64, cx: &mut App| {
                    apply(Some(gradient.with_stop(stop, to_hex(hue, saturation, lightness))), cx)
                })
            };
            let wheel_edit = edit.clone();
            let wheel = colour_wheel(&gradient.stops[stop], move |h, s, cx| wheel_edit(h, s, lightness, cx), window, cx);
            let (e1, e2, e3) = (edit.clone(), edit.clone(), edit.clone());
            let sliders = div()
                .flex_grow(1.0)
                .flex_basis(pt(geometry::SLIDER + settings_geometry::PREVIEW))
                .min_w(pt(geometry::SLIDER))
                .flex()
                .flex_col()
                .gap(pt(space::XS))
                .child(editor_slider(
                    "Hue",
                    hue / 360.0,
                    format!("{}°", hue.round()),
                    move |v, cx| e1(v * 360.0, if saturation > 0.0 { saturation } else { 0.55 }, lightness, cx),
                    &theme,
                ))
                .child(editor_slider(
                    "Saturation",
                    saturation,
                    percent(saturation),
                    move |v, cx| e2(hue, v, lightness, cx),
                    &theme,
                ))
                .child(editor_slider(
                    "Lightness",
                    lightness,
                    percent(lightness),
                    move |v, cx| e3(hue, saturation, v, cx),
                    &theme,
                ));
            rows.push(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(pt(space::MD))
                    .py(pt(space::SM))
                    .child(wheel)
                    .child(sliders)
                    .into_any_element(),
            );
            let field = |name: &'static str, value: f64, display: String, set: fn(&mut WorkspaceTheme, f64)| {
                let (apply, gradient) = (apply.clone(), gradient.clone());
                editor_slider(
                    name,
                    value,
                    display,
                    move |v, cx| {
                        let mut next = gradient.clone();
                        set(&mut next, v);
                        apply(Some(next), cx);
                    },
                    &theme,
                )
            };
            rows.push(
                field("Intensity", gradient.intensity, percent(gradient.intensity), |t, v| t.intensity = v).into_any_element(),
            );
            rows.push(
                field("Pass-through blur", gradient.translucency, percent(gradient.translucency), |t, v| t.translucency = v)
                    .into_any_element(),
            );
            rows.push(field("Noise", gradient.noise, percent(gradient.noise), |t, v| t.noise = v).into_any_element());
            let texture_titles: Vec<(String, String)> =
                TEXTURES.iter().map(|t| ((*t).to_owned(), format!("{}{}", t[..1].to_uppercase(), &t[1..]))).collect();
            let (apply_texture, texture_theme) = (apply.clone(), gradient.clone());
            rows.push(
                div()
                    .flex()
                    .child(
                        PopUp::new(
                            "settings-gradient-texture",
                            "Texture",
                            gradient.texture.clone(),
                            texture_titles.into_iter().map(|(v, t)| (SharedString::from(v), SharedString::from(t))).collect(),
                        )
                        .on_change(move |value, _, cx| {
                            let mut next = texture_theme.clone();
                            next.texture = value.to_string();
                            apply_texture(Some(next), cx);
                        }),
                    )
                    .into_any_element(),
            );
            rows.push(
                field("Direction", gradient.angle / 360.0, format!("{}°", gradient.angle), |t, v| t.angle = (v * 360.0).round())
                    .into_any_element(),
            );
        }
    }
    rows
}

/// Sets the gradient: the space's own, or the window's.
pub type ApplyTheme = Rc<dyn Fn(Option<WorkspaceTheme>, &mut App)>;

fn percent(value: f64) -> String {
    format!("{}%", (value * 100.0).round())
}

/// A labelled slider in the gradient editor.
fn editor_slider(
    label: &'static str,
    value: f64,
    display: String,
    change: impl Fn(f64, &mut App) + 'static,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .min_h(pt(geometry::CONTROL))
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_x(pt(space::SM))
        .child(text(label, TextVariant::Label, None, theme))
        .child(
            Slider::new(ElementId::Name(format!("settings-gradient-{label}").into()), label, value, display)
                .on_change(move |v, _, cx| change(v, cx)),
        )
}

/// The hue and saturation wheel: pressing or dragging on it picks the
/// colour at the pointer, the hue by angle and the saturation by distance.
fn colour_wheel(hex: &str, pick: impl Fn(f64, f64, &mut App) + 'static, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx).settings();
    let size = settings_geometry::COLOUR_WHEEL;
    let half = size / 2.0;
    let (hue, saturation, _) = to_hsl(hex);
    let bounds = window.use_keyed_state("settings-wheel-bounds", cx, |_, _| gpui::Bounds::<gpui::Pixels>::default());
    let dragging = window.use_keyed_state("settings-wheel-drag", cx, |_, _| false);
    let pick = Rc::new(pick);
    let at = {
        let bounds = bounds.clone();
        let pick = pick.clone();
        move |position: gpui::Point<gpui::Pixels>, cx: &mut App| {
            let b = *bounds.read(cx);
            let radius = f32::from(b.size.width) / 2.0;
            if radius <= 0.0 {
                return;
            }
            let x = f64::from(f32::from(position.x - b.origin.x) - radius);
            let y = f64::from(f32::from(position.y - b.origin.y) - radius);
            pick((y.atan2(x).to_degrees() + 360.0) % 360.0, (x.hypot(y) / f64::from(radius)).min(1.0), cx);
        }
    };
    let (down, moved) = (at.clone(), at);
    let (start, drag, stop, stop_out) = (dragging.clone(), dragging.clone(), dragging.clone(), dragging);
    let record = bounds.clone();
    let wheel = picture("settings-hue-wheel", HUE_WHEEL, None, cx)
        .map(|image| picture_element(image).absolute().inset_0().size_full().into_any_element());
    let knob = (hue.to_radians(), saturation);
    let marker = div()
        .absolute()
        .left(pt(half + half * (knob.1 * knob.0.cos()) as f32 - space::SM))
        .top(pt(half + half * (knob.1 * knob.0.sin()) as f32 - space::SM))
        .size(pt(space::LG))
        .rounded(pt(radius::PILL))
        .bg(color(Rgba::parse_opaque_hex(hex).unwrap_or(Rgba::hex(0))))
        .border(pt(geometry::FOCUS_RING))
        .border_color(color(theme.colors.get(Role::FillThumb)));
    div()
        .id("settings-colour-wheel")
        .role(gpui::Role::Slider)
        .aria_label("Colour")
        .relative()
        .size(pt(size))
        .flex_none()
        .children(wheel)
        .child(marker)
        .child(gpui::canvas(move |b, _, cx| record.update(cx, |r, _| *r = b), |_, _, _, _| {}).absolute().inset_0())
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            start.update(cx, |d, _| *d = true);
            down(event.position, cx);
        })
        .on_mouse_move(move |event: &gpui::MouseMoveEvent, _, cx| {
            if *drag.read(cx) && event.pressed_button == Some(MouseButton::Left) {
                moved(event.position, cx);
            }
        })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| stop.update(cx, |d, _| *d = false))
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| stop_out.update(cx, |d, _| *d = false))
        .into_any_element()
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
        .flex_wrap()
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

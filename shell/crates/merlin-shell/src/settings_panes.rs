//! Settings' larger sections: General, Appearance and the config file.

use std::rc::Rc;

use gpui::{AnyElement, App, Entity, SharedString, Window, div, prelude::*};
use merlin_macos::services::{LoginItem, choose_save_file, is_default_browser, login_item, make_default_browser, set_login_item};
use merlin_protocol::Request;
use merlin_protocol::validate::Answer;
use merlin_protocol::vocabulary::{BooleanOption, PreferenceKey};
use merlin_state::app_icons::VARIANTS;
use merlin_state::bookmarks::{ExportOutcome, export_status};
use merlin_state::prefs::{
    Choice, CtrlTabLayout, CtrlTabMode, OpenPageReturn, PeekModifier, SearchPreference, ShellPrefs, SimpleKey, TabTidyHours,
};
use merlin_state::private_site_prefs::{private_session, site_prefs};
use merlin_state::settings::tilde;
use merlin_theme::Role;
use merlin_theme::motion::marks::seal as seal_motion;
use merlin_theme::tokens::{geometry, radius, space};

use gpui::{ElementId, FontWeight};
use merlin_protocol::calls::Call;
use merlin_protocol::vocabulary::AppearanceMode;
use merlin_state::prefs::{
    AddressBarPlace, BarSize, BookmarksBarWhen, CommandBarPlace, InterfaceStyle, NewTabDesign, NewTabPosition, PAGE_FRAME,
    SIDEBAR_WIDTH, ScrollBars, SidebarFold, TabGlow, ToolbarColor,
};
use merlin_theme::Theme;
use merlin_theme::tokens::{font, pictures, settings_geometry};
use merlin_ui::artwork::picture_in_space;
use merlin_ui::button::{Button, ButtonSize, ButtonVariant, frame_probe};
use merlin_ui::carry::{Carries, CarryButton};
use merlin_ui::fold::fold;
use merlin_ui::motion::use_since;
use merlin_ui::scenery::Shows;
use merlin_ui::showcase::{Face, Sample, Scenes, Showcase, use_scenes};
use merlin_ui::slider::Slider;
use merlin_ui::style::{TextVariant, color, text};

use crate::model::WindowModel;
use merlin_ui::controls::Segment;
use merlin_ui::feedback::{NoticeTone, notice, shake};
use merlin_ui::field::{Field, TextField};
use merlin_ui::icon::IconSize;
use merlin_ui::mistake::{Wrong, mistake};
use merlin_ui::overlay::{FormRow, section_header};
use merlin_ui::seal::seal;
use merlin_ui::style::{pt, theme};
use merlin_ui::waiting::{Mood, said};
use merlin_ui::worn::{Dress, looks};

use crate::settings::{
    Data, Pane, ask, ask_within, load_config, now_ms, open_page, page_link, popup_row, row_id, segmented_row, set, set_option,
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
        segmented_row(
            pane,
            "Control-Tab layout",
            "Control-Tab layout",
            Some("Every open tab as a card, five to a row, or one under the other.".into()),
            false,
            prefs.ctrl_tab_layout,
            vec![Segment::new(CtrlTabLayout::Grid, "Grid"), Segment::new(CtrlTabLayout::Vertical, "Vertical")],
            shell(SimpleKey::ctrl_tab_layout, |p, layout| p.ctrl_tab_layout = layout),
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
        toggle_row(
            pane,
            "Keep pinned tabs on their site",
            Some("Links to other sites open in a new tab. Signing in stays in the pinned one.".into()),
            prefs.pinned_tabs_stay,
            false,
            shell(SimpleKey::pinned_tabs_stay, |p, on| p.pinned_tabs_stay = on),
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
    ];
    parts.push(pane.group("tabs", Some("Tabs and links"), None, tabs, window, cx));
    parts.extend(crate::link_rules::groups(pane, &prefs, window, cx));
    parts.push(crate::compact::group(pane, &prefs, window, cx));
    parts.push(crate::translate_settings::group(pane, &prefs, window, cx));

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
        segmented_row(
            pane,
            "When a page is already open",
            "When a page is already open",
            Some("What Return does with it in the address field and on a new tab. ⌘Return does the other.".into()),
            false,
            prefs.open_page_return,
            vec![Segment::new(OpenPageReturn::Switch, "Switch to its tab"), Segment::new(OpenPageReturn::Open, "Open it again")],
            shell(SimpleKey::open_page_return, |p, v| p.open_page_return = v),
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
    use merlin_state::updates::{Status, Step};
    let state = crate::updates::state(cx);
    let ready = state.version.is_some();
    let channel = if crate::updates::channel(cx) == merlin_state::updates::Channel::Beta { "beta" } else { "stable" };
    let detail = state.detail(|ms| merlin_macos::dates::date_and_time(ms as f64));
    // One button all the way: it looks, fills up and ends in a tick.
    let step = state.step();
    let installs = step == Step::Install;
    let control = CarryButton::new(
        "settings-updates-button",
        match step {
            Step::Check => Carries::Ready("Check Now".into()),
            Step::Checking => Carries::Busy("Checking".into()),
            Step::Install => Carries::Next("Update and Restart".into()),
            Step::Getting(version) => Carries::Filling(format!("Getting {version}").into(), f64::from(state.received) / 100.0),
            Step::Restarting => Carries::Done("Restarting".into()),
        },
    )
    .disabled(!ready)
    .on_click(move |_, _, cx| if installs { crate::updates::install(cx) } else { crate::updates::check(cx) });
    // The app's icon leads it, as the one chosen in Appearance.
    let leading = crate::app_icon::picture(crate::app_icon::current())
        .map(|path| gpui::img(std::path::PathBuf::from(path)).size(pt(geometry::CONTROL_LARGE)).flex_none().into_any_element());
    let mood = match state.status {
        Status::Checking => Mood::Busy,
        Status::Current => Mood::Done,
        _ => Mood::Plain,
    };
    let says = said("settings-updates-says", detail, mood, TextVariant::Label, Some(Role::TextSecondary), window, cx);
    let mut row = FormRow::new(row_id("Merlin"), state.title()).says(says).control(control);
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
        !ready || state.status == Status::Installing,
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
    let since = use_since("default-browser-since", is_default, true, window, cx);
    let wanted = pane.data.update(cx, |d, _| (is_default && std::mem::take(&mut d.default_wanted)).then_some(d.default_button));
    if let Some(Some(place)) = wanted {
        // The person said yes to macOS.
        pane.model.update(cx, |model, cx| model.throw_petals(place, cx));
    }
    let mut row = FormRow::new(
        row_id("Default browser"),
        if is_default { "Merlin is your default browser" } else { "Use Merlin as your default browser" },
    );
    if is_default {
        row = row.control(seal(since.filter(|_| !theme.reduce_motion), IconSize::Large.points(), &theme, window));
    } else {
        let (data, placed) = (pane.data.clone(), pane.data.clone());
        let button = Button::new("settings-make-default", "Set Merlin as Default").on_click(move |_, _, cx| {
            make_default_browser();
            data.update(cx, |d, cx| {
                d.default_browser = None;
                d.default_wanted = true;
                cx.notify();
            });
            await_default(&data, cx);
        });
        let probe = frame_probe(Rc::new(move |place, _, cx| placed.update(cx, |d, _| d.default_button = Some(place))));
        row = row
            .detail("Links from other apps open in Merlin. macOS asks you to confirm.")
            .control(div().relative().child(button).child(probe));
    }
    pane.group("default-browser", Some("Default browser"), None, vec![row.into_any_element()], window, cx)
}

/// Asks macOS again and again, for a while, until the person has said yes.
fn await_default(data: &Data, cx: &mut App) {
    let data = data.downgrade();
    cx.spawn(async move |cx| {
        for _ in 0..seal_motion::ASKS {
            cx.background_executor().timer(seal_motion::ASKS_EVERY).await;
            let waits = data.update(cx, |d, cx| {
                if d.default_wanted && is_default_browser() {
                    d.default_browser = None;
                    cx.notify();
                    return false;
                }
                d.default_wanted
            });
            if !matches!(waits, Ok(true)) {
                return;
            }
        }
        let _ = data.update(cx, |d, _| d.default_wanted = false);
    })
    .detach();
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
    if pane.data.read(cx).arc {
        let model = pane.model.clone();
        rows.insert(
            1,
            FormRow::new(row_id(crate::arc_spaces::TITLE), crate::arc_spaces::TITLE)
                .lit(pane.lit(crate::arc_spaces::TITLE))
                .detail("Each with its name, colour, folders and tabs. You choose which.")
                .control(
                    Button::new("settings-arc", "Choose…")
                        .on_click(move |_, _, cx| model.update(cx, |model, cx| model.find_arc_spaces(cx))),
                )
                .into_any_element(),
        );
    }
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

/// Settings › Appearance (`AppearancePane.tsx`): how Merlin looks, chosen
/// from pictures of it, then the toolbar, tabs, bookmarks, the page frame,
/// the selected tab's glow, scroll bars, the space colour and its gradient.
pub fn appearance(pane: &Pane, card_width: f32, top: bool, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let prefs = crate::prefs::get(cx);
    let Some(look) = pane.model.read(cx).snapshot().map(|s| s.appearance) else { return Vec::new() };
    let mut parts = Vec::new();
    // Liquid Glass needs macOS 26: before it the style isn't offered.
    let liquid = merlin_macos::system::liquid_glass();
    let space = pane.model.read(cx).state().active_space.clone();
    let space = merlin_state::workspace_theme::space_theme(&prefs.spaces, space.as_deref(), prefs.workspace_theme.as_ref());
    let tint = if prefs.glass_tint_with_theme { prefs.glass_tint_amount } else { 0.0 };
    let scenes = use_scenes("settings-scenes", looks(&theme(cx), space, !top, tint), window, cx);
    let inner = card_width - 2.0 * space::MD;
    let card = look_card(pane, &prefs, look, &scenes, inner, top, liquid, window, cx);
    parts.push(pane.group("appearance", Some("Appearance"), None, vec![card], window, cx));
    let dress = Dress::of(&theme(cx), space, false);
    let theme = theme(cx).settings();

    let new_tab = vec![
        new_tab_designs(prefs.new_tab_design, &dress, &scenes, inner, window, cx),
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
    let folding = segmented_row(
        pane,
        "Hiding the Sidebar",
        "Hiding the sidebar",
        Some(match prefs.sidebar_fold {
            SidebarFold::Icons => "⌘S folds it to its icons. Point at them and their names come out.".into(),
            SidebarFold::Hidden => "⌘S hides it. Move the pointer to the window’s left edge and it comes back.".into(),
        }),
        false,
        prefs.sidebar_fold,
        vec![Segment::new(SidebarFold::Icons, "Keep icons"), Segment::new(SidebarFold::Hidden, "Hide it all")],
        move |fold, cx| crate::prefs::set(cx, SimpleKey::sidebar_fold, |p| p.sidebar_fold = fold),
    );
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
    if !top {
        tabs.push(folding);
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
                    Slider::new("settings-page-frame", "Frame around the page", prefs.page_frame / PAGE_FRAME.1, spoken)
                        .amount(amount.clone())
                        .home(PAGE_FRAME.2 / PAGE_FRAME.1)
                        .on_change(|v, _, cx| {
                            let frame = (v * PAGE_FRAME.1).round();
                            crate::prefs::set(cx, SimpleKey::page_frame, |p| p.page_frame = frame)
                        }),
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

    parts.push(crate::space_colours::group(pane, card_width, top, window, cx));
    parts.extend(app_icons(pane, &scenes, inner, window, cx));
    parts
}

/// The top of Appearance: the colour scheme, where the tabs are and what
/// panels are made of. Each is a picture of this person's own Merlin with
/// that one thing changed, so a choice in one row shows in the others.
#[allow(clippy::too_many_arguments)]
fn look_card(
    pane: &Pane,
    prefs: &ShellPrefs,
    look: merlin_protocol::Appearance,
    scenes: &Entity<Scenes>,
    inner: f32,
    top: bool,
    liquid: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let rule = {
        let ink = color(theme(cx).settings().colors.get(Role::BorderSubtle));
        move || div().flex_none().h(pt(geometry::HAIRLINE)).bg(ink)
    };
    let row = || div().w_full().pt(pt(pictures::ABOVE)).pb(pt(pictures::BELOW));

    let scheme = |mode, name, shows| {
        let model = pane.model.clone();
        Sample::new(name, look.mode == mode, Face::Scene(shows), move |cx| set_look(&model, cx, |a| a.mode = mode))
    };
    let schemes = Showcase::new("settings-colour-scheme", "Colour scheme", scenes)
        .measures(pictures::SCHEME, pictures::GAP)
        .lit(pane.lit("Colour scheme"))
        .samples([
            scheme(AppearanceMode::System, "Auto", Shows::Auto),
            scheme(AppearanceMode::Light, "Light", Shows::Light),
            scheme(AppearanceMode::Dark, "Dark", Shows::Dark),
        ]);

    let place = |value: &'static str, name, shows| {
        let (data, model) = (pane.data.clone(), pane.model.clone());
        Sample::new(name, top == (value == "top"), Face::Scene(shows), move |cx| {
            set(&data, &model, PreferenceKey::Tabs, serde_json::json!(value), cx)
        })
    };
    let tabs = Showcase::new("settings-tab-position", "Tabs", scenes)
        .measures(pictures::CHOICE, pictures::PAIR_GAP)
        .lit(pane.lit("Tab position"))
        .samples([place("side", "Sidebar", Shows::Sidebar), place("top", "Top", Shows::Top)]);

    let style = |style, name, shows| {
        Sample::new(name, prefs.interface_style == style, Face::Scene(shows), move |cx| {
            crate::prefs::set(cx, SimpleKey::interface_style, |p| p.interface_style = style)
        })
    };
    let styles = liquid.then(|| {
        Showcase::new("settings-interface-style", "Interface style", scenes)
            .measures(pictures::CHOICE, pictures::PAIR_GAP)
            .lit(pane.lit("Interface style"))
            .samples([
                style(InterfaceStyle::Classic, "Classic", Shows::Classic),
                style(InterfaceStyle::Glass, "Glass", Shows::Glass),
            ])
    });
    // Side by side while their pictures stay large enough to tell apart.
    let half = (inner - 2.0 * pictures::GROUPS - geometry::HAIRLINE) / 2.0;
    let beside = half >= 2.0 * (pictures::NARROWEST + pictures::RING) + pictures::PAIR_GAP;
    let cell = || div().min_w_0().when(beside, |cell| cell.flex_1());
    let pair = row()
        .flex()
        .map(|pair| if beside { pair.flex_row().gap(pt(pictures::GROUPS)) } else { pair.flex_col().gap(pt(pictures::ABOVE)) })
        .child(cell().child(tabs))
        .when(beside && liquid, |pair| pair.child(rule().h_auto().w(pt(geometry::HAIRLINE))))
        .children(styles.map(|styles| cell().child(styles)));

    // What only glass has unfolds under it.
    let still = theme(cx).reduce_motion;
    let glassy = liquid && prefs.interface_style == InterfaceStyle::Glass;
    let glassy = fold("settings-glass-rows", glassy, still, window, cx, |window, cx| {
        let amount = fold("settings-glass-amount", prefs.glass_tint_with_theme, still, window, cx, |_, cx| {
            let set = |v, cx: &mut App| crate::prefs::set(cx, SimpleKey::glass_tint_amount, |p| p.glass_tint_amount = v);
            let amount = percent_row(pane, "Tint amount", prefs.glass_tint_amount, set, cx);
            div().flex().flex_col().child(rule()).child(amount).into_any_element()
        });
        let tint = toggle_row(pane, "Tint glass with the space colour", None, prefs.glass_tint_with_theme, false, |on, cx| {
            crate::prefs::set(cx, SimpleKey::glass_tint_with_theme, |p| p.glass_tint_with_theme = on)
        });
        div().flex().flex_col().child(rule()).child(tint).children(amount).into_any_element()
    });
    let model = pane.model.clone();
    let calm = toggle_row(pane, "Reduce motion", None, look.reduce_motion, false, move |on, cx| {
        set_look(&model, cx, |a| a.reduce_motion = on)
    });
    div()
        .flex()
        .flex_col()
        .child(row().child(schemes))
        .child(rule())
        .child(pair)
        .children(glassy)
        .child(rule())
        .child(calm)
        .into_any_element()
}

/// How many small pictures stand in a row: four, or two where those would be
/// too small.
fn in_a_row(inner: f32) -> u16 {
    let four = 4.0 * settings_geometry::PREVIEW + 3.0 * pictures::GAP + 2.0 * pictures::RING;
    if inner >= four { 4 } else { 2 }
}

/// The app icon (`AppIconSection`), shown in the Dock and the app switcher.
fn app_icons(pane: &Pane, scenes: &Entity<Scenes>, inner: f32, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let current = crate::app_icon::current();
    let icons: Vec<Sample> = VARIANTS
        .iter()
        .filter_map(|(id, name)| {
            let path = crate::app_icon::picture(id)?;
            let data = pane.data.clone();
            let art = gpui::img(std::path::PathBuf::from(path)).size(pt(geometry::APP_ICON)).into_any_element();
            Some(Sample::new(*name, *id == current, Face::Stands(art), move |cx| {
                crate::app_icon::set(id);
                data.update(cx, |_, cx| cx.notify());
            }))
        })
        .collect();
    if icons.len() < 2 {
        return None;
    }
    let icons = Showcase::new("settings-app-icons", "App icon", scenes)
        .untitled()
        .measures(settings_geometry::PREVIEW_HEIGHT, pictures::GAP)
        .across(in_a_row(inner))
        .samples(icons);
    let icons = div().py(pt(space::SM)).child(icons).into_any_element();
    Some(pane.group(
        "app-icon",
        Some("App Icon"),
        Some("Shown in the Dock and the app switcher. The Dock keeps it after you quit.".into()),
        vec![icons],
        window,
        cx,
    ))
}

/// Changes Merlin's appearance (scheme, accent, Reduce Motion) in Chromium,
/// which every window then shows.
pub(crate) fn set_look(model: &Entity<WindowModel>, cx: &mut App, edit: impl FnOnce(&mut merlin_protocol::Appearance)) {
    let Some(mut look) = model.read(cx).snapshot().map(|s| s.appearance) else { return };
    edit(&mut look);
    model.update(cx, |model, cx| {
        model.run(Call::AppearanceSet(look), cx);
    });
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

/// The New Tab designs, each in what the page wears in this window's Space.
fn new_tab_designs(
    chosen: NewTabDesign,
    dress: &Dress,
    scenes: &Entity<Scenes>,
    inner: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let mode = theme(cx).mode;
    let designs: Vec<Sample> = NewTabDesign::ALL
        .iter()
        .copied()
        .map(|design| {
            let title = match design {
                NewTabDesign::Echo => "Echo",
                NewTabDesign::Keycap => "Keycap",
                NewTabDesign::Merlin98 => "Merlin 98",
                NewTabDesign::Signal => "Signal",
            };
            let (name, bytes) = new_tab_preview(design, mode);
            let image = picture_in_space(name, bytes, dress.tint, window, cx);
            let face = Face::Picture(image, crate::start_page::surface(design, mode, dress));
            Sample::new(title, design == chosen, face, move |cx| {
                crate::prefs::set(cx, SimpleKey::new_tab_design, |p| p.new_tab_design = design)
            })
        })
        .collect();
    let designs = Showcase::new("settings-new-tab-design", "New Tab design", scenes)
        .untitled()
        .measures(settings_geometry::PREVIEW_HEIGHT, pictures::GAP)
        .across(in_a_row(inner))
        .samples(designs);
    div().py(pt(space::SM)).child(designs).into_any_element()
}

/// A share from 0 to 100% on a slider (`AmountRow`).
fn percent_row(pane: &Pane, title: &'static str, value: f64, set: impl Fn(f64, &mut App) + 'static, cx: &App) -> AnyElement {
    let theme = theme(cx).settings();
    let percent = (value * 100.0).round();
    let id = ElementId::Name(format!("settings-amount-{title}").into());
    let slider = Slider::new(id, title, value, format!("{percent} percent"))
        .amount(format!("{percent}%"))
        .on_change(move |v, _, cx| set((v * 100.0).round() / 100.0, cx));
    FormRow::new(row_id(title), title)
        .lit(pane.lit(title))
        .control(amount_control(slider, format!("{percent}%"), &theme))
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
    // Why it wasn't saved unfolds over the editor, and goes with the next key.
    let wrong = result.clone().filter(|error| !error.is_empty()).map(Wrong::new);
    let wrong = mistake("settings-config-result", wrong, space::XS, &theme, window, cx);
    if result.is_some_and(|error| error.is_empty()) {
        let saved = "Saved. Every window has reloaded the config.";
        notes.push(notice("settings-config-saved", NoticeTone::Info, saved, window, cx).into_any_element());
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
        div().flex().flex_col().gap(pt(space::MD)).children(notes).child(div().children(wrong).child(editor)).into_any_element(),
    ]
}

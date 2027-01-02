//! Settings (`settings/Settings.tsx`, `SettingsLayout.tsx`): a sheet with
//! its sections down the side, a search over every setting, Back and
//! Forward through where it has been, and the sections themselves. The
//! preferences come from Chromium each time it opens; a change is sent and
//! Chromium's answer shown.

use gpui::{AnyElement, App, AppContext as _, Context, ElementId, Entity, SharedString, Window, div, prelude::*};
use merlin_protocol::calls::OptionValue;
use merlin_protocol::validate::Answer;
use merlin_protocol::vocabulary::{BooleanOption, ClearDataType, PreferenceKey};
use merlin_protocol::{ConfigFile, Preferences, Request, Workspace};
use merlin_state::clear_data::{ClearRange, what_goes, what_goes_alone};
use merlin_state::settings::{FILTER_LISTS, History, Hit, Navigation, Section, os_name, results_title, search, with_list};
use merlin_state::store::Panel;
use merlin_theme::Role;
use merlin_theme::motion::marks::hold;
use merlin_theme::motion::presence;
use merlin_theme::tokens::{geometry, settings_art, settings_geometry as size, space};
use merlin_ui::artwork::{picture, picture_element};
use merlin_ui::button::{Button, ButtonSize, ButtonVariant};
use merlin_ui::carry::{Carries, CarryButton};
use merlin_ui::controls::{Checkbox, PopUp, Segment, Segmented, Toggle};
use merlin_ui::feedback::{NoticeTone, notice};
use merlin_ui::field::{Field, FieldEvent, TextField};
use merlin_ui::fold::fold;
use merlin_ui::give::{stretchy, use_give};
use merlin_ui::highlight::{Highlight, use_highlight};
use merlin_ui::hold::Grip;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::leaving::use_held;
use merlin_ui::motion::use_travel;
use merlin_ui::overlay::{FormRow, Sheet, form_group, section_header, sheet_body};
use merlin_ui::press::Interaction;
use merlin_ui::rows::ListRow;
use merlin_ui::style::{Radius, TextVariant, ThemeScope, Tokens, Weight, color, pt, spoken, text, theme};
use merlin_ui::waiting::{Mood, said};

use crate::model::WindowModel;

/// Each section's picture in the sidebar.
const ART: [(Section, &str, &[u8]); 9] = [
    (Section::General, "settings-general", include_bytes!("../../../assets/settings/art/general.png")),
    (Section::Appearance, "settings-appearance", include_bytes!("../../../assets/settings/art/appearance.png")),
    (Section::Privacy, "settings-privacy", include_bytes!("../../../assets/settings/art/privacy.png")),
    (Section::Blocking, "settings-blocking", include_bytes!("../../../assets/settings/art/blocking.png")),
    (Section::Performance, "settings-performance", include_bytes!("../../../assets/settings/art/performance.png")),
    (Section::Extensions, "settings-extensions", include_bytes!("../../../assets/settings/art/extensions.png")),
    (Section::Workspaces, "settings-workspaces", include_bytes!("../../../assets/settings/art/workspaces.png")),
    (Section::Keys, "settings-keys", include_bytes!("../../../assets/settings/art/keys.png")),
    (Section::Config, "settings-config", include_bytes!("../../../assets/settings/art/config.png")),
];

/// What Settings has read and is doing. Fresh each time it opens.
#[derive(Default)]
pub struct SettingsData {
    pub history: History,
    pub prefs: Option<Preferences>,
    pub prefs_error: Option<String>,
    /// The last change's error, until the next.
    pub action_error: Option<String>,
    pub busy: bool,
    /// An option written to the config file that it refused.
    pub option_error: Option<String>,

    pub clear_range: Option<ClearRange>,
    pub clear_skipped: Vec<ClearDataType>,
    pub clearing: Clearing,

    pub workspaces: Option<Vec<Workspace>>,
    /// The saved space VoiceOver asked to delete, until it is answered.
    pub workspace_asked: Option<String>,
    loading_workspaces: bool,
    pub workspaces_error: Option<String>,

    pub config: Option<ConfigFile>,
    pub config_error: Option<String>,
    pub config_result: Option<String>,
    pub config_refused: usize,

    pub sleeping: Option<(usize, usize, f64)>,
    /// The preferences are to be read again (the config file changed).
    pub reload_prefs: bool,
    /// Arc has left spaces on this Mac.
    pub arc: bool,

    pub login: Option<merlin_macos::services::LoginItem>,
    pub login_error: Option<String>,
    /// Whether Merlin is the default browser, and when that was asked.
    pub default_browser: Option<(bool, f64)>,
    /// macOS was asked from here to make it that, and where the button is.
    pub default_wanted: bool,
    pub default_button: Option<merlin_ui::popover::Frame>,
    pub export: Option<merlin_state::bookmarks::ExportOutcome>,
    /// The space colour's mixer is open.
    pub mixing: bool,
    pub links: crate::link_rules::LinkRulesData,
    pub blocking: crate::own_blocking::BlockingData,
    pub shortcut: crate::compact::Recording,
    pub translations: crate::translate_settings::Kept,
}

/// How clearing data is getting on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Clearing {
    #[default]
    Not,
    /// VoiceOver can't hold the button down, so it is asked.
    Asked,
    Now,
    Done,
}

pub type Data = Entity<SettingsData>;

pub struct SettingsView {
    open: bool,
    pub search_field: Entity<TextField>,
    pub config_field: Entity<TextField>,
    pub data: Data,
}

impl std::fmt::Debug for SettingsView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsView").field("open", &self.open).finish_non_exhaustive()
    }
}

/// Sends a request and hands its answer to `then`; a failure is the
/// section's error.
pub fn ask(
    data: &Data,
    model: &Entity<WindowModel>,
    request: Request,
    then: impl FnOnce(&mut SettingsData, Answer) + 'static,
    cx: &mut App,
) {
    ask_within(data, model, request, merlin_protocol::client::REQUEST_TIMEOUT, then, cx);
}

/// [`ask`], waiting up to `timeout` for the answer.
pub fn ask_within(
    data: &Data,
    model: &Entity<WindowModel>,
    request: Request,
    timeout: std::time::Duration,
    then: impl FnOnce(&mut SettingsData, Answer) + 'static,
    cx: &mut App,
) {
    data.update(cx, |d, cx| {
        d.busy = true;
        d.action_error = None;
        cx.notify();
    });
    let answer = model.read(cx).engine().clone().request_within(&request, timeout, cx);
    let data = data.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        data.update(cx, |d, cx| {
            d.busy = false;
            match answer {
                Ok(answer) => {
                    if let Answer::Preferences(prefs) = &answer {
                        crate::prefs::follow_browser_prefs(prefs, cx);
                    }
                    then(d, answer);
                }
                Err(error) => d.action_error = Some(error.0),
            }
            cx.notify();
        });
    })
    .detach();
}

/// Clears data in both engines. The button that was held for it, and the
/// line beside it, say how it is getting on.
fn clear_data(data: &Data, model: &Entity<WindowModel>, request: Request, cx: &mut App) {
    data.update(cx, |d, cx| {
        d.clearing = Clearing::Now;
        d.action_error = None;
        cx.notify();
    });
    let wait = merlin_protocol::client::CLEAR_DATA_TIMEOUT;
    let answer = model.read(cx).engine().clone().request_within(&request, wait, cx);
    let data = data.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        data.update(cx, |d, cx| {
            d.clearing = if answer.is_ok() { Clearing::Done } else { Clearing::Not };
            d.action_error = answer.err().map(|error| error.0);
            cx.notify();
        });
        cx.background_executor().timer(hold::DONE).await;
        data.update(cx, |d, cx| {
            if d.clearing == Clearing::Done {
                d.clearing = Clearing::Not;
                cx.notify();
            }
        });
    })
    .detach();
}

/// The question VoiceOver gets in place of a press that is held, in a row of
/// its own: what it asks, Cancel, and what it does.
fn held_question(
    id: &str,
    asks: String,
    (does, go): (&'static str, impl Fn(&mut App) + 'static),
    cancel: impl Fn(&mut App) + 'static,
    theme: &merlin_theme::Theme,
) -> AnyElement {
    let named = |part: &str| ElementId::Name(format!("{id}-{part}").into());
    let words = text(asks.clone(), TextVariant::Label, Some(Role::TextPrimary), theme);
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::SM))
        .pb(pt(space::MD))
        .child(spoken(words, named("asks"), asks).flex_1().min_w_0())
        .child(Button::new(named("cancel"), "Cancel").size(ButtonSize::Small).on_click(move |_, _, cx| cancel(cx)))
        .child(
            Button::new(named("yes"), does)
                .size(ButtonSize::Small)
                .variant(ButtonVariant::Danger)
                .on_click(move |_, _, cx| go(cx)),
        )
        .into_any_element()
}

/// Changes a preference; Chromium answers with them all.
pub fn set(data: &Data, model: &Entity<WindowModel>, key: PreferenceKey, value: serde_json::Value, cx: &mut App) {
    ask(
        data,
        model,
        Request::SettingsSet { key, value },
        move |d, answer| {
            if let Answer::Preferences(prefs) = answer {
                d.prefs = Some(*prefs);
            }
        },
        cx,
    );
}

pub fn load_prefs(data: &Data, model: &Entity<WindowModel>, cx: &mut App) {
    let answer = model.read(cx).engine().clone().request(&Request::SettingsGet {}, cx);
    let data = data.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        data.update(cx, |d, cx| {
            match answer {
                Ok(Answer::Preferences(prefs)) => {
                    crate::prefs::follow_browser_prefs(&prefs, cx);
                    d.prefs = Some(*prefs);
                    d.prefs_error = None;
                }
                Ok(other) => d.prefs_error = Some(format!("settings.get answered {other:?}")),
                Err(error) => d.prefs_error = Some(error.0),
            }
            cx.notify();
        });
    })
    .detach();
}

/// Show Chromium's new tab as soon as the link succeeds. Keep the sheet
/// open on failure and leave a different panel alone if the user moved on.
pub fn open_page(data: &Data, model: &Entity<WindowModel>, key: &str, cx: &mut App) {
    let source = model.read(cx).state().panel;
    let answer = model.read(cx).engine().clone().request(&Request::SettingsOpenPage { key: key.to_owned() }, cx);
    let (data, model) = (data.clone(), model.clone());
    cx.spawn(async move |cx| match answer.await {
        Ok(_) => model.update(cx, |model, cx| {
            if model.state().panel == source {
                model.close_panel(cx);
            }
        }),
        Err(error) => data.update(cx, |d, cx| {
            d.action_error = Some(error.0);
            cx.notify();
        }),
    })
    .detach();
}

/// Writes an option to the config file; its refusal is shown.
pub fn set_option(data: &Data, model: &Entity<WindowModel>, name: BooleanOption, value: bool, cx: &mut App) {
    data.update(cx, |d, _| d.option_error = None);
    ask(
        data,
        model,
        Request::SettingsSetOption(OptionValue::Boolean { name, value }),
        |d, answer| {
            if let Answer::Text(error) = answer
                && !error.is_empty()
            {
                d.option_error = Some(error);
            }
        },
        cx,
    );
}

fn load_workspaces(data: &Data, model: &Entity<WindowModel>, cx: &mut App) {
    if data.read(cx).loading_workspaces {
        return;
    }
    data.update(cx, |d, _| d.loading_workspaces = true);
    let answer = model.read(cx).engine().clone().request(&Request::SettingsWorkspaces {}, cx);
    let data = data.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        data.update(cx, |d, cx| {
            d.loading_workspaces = false;
            match answer {
                Ok(Answer::Workspaces(list)) => d.workspaces = Some(list),
                Ok(other) => d.workspaces_error = Some(format!("settings.workspaces answered {other:?}")),
                Err(error) => d.workspaces_error = Some(error.0),
            }
            cx.notify();
        });
    })
    .detach();
}

/// Reads the config file again, putting it in the editor.
pub fn load_config(data: &Data, model: &Entity<WindowModel>, field: &Entity<TextField>, cx: &mut App) {
    let answer = model.read(cx).engine().clone().request(&Request::SettingsConfig {}, cx);
    let (data, field) = (data.clone(), field.clone());
    cx.spawn(async move |cx| {
        let answer = answer.await;
        let text = data.update(cx, |d, cx| {
            cx.notify();
            match answer {
                Ok(Answer::ConfigFile(file)) => {
                    let text = file.text.clone();
                    d.config = Some(file);
                    d.config_error = None;
                    Some(text)
                }
                Ok(other) => {
                    d.config_error = Some(format!("settings.config answered {other:?}"));
                    None
                }
                Err(error) => {
                    d.config_error = Some(error.0);
                    None
                }
            }
        });
        if let Some(text) = text {
            field.update(cx, |f, cx| f.set_text(text, cx));
        }
    })
    .detach();
}

pub fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

impl SettingsView {
    pub fn new(cx: &mut App) -> Self {
        Self {
            open: false,
            search_field: cx.new(|cx| TextField::new("Search Settings", cx).with_label("Search Settings")),
            config_field: cx.new(|cx| TextField::new("", cx).with_label("Config file").multiline(true)),
            data: cx.new(|_| SettingsData::default()),
        }
    }

    fn navigate(&self, action: Navigation, cx: &mut App) {
        self.data.update(cx, |d, cx| {
            d.history = d.history.navigate(action);
            cx.notify();
        });
    }

    pub fn render<T>(&mut self, model: &Entity<WindowModel>, window: &mut Window, cx: &mut Context<T>) -> AnyElement {
        let panel = model.read(cx).state().panel;
        let open = matches!(panel, Some(Panel::Settings | Panel::Updates));
        if open && !self.open {
            let arc = merlin_macos::onboarding_import::arc_available();
            self.data.update(cx, |d, _| *d = SettingsData { arc, ..SettingsData::default() });
            self.search_field.update(cx, |f, cx| f.set_text("", cx));
            // Opened for an update: General shows it.
            if panel == Some(Panel::Updates) {
                self.navigate(Navigation::Open { section: Section::General, highlight: None }, cx);
            }
            load_prefs(&self.data, model, cx);
        }
        // Something led to one setting, perhaps with Settings open already.
        if open && let Some((section, title)) = model.update(cx, |model, _| model.settings_at.take()) {
            self.navigate(Navigation::Open { section, highlight: Some(title.into()) }, cx);
        }
        if self.open && !open {
            // A rule still being typed counts.
            crate::own_blocking::save_rules(&self.data, model, cx);
            crate::compact::stop_recording(&self.data, None, cx);
        }
        self.open = open;
        if open && self.data.read(cx).reload_prefs {
            self.data.update(cx, |d, _| d.reload_prefs = false);
            load_prefs(&self.data, model, cx);
        }
        let base = theme(cx);
        let scoped = base.settings();
        let height = f32::from(window.viewport_size().height);
        let width = f32::from(window.viewport_size().width);
        let held = use_held("settings-held", open.then_some(()), presence::SHEET.exit, base.reduce_motion, window, cx);
        let close = model.clone();
        let mut sheet = Sheet::frame("settings", "Settings", open, height, Role::SurfaceSheet, move |_, cx| {
            close.update(cx, |model, cx| model.close_panel(cx));
        })
        .leaving(held.is_some_and(|held| held.leaving))
        .size(size::WIDTH, size::HEIGHT);
        if held.is_some() {
            let sheet_width = size::WIDTH.min(width * merlin_ui::overlay::SHEET_WIDTH_LIMIT);
            sheet = sheet.child(self.layout(model, sheet_width, window, cx));
        }
        // The sheet's own fill is Settings' too (its pane grey, under the white cards).
        div().absolute().inset_0().child(ThemeScope::new(scoped, sheet)).into_any_element()
    }

    fn layout<T>(
        &mut self,
        model: &Entity<WindowModel>,
        sheet_width: f32,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> AnyElement {
        let theme = theme(cx).settings();
        let data = self.data.clone();
        let history = data.read(cx).history.clone();
        let compact = sheet_width < size::COMPACT_WIDTH;
        let nav_width = if compact { size::RAIL } else { size::SIDEBAR };
        // Account for the sheet border, divider, pane inset and card padding
        // before the first frame so previews never jump after a resize.
        let card_width = sheet_width - nav_width - 3. * geometry::HAIRLINE - 2. * (size::INSET + space::MD);
        let page = history.current().clone();
        let searching = !page.query.trim().is_empty();
        let title = if searching { "Search Results".to_owned() } else { page.section.label().to_owned() };
        let field = self.search_field.clone();
        // Back and Forward restore a search, while choosing a section clears
        // it. Keep the current selection and marked text during normal typing.
        if field.read(cx).text() != page.query {
            field.update(cx, |f, cx| f.set_text_at_end(page.query.clone(), cx));
        }
        let search = move || Field::new(field.clone()).icon("magnifyingglass").pill(true).command_glass(true);
        let close_model = model.clone();
        let close = close_button(move |cx| close_model.update(cx, |model, cx| model.close_panel(cx)), window, cx);
        let release = release_version();
        let active = Section::ALL.iter().position(|section| !searching && *section == page.section);
        let rail = merlin_ui::rows::selection_scroll("settings-section-scroll", active, window, cx);
        let highlight = use_highlight("settings-section-highlight", Some(&rail), window, cx);
        let categories: Vec<AnyElement> = Section::ALL
            .iter()
            .map(|section| {
                let go = data.clone();
                let section = *section;
                category(
                    section,
                    compact,
                    (!searching && section == page.section).then_some(&highlight),
                    release.clone(),
                    move |cx| {
                        go.update(cx, |d, cx| {
                            d.history = d.history.navigate(Navigation::Open { section, highlight: None });
                            cx.notify();
                        })
                    },
                    window,
                    cx,
                )
            })
            .collect();
        let sidebar = div()
            .w(pt(nav_width))
            .flex_none()
            .flex()
            .flex_col()
            .px(pt(space::MD - space::HAIR))
            .rounded_l(pt(Radius::Panel.value() - geometry::HAIRLINE))
            .fill(Role::SurfaceSheetNav, &theme)
            .child(div().h(pt(size::BAR)).flex_none().flex().items_center().when(compact, |d| d.justify_center()).child(close))
            .when(!compact, |d| d.child(div().flex_none().mt(pt(space::MD)).child(search())))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(highlight.wash(Role::FillSelected, Radius::Control, &theme))
                    .child(
                        div()
                            .id("settings-tablist")
                            .role(gpui::Role::TabList)
                            .aria_label("Settings")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&rail)
                            .pt(pt(space::MD))
                            .pb(pt(space::LG))
                            .flex()
                            .flex_col()
                            .children(categories),
                    )
                    .child(scroll_fade(true, color(theme.colors.get(Role::SurfaceSheetNav)), 0., space::MD))
                    .child(scroll_fade(false, color(theme.colors.get(Role::SurfaceSheetNav)), 0., space::LG)),
            );
        let (back, forward) = (data.clone(), data.clone());
        let arrows = div()
            .flex()
            .flex_row()
            .items_center()
            .rounded(pt(Radius::Pill.value()))
            .p(pt(space::HAIR))
            .fill(Role::RoundFill, &theme)
            .border(pt(geometry::HAIRLINE))
            .border_color(color(theme.colors.get(Role::BorderDefault)))
            .child(history_arrow(false, history.can_back(), move |cx| step(&back, -1, cx), window, cx))
            .child(div().w(pt(geometry::HAIRLINE)).h(pt(space::LG + space::XS)).fill(Role::BorderDefault, &theme))
            .child(history_arrow(true, history.can_forward(), move |cx| step(&forward, 1, cx), window, cx));
        let body = if searching {
            self.results(page.query.trim(), window, cx)
        } else {
            self.section(model, page.section, page.highlight.as_deref(), card_width, window, cx)
        };
        // A page arrives from the way its category lies: from below for one
        // further down. The results of a search are above them all.
        let (arrived, way) = use_travel("settings-page", active.map_or(0, |at| at + 1), theme.reduce_motion, window, cx);
        let body = div()
            .relative()
            .size_full()
            .top(pt(way as f32 * PAGE_TRAVEL * (1.0 - arrived as f32)))
            .opacity(arrived as f32)
            .child(body);
        div()
            .size_full()
            .flex()
            .flex_row()
            .child(sidebar)
            .child(div().w(pt(geometry::HAIRLINE)).fill(Role::SurfaceBorder, &theme))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(pt(size::BAR))
                            .flex_none()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(pt(space::MD))
                            .px(pt(space::SM))
                            .child(arrows)
                            .child(div().flex_1().min_w_0().child(text(title, TextVariant::Title, None, &theme).truncate())),
                    )
                    .when(compact, |d| d.child(div().flex_none().mx(pt(space::LG)).mb(pt(space::SM)).child(search())))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .relative()
                            .child(body)
                            .child(scroll_fade(true, color(theme.colors.get(Role::SurfaceSheet)), size::INSET, space::LG))
                            .child(scroll_fade(false, color(theme.colors.get(Role::SurfaceSheet)), size::INSET, space::XL)),
                    ),
            )
            .into_any_element()
    }

    /// Settings that match what was typed; choosing one shows it in place.
    fn results<T>(&mut self, query: &str, window: &mut Window, cx: &mut Context<T>) -> AnyElement {
        let theme = theme(cx).settings();
        let hits = search(query);
        let detail = hits.is_empty().then(|| {
            SharedString::from(format!("Nothing in Settings matches “{query}”. Try another word, such as “tabs” or “dark”."))
        });
        let rows: Vec<AnyElement> = hits.iter().map(|hit| self.hit_row(hit, window, cx)).collect();
        let scroll = window
            .use_keyed_state("settings-results-scroll", cx, |_, _| (String::new(), gpui::ScrollHandle::new()))
            .update(cx, |(previous, scroll), _| {
                if previous != query {
                    query.clone_into(previous);
                    scroll.set_offset(gpui::Point::default());
                }
                scroll.clone()
            });
        let found = sheet_body("settings-results", size::INSET, space::LG)
            .track_scroll(&scroll)
            .child(stretchy(section_header(results_title(hits.len()), detail, None, &theme)))
            .when(!rows.is_empty(), |d| d.child(stretchy(form_group("settings-hits", None, None, None, rows, window, cx))));
        use_give("settings-results-give", &scroll, window, cx).around(found).into_any_element()
    }

    fn hit_row<T>(&self, hit: &Hit, window: &mut Window, cx: &mut Context<T>) -> AnyElement {
        let theme = theme(cx).settings();
        let id = ElementId::Name(format!("settings-hit-{}-{}", hit.section.id(), hit.title).into());
        let interaction = Interaction::of(&id, window, cx);
        let hovered = interaction.hovered(cx);
        let (data, hit_) = (self.data.clone(), *hit);
        let row = div()
            .id(id)
            .role(gpui::Role::Button)
            .aria_label(SharedString::from(format!("{}, in {}", hit.title, hit.section.label())))
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(space::MD))
            .min_h(pt(geometry::ROW_TALL))
            .my(pt(space::XS))
            .mx(pt(-space::SM))
            .px(pt(space::SM))
            .radius(Radius::Control)
            .fill(if hovered { Role::FillHover } else { Role::FillTransparent }, &theme)
            .cursor_pointer()
            .child(section_icon(hit.section, size::BADGE, window, cx))
            .child(div().flex_1().min_w_0().child(text(hit.title, TextVariant::Body, None, &theme)))
            .child(text(hit.section.label(), TextVariant::Label, Some(Role::TextSecondary), &theme).weight(Weight::Regular))
            .child(icon("chevron.right", Role::IconSecondary, IconSize::Chevron, IconWeight::Regular, &theme, window, cx))
            .on_click(move |_, _, cx| {
                data.update(cx, |d, cx| {
                    d.history =
                        d.history.navigate(Navigation::Open { section: hit_.section, highlight: Some(hit_.title.to_owned()) });
                    cx.notify();
                });
            });
        interaction.watch_hover(row).into_any_element()
    }

    fn section<T>(
        &mut self,
        model: &Entity<WindowModel>,
        section: Section,
        highlight: Option<&str>,
        card_width: f32,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> AnyElement {
        let data = self.data.clone();
        let (prefs, prefs_error, action_error) = {
            let d = data.read(cx);
            (d.prefs.clone(), d.prefs_error.clone(), d.action_error.clone())
        };
        let theme = theme(cx).settings();
        let id = ElementId::Name(format!("settings-{}", section.id()).into());
        let scroll = window.use_keyed_state((id.clone(), "scroll"), cx, |_, _| gpui::ScrollHandle::new()).read(cx).clone();
        let give = use_give((id.clone(), "give"), &scroll, window, cx);
        let mut body = sheet_body(id, size::INSET, space::LG).track_scroll(&scroll);
        if let Some(error) = action_error {
            body = body.child(div().mb(pt(space::LG)).child(notice("settings-error", NoticeTone::Error, error, window, cx)));
        }
        let needs_prefs = !matches!(section, Section::Appearance | Section::Workspaces | Section::Config);
        if needs_prefs && prefs.is_none() {
            return match prefs_error {
                Some(error) => body.child(notice("settings-load-error", NoticeTone::Error, error, window, cx)),
                None => body.child(text("Loading settings…", TextVariant::Body, Some(Role::TextSecondary), &theme)),
            }
            .into_any_element();
        }
        // The layout can also change outside this sheet. Use the same
        // snapshot that draws the window for both controls and search.
        let top = model
            .read(cx)
            .snapshot()
            .and_then(|s| s.modal.tab_layout)
            .map_or_else(|| prefs.as_ref().is_some_and(|p| p.tabs == "top"), |layout| layout == merlin_protocol::TabLayout::Top);
        let highlight = highlight.map(|title| match section {
            Section::Appearance => merlin_state::settings::appearance_target(
                title,
                &crate::prefs::get(cx),
                top,
                merlin_macos::system::liquid_glass(),
            ),
            Section::General
                if title == "Automatic Picture in Picture" && prefs.as_ref().is_none_or(|p| p.auto_pip.is_none()) =>
            {
                "Launch and quit"
            }
            _ => title,
        });
        let ctx = Pane { model: model.clone(), data: data.clone(), prefs, highlight: highlight.map(str::to_owned), scroll };
        let parts: Vec<AnyElement> = match section {
            Section::About => ctx.about(window, cx),
            Section::Privacy => ctx.privacy(window, cx),
            Section::Blocking => ctx.blocking(window, cx),
            Section::Performance => ctx.performance(window, cx),
            Section::Extensions => ctx.extensions(window, cx),
            Section::Workspaces => ctx.workspaces(window, cx),
            Section::Keys => ctx.keys(window, cx),
            Section::Config => crate::settings_panes::config(&ctx, &self.config_field, window, cx),
            Section::General => crate::settings_panes::general(&ctx, window, cx),
            Section::Appearance => crate::settings_panes::appearance(&ctx, card_width, top, window, cx),
        };
        give.around(body.flex().flex_col().children(parts.into_iter().map(stretchy))).into_any_element()
    }

    /// Typing in the search field searches; Escape there closes Settings.
    pub fn on_search(&mut self, model: &Entity<WindowModel>, event: &FieldEvent, cx: &mut App) {
        match event {
            FieldEvent::Changed => {
                let query = self.search_field.read(cx).text().to_owned();
                self.navigate(Navigation::Search(query), cx);
            }
            FieldEvent::Submit => {
                if let Some(hit) = search(self.search_field.read(cx).text()).first() {
                    self.navigate(Navigation::Open { section: hit.section, highlight: Some(hit.title.to_owned()) }, cx);
                }
            }
            FieldEvent::Cancel => model.update(cx, |model, cx| model.close_panel(cx)),
            _ => {}
        }
    }

    /// The config editor's changes clear its last result.
    pub fn on_config(&mut self, event: &FieldEvent, cx: &mut App) {
        if matches!(event, FieldEvent::Changed) {
            self.data.update(cx, |d, cx| {
                d.config_result = None;
                cx.notify();
            });
        }
    }
}

/// Soften rows passing under the fixed header or the sheet edge. Match
/// sheet_body's insets so the first and last rows stay fully legible at rest.
fn scroll_fade(top: bool, surface: gpui::Hsla, inset: f32, height: f32) -> impl IntoElement {
    let gradient = gpui::linear_gradient(
        if top { 180.0 } else { 0.0 },
        gpui::linear_color_stop(surface, 0.15),
        gpui::linear_color_stop(surface.opacity(0.0), 1.0),
    );
    div()
        .absolute()
        .left(pt(inset))
        .right(pt(inset))
        .h(pt(height))
        .map(|fade| if top { fade.top_0() } else { fade.bottom_0() })
        .bg(gradient)
}

fn step(data: &Data, by: i32, cx: &mut App) {
    data.update(cx, |d, cx| {
        d.history = d.history.navigate(Navigation::Step(by));
        cx.notify();
    });
}

/// What a section is drawn from.
pub struct Pane {
    pub model: Entity<WindowModel>,
    pub data: Data,
    pub prefs: Option<Preferences>,
    pub highlight: Option<String>,
    scroll: gpui::ScrollHandle,
}

/// A row's id, unique in Settings.
pub fn row_id(title: &str) -> ElementId {
    ElementId::Name(format!("settings-row-{title}").into())
}

/// A row with a capsule switch.
pub fn toggle_row(
    pane: &Pane,
    title: &'static str,
    detail: Option<String>,
    value: bool,
    disabled: bool,
    change: impl Fn(bool, &mut App) + 'static,
) -> AnyElement {
    let mut row = FormRow::new(row_id(title), title).lit(pane.lit(title));
    if let Some(detail) = detail {
        row = row.detail(detail);
    }
    row.control(
        Toggle::new(ElementId::Name(format!("settings-toggle-{title}").into()), title, value)
            .capsule(true)
            .disabled(disabled)
            .on_change(move |on, _, cx| change(on, cx)),
    )
    .into_any_element()
}

/// A row with a pop-up menu of (value, title) choices.
pub fn popup_row(
    pane: &Pane,
    title: &'static str,
    detail: Option<String>,
    value: &str,
    options: &[(&str, &str)],
    disabled: bool,
    change: impl Fn(SharedString, &mut App) + 'static,
) -> AnyElement {
    let mut row = FormRow::new(row_id(title), title).lit(pane.lit(title));
    if let Some(detail) = detail {
        row = row.detail(detail);
    }
    let options = options.iter().map(|(v, t)| (SharedString::from(v.to_string()), SharedString::from(t.to_string()))).collect();
    row.control(
        PopUp::new(ElementId::Name(format!("settings-popup-{title}").into()), title, value.to_owned(), options)
            .disabled(disabled)
            .on_change(move |value, _, cx| change(value, cx)),
    )
    .into_any_element()
}

/// A row with a segmented control.
#[allow(dead_code, clippy::too_many_arguments)]
pub fn segmented_row<V: Clone + PartialEq + 'static>(
    pane: &Pane,
    title: &'static str,
    label: &'static str,
    detail: Option<String>,
    stacked: bool,
    value: V,
    options: Vec<Segment<V>>,
    change: impl Fn(V, &mut App) + 'static,
) -> AnyElement {
    let mut row = FormRow::new(row_id(title), title).lit(pane.lit(title)).stacked(stacked);
    if let Some(detail) = detail {
        row = row.detail(detail);
    }
    row.control(
        Segmented::new(ElementId::Name(format!("settings-segments-{title}").into()), label, value, options)
            .on_change(move |value, _, cx| change(value, cx)),
    )
    .into_any_element()
}

/// A row that opens one of Chromium's pages.
pub fn page_link(pane: &Pane, key: &'static str, title: &'static str, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx).settings();
    let (data, model) = (pane.data.clone(), pane.model.clone());
    ListRow::new(ElementId::Name(format!("settings-link-{key}").into()), title)
        .tall(true)
        .trailing(icon("chevron.right", Role::IconSecondary, IconSize::Chevron, IconWeight::Regular, &theme, window, cx))
        .on_click(move |_, _, cx| open_page(&data, &model, key, cx))
        .into_any_element()
}

impl Pane {
    pub fn lit(&self, title: &str) -> Option<gpui::ScrollHandle> {
        (self.highlight.as_deref() == Some(title)).then(|| self.scroll.clone())
    }

    pub fn group(
        &self,
        id: &str,
        title: Option<&str>,
        detail: Option<String>,
        rows: Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let lit = title.and_then(|t| self.lit(t));
        form_group(
            ElementId::Name(format!("settings-group-{id}").into()),
            title.map(|t| SharedString::from(t.to_owned())),
            detail.map(SharedString::from),
            lit,
            rows,
            window,
            cx,
        )
        .into_any_element()
    }

    pub fn setter(&self, key: PreferenceKey) -> impl Fn(bool, &mut App) + 'static {
        let (data, model) = (self.data.clone(), self.model.clone());
        move |on, cx| set(&data, &model, key, serde_json::Value::Bool(on), cx)
    }

    fn about(&self, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        let theme = theme(cx).settings();
        let Some(p) = &self.prefs else { return Vec::new() };
        let release = release_version();
        let value = |s: String| text(s, TextVariant::Body, Some(Role::TextSecondary), &theme);
        let rows = vec![
            FormRow::new(row_id("Version"), "Version")
                .control(value(release.unwrap_or_else(|| "Development build".to_owned())))
                .into_any_element(),
            FormRow::new(row_id("Engine"), "Engine").control(value(format!("Chromium {}", p.about.version))).into_any_element(),
            FormRow::new(row_id("System"), "System").control(value(os_name(&p.about.os))).into_any_element(),
            FormRow::new(row_id("Opening landscape"), "Opening landscape")
                .detail(
                    "West Candor Chasma, Mars, from HiRISE and MOLA survey data. Credit NASA/JPL/University of Arizona and NASA/GSFC.",
                )
                .into_any_element(),
        ];
        let (d1, m1, d2, m2) = (self.data.clone(), self.model.clone(), self.data.clone(), self.model.clone());
        vec![
            self.group("build", Some("Build information"), None, rows, window, cx),
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .flex_none()
                .gap(pt(space::SM))
                .child(
                    Button::new("settings-build-details", "Build details")
                        .on_click(move |_, _, cx| open_page(&d1, &m1, "version", cx)),
                )
                .child(
                    Button::new("settings-credits", "Open-source credits")
                        .on_click(move |_, _, cx| open_page(&d2, &m2, "credits", cx)),
                )
                .into_any_element(),
        ]
    }

    fn privacy(&self, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        let Some(p) = &self.prefs else { return Vec::new() };
        let passwords =
            toggle_row(self, "Offer to save passwords", None, p.save_passwords, false, self.setter(PreferenceKey::SavePasswords));
        let links: Vec<AnyElement> = [
            ("passwords", "Saved passwords"),
            ("password-checkup", "Password checkup"),
            ("site-permissions", "Site permissions"),
            ("cookies", "Cookies and site data"),
            ("security", "Connection security"),
            ("addresses", "Addresses"),
            ("payments", "Payment methods"),
            ("certificates", "Certificates"),
        ]
        .iter()
        .map(|(key, title)| page_link(self, key, title, window, cx))
        .collect();
        let protection = FormRow::new(row_id("Phishing and malware warnings"), "Phishing and malware warnings")
            .lit(self.lit("Phishing and malware warnings"))
            .detail(
                "Merlin does not check site or download addresses against a reputation service. Its Chromium ad blocker uses filter lists for ads and trackers.",
            )
            .into_any_element();
        let mut parts = vec![
            self.group("passwords", Some("Passwords"), None, vec![passwords], window, cx),
            self.group("links", Some("Site settings and saved information"), None, links, window, cx),
            self.group("protection", Some("Site protection"), None, vec![protection], window, cx),
        ];
        parts.extend(self.clear_data(window, cx));
        parts
    }

    /// Merlin's own Clear Browsing Data (`ClearData.tsx`): Chromium's data
    /// and WebKit pages' together, with one result.
    fn clear_data(&self, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        let theme = theme(cx).settings();
        const KINDS: [(ClearDataType, &str); 3] = [
            (ClearDataType::History, "Browsing history"),
            (ClearDataType::Cookies, "Cookies and site data (signs you out of most sites)"),
            (ClearDataType::Cache, "Cached images and files"),
        ];
        let (range, skipped, clearing) = {
            let d = self.data.read(cx);
            (d.clear_range.unwrap_or(ClearRange::Hour), d.clear_skipped.clone(), d.clearing)
        };
        let data = self.data.clone();
        let ranges: Vec<(&str, &str)> = ClearRange::ALL.iter().map(|r| (r.value(), r.title())).collect();
        let range_row = popup_row(self, "Time range", None, range.value(), &ranges, false, move |value, cx| {
            data.update(cx, |d, cx| {
                d.clear_range = ClearRange::ALL.into_iter().find(|r| r.value() == value.as_ref());
                cx.notify();
            })
        });
        let boxes = div().flex().flex_col().gap(pt(space::SM)).py(pt(space::MD)).children(KINDS.iter().map(|(kind, title)| {
            let data = self.data.clone();
            let kind = *kind;
            Checkbox::new(ElementId::Name(format!("settings-clear-{kind:?}").into()), *title, !skipped.contains(&kind)).on_change(
                move |on, _, cx| {
                    data.update(cx, |d, cx| {
                        d.clear_skipped.retain(|k| *k != kind);
                        if !on {
                            d.clear_skipped.push(kind);
                        }
                        cx.notify();
                    })
                },
            )
        }));
        let types: Vec<ClearDataType> = KINDS.iter().map(|(k, _)| *k).filter(|k| !skipped.contains(k)).collect();
        let goes = what_goes(&types, range);
        let clear = {
            let (data, model, types) = (self.data.clone(), self.model.clone(), types.clone());
            move |cx: &mut App| {
                let request = Request::PrivacyClearData { since: range.since(now_ms()), types: types.clone(), site: None };
                clear_data(&data, &model, request, cx);
            }
        };
        // It has to be held, and the line beside it says what goes.
        let grip = window.use_keyed_state("settings-clear-grip", cx, |_, _| Grip::default());
        let (words, mood) = match clearing {
            Clearing::Now => ("Clearing from Chromium and WebKit…".to_owned(), Mood::Busy),
            Clearing::Done => ("Cleared from Chromium and WebKit".to_owned(), Mood::Done),
            _ if grip.read(cx).tells() => (what_goes_alone(&types, range), Mood::Plain),
            _ => (String::new(), Mood::Plain),
        };
        let line = said("settings-clear-says", words, mood, TextVariant::Label, Some(Role::TextSecondary), window, cx);
        let to = |clearing: Clearing| {
            let data = self.data.clone();
            move |cx: &mut App| {
                data.update(cx, |d, cx| {
                    d.clearing = clearing;
                    cx.notify();
                })
            }
        };
        let (held, asks) = (clear.clone(), to(Clearing::Asked));
        let row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(space::MD))
            .py(pt(space::MD))
            .child(div().flex_1().min_w_0().child(line));
        let row = row.child(
            CarryButton::new(
                "settings-clear-data",
                match clearing {
                    Clearing::Not | Clearing::Asked => Carries::Ready("Clear data".into()),
                    Clearing::Now => Carries::Busy("Clearing".into()),
                    Clearing::Done => Carries::Done("Cleared".into()),
                },
            )
            .variant(ButtonVariant::DangerSoft)
            .disabled(types.is_empty())
            .held(&grip, "Keep holding", move |_, cx| asks(cx))
            .on_click(move |_, _, cx| held(cx)),
        );
        let (cancel, asked) = (to(Clearing::Not), clearing == Clearing::Asked && !types.is_empty());
        let question = fold("settings-clear-question", asked, theme.reduce_motion, window, cx, |_, _| {
            held_question("settings-clear", format!("Clear {goes}?"), ("Clear", clear), cancel, &theme)
        });
        let action = div().child(row).children(question);
        let mut parts = vec![
            self.group(
                "clear",
                Some("Clear browsing data"),
                Some(
                    "Pages in Chromium and pages in WebKit (Netflix and the other sites that open there) are cleared together."
                        .into(),
                ),
                vec![range_row, boxes.into_any_element(), action.into_any_element()],
                window,
                cx,
            ),
        ];
        let chromium = page_link(self, "clear-data", "Passwords, autofill and other Chromium data", window, cx);
        parts.push(self.group("clear-more", None, None, vec![chromium], window, cx));
        parts
    }

    fn blocking(&self, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        let Some(p) = &self.prefs else { return Vec::new() };
        let a = &p.adblock;
        let last = if a.last_update > 0.0 {
            format!(
                "{}, {}",
                merlin_macos::dates::long_day(a.last_update * 1000.0),
                merlin_macos::dates::time_of_day(a.last_update * 1000.0)
            )
        } else {
            "Using the lists bundled with Merlin.".to_owned()
        };
        let (data, model) = (self.data.clone(), self.model.clone());
        let rows = vec![
            toggle_row(
                self,
                "Block ads and trackers",
                None,
                a.enabled && a.available,
                !a.available,
                self.setter(PreferenceKey::Adblock),
            ),
            toggle_row(
                self,
                "Update filter lists automatically",
                Some(if a.private { "Managed by your main profile.".to_owned() } else { a.update_status.clone() }),
                a.automatic,
                !a.available || a.private,
                self.setter(PreferenceKey::AdblockUpdates),
            ),
            FormRow::new(row_id("Last update"), "Last update")
                .detail(last)
                .control(
                    Button::new("settings-adblock-refresh", "Update Now")
                        .disabled(!a.available || a.private)
                        .on_click(move |_, _, cx| set(&data, &model, PreferenceKey::AdblockRefresh, serde_json::Value::Null, cx)),
                )
                .into_any_element(),
        ];
        let status = if a.available { a.status.clone() } else { "Ad blocking is not available in this build.".to_owned() };
        let mut lists = crate::own_blocking::list_rows(self, &a.own_lists);
        lists.extend(FILTER_LISTS.iter().map(|(id, name, detail)| {
            let (data, model, groups, id) = (self.data.clone(), self.model.clone(), a.groups.clone(), *id);
            FormRow::new(row_id(name), *name)
                .detail(*detail)
                .control(
                    Toggle::new(ElementId::Name(format!("settings-list-{id}").into()), *name, a.groups.iter().any(|g| g == id))
                        .capsule(true)
                        .disabled(!a.available)
                        .on_change(move |on, _, cx| {
                            set(&data, &model, PreferenceKey::AdblockLists, serde_json::json!(with_list(&groups, id, on)), cx)
                        }),
                )
                .into_any_element()
        }));
        let mut parts = Vec::new();
        if a.available {
            lists.push(crate::own_blocking::add_list(self, window, cx));
            parts = crate::own_blocking::yours(self, window, cx);
        }
        parts.push(self.group("adblock", Some("Ad and tracker blocking"), Some(status), rows, window, cx));
        parts.push(self.group("lists", Some("Filter lists"), None, lists, window, cx));
        if !a.exceptions.is_empty() {
            let sites: Vec<AnyElement> = a
                .exceptions
                .iter()
                .map(|host| {
                    let (data, model, host_) = (self.data.clone(), self.model.clone(), host.clone());
                    FormRow::new(row_id(host), host.clone())
                        .control(
                            Button::new(ElementId::Name(format!("settings-unexcept-{host}").into()), "Turn Back On")
                                .size(ButtonSize::Small)
                                .on_click(move |_, _, cx| {
                                    set(&data, &model, PreferenceKey::AdblockException, serde_json::json!(host_), cx)
                                }),
                        )
                        .into_any_element()
                })
                .collect();
            parts.push(self.group("exceptions", Some("Sites where blocking is off"), None, sites, window, cx));
        }
        parts
    }

    fn performance(&self, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        let Some(p) = &self.prefs else { return Vec::new() };
        let tabs = self.model.read(cx).snapshot().map(|s| s.tabs.clone()).unwrap_or_default();
        let sample = self.data.read(cx).sleeping;
        let (sleeping, total, time) = sample.unwrap_or_else(|| {
            let sample = (tabs.iter().filter(|t| t.discarded == Some(true)).count(), tabs.len(), now_ms());
            self.data.update(cx, |d, _| d.sleeping = Some(sample));
            sample
        });
        let refresh = self.data.clone();
        let refresh_model = self.model.clone();
        let rows = vec![
            toggle_row(
                self,
                "Memory Saver",
                Some("Frees memory from tabs you have not used in a while.".into()),
                p.memory_saver,
                false,
                self.setter(PreferenceKey::MemorySaver),
            ),
            FormRow::new(row_id("Sleeping tabs"), "Sleeping tabs")
                .lit(self.lit("Sleeping tabs"))
                .detail(format!(
                    "{sleeping} of {total} tabs in this view. Checked {}.",
                    merlin_macos::dates::time_of_day_with_seconds(time)
                ))
                .control(Button::new("settings-sleeping-refresh", "Refresh").on_click(move |_, _, cx| {
                    let tabs = refresh_model.read(cx).snapshot().map(|s| s.tabs.clone()).unwrap_or_default();
                    let sample = (tabs.iter().filter(|t| t.discarded == Some(true)).count(), tabs.len(), now_ms());
                    refresh.update(cx, |d, cx| {
                        d.sleeping = Some(sample);
                        cx.notify();
                    });
                }))
                .into_any_element(),
            toggle_row(
                self,
                "Energy Saver",
                Some("Limits background activity when the battery is low.".into()),
                p.energy_saver,
                false,
                self.setter(PreferenceKey::EnergySaver),
            ),
        ];
        vec![self.group("resources", Some("Resource usage"), None, rows, window, cx)]
    }

    fn extensions(&self, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        let theme = theme(cx).settings();
        let Some(p) = &self.prefs else { return Vec::new() };
        let (d1, m1, d2, m2) = (self.data.clone(), self.model.clone(), self.data.clone(), self.model.clone());
        let buttons = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(pt(space::SM))
            .child(
                Button::new("settings-extensions-manage", "Manage")
                    .on_click(move |_, _, cx| open_page(&d1, &m1, "extensions", cx)),
            )
            .child(
                Button::new("settings-extensions-shortcuts", "Shortcuts")
                    .on_click(move |_, _, cx| open_page(&d2, &m2, "extension-shortcuts", cx)),
            )
            .into_any_element();
        let header =
            section_header("Installed extensions", Some("Turn installed extensions on or off.".into()), Some(buttons), &theme)
                .into_any_element();
        if p.extensions.is_empty() {
            return vec![
                header,
                text("No extensions are installed.", TextVariant::Body, Some(Role::TextSecondary), &theme).into_any_element(),
            ];
        }
        let rows: Vec<AnyElement> = p
            .extensions
            .iter()
            .map(|ext| {
                let (data, model, id) = (self.data.clone(), self.model.clone(), ext.id.clone());
                FormRow::new(row_id(&format!("extension-{}", ext.id)), ext.name.clone())
                    .detail(format!("Version {}", ext.version))
                    .control(
                        Toggle::new(
                            ElementId::Name(format!("settings-extension-{}", ext.id).into()),
                            format!("{} enabled", ext.name),
                            ext.enabled,
                        )
                        .capsule(true)
                        .disabled(!ext.can_toggle)
                        .on_change(move |enabled, _, cx| {
                            set(&data, &model, PreferenceKey::Extension, serde_json::json!({ "id": id, "enabled": enabled }), cx)
                        }),
                    )
                    .into_any_element()
            })
            .collect();
        vec![header, self.group("extensions", None, None, rows, window, cx)]
    }

    fn workspaces(&self, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        let theme = theme(cx).settings();
        let (list, error) = {
            let d = self.data.read(cx);
            (d.workspaces.clone(), d.workspaces_error.clone())
        };
        if list.is_none() && error.is_none() {
            let (data, model) = (self.data.clone(), self.model.clone());
            cx.defer(move |cx| {
                if data.read(cx).workspaces.is_none() {
                    load_workspaces(&data, &model, cx)
                }
            });
        }
        let mut parts = vec![section_header(
            "Saved spaces",
            Some(
                "Spaces kept in a file too, with their tabs. Save the space showing from its ⋯ menu or with “space save name”; opening one adds it to this window as a space."
                    .into(),
            ),
            None,
            &theme,
        )
        .into_any_element()];
        if let Some(error) = error {
            parts.push(notice("settings-workspaces-error", NoticeTone::Error, error, window, cx).into_any_element());
        }
        match &list {
            None if self.data.read(cx).workspaces_error.is_some() => {}
            None => {
                parts.push(text("Loading saved spaces…", TextVariant::Body, Some(Role::TextSecondary), &theme).into_any_element())
            }
            Some(list) if list.is_empty() => {
                parts.push(text("No spaces saved yet.", TextVariant::Body, Some(Role::TextSecondary), &theme).into_any_element())
            }
            Some(list) => {
                let asked = self.data.read(cx).workspace_asked.clone();
                let rows: Vec<AnyElement> = list
                    .iter()
                    .map(|w| {
                        let (open_model, name) = (self.model.clone(), w.name.clone());
                        let id = |part: &str| ElementId::Name(format!("settings-workspace-{part}-{}", w.name).into());
                        let grip = window.use_keyed_state(id("grip"), cx, |_, _| Grip::default());
                        // Held, it says what goes in place of when it was saved.
                        let detail = if grip.read(cx).tells() {
                            "Deletes the saved copy. Tabs that are open stay.".to_owned()
                        } else {
                            format!(
                                "Saved {}, {}",
                                merlin_macos::dates::long_day(w.modified * 1000.0),
                                merlin_macos::dates::time_of_day(w.modified * 1000.0)
                            )
                        };
                        let secondary = Some(Role::TextSecondary);
                        let says = said(id("says"), detail, Mood::Plain, TextVariant::Label, secondary, window, cx);
                        let delete = {
                            let (data, model, name) = (self.data.clone(), self.model.clone(), w.name.clone());
                            move |cx: &mut App| {
                                let request = Request::SettingsDeleteWorkspace { name: name.clone() };
                                let then = |d: &mut SettingsData, answer: Answer| {
                                    if let Answer::Workspaces(list) = answer {
                                        d.workspaces = Some(list);
                                    }
                                };
                                ask(&data, &model, request, then, cx)
                            }
                        };
                        let to = |asked: Option<String>| {
                            let data = self.data.clone();
                            move |cx: &mut App| {
                                data.update(cx, |d, cx| {
                                    d.workspace_asked = asked.clone();
                                    cx.notify();
                                })
                            }
                        };
                        let (held, asks, cancel) = (delete.clone(), to(Some(w.name.clone())), to(None));
                        let asked = asked.as_ref() == Some(&w.name);
                        let question = fold(id("question"), asked, theme.reduce_motion, window, cx, |_, _| {
                            let asks = format!("Delete the saved copy of {}?", w.name);
                            held_question(&format!("settings-workspace-{}", w.name), asks, ("Delete", delete), cancel, &theme)
                        });
                        let row = FormRow::new(row_id(&format!("workspace-{}", w.name)), w.name.clone()).says(says).control(
                            div()
                                .flex()
                                .flex_row()
                                .gap(pt(space::SM))
                                .child(Button::new(id("open"), "Open").size(ButtonSize::Small).on_click(move |_, _, cx| {
                                    open_model.update(cx, |model, cx| {
                                        model.command(format!("space open {name}"), cx);
                                        model.close_panel(cx);
                                    })
                                }))
                                .child(
                                    CarryButton::new(id("delete"), Carries::Ready("Delete".into()))
                                        .size(ButtonSize::Small)
                                        .variant(ButtonVariant::DangerGhost)
                                        .icon("trash")
                                        .held(&grip, "Keep holding", move |_, cx| asks(cx))
                                        .on_click(move |_, _, cx| held(cx)),
                                ),
                        );
                        div().child(row).children(question).into_any_element()
                    })
                    .collect();
                parts.push(self.group("workspaces", None, None, rows, window, cx));
            }
        }
        parts
    }

    fn keys(&self, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        let theme = theme(cx).settings();
        let Some(p) = &self.prefs else { return Vec::new() };
        let on = self.model.read(cx).snapshot().and_then(|s| s.modal.modal_browsing).unwrap_or(true);
        let (data, model) = (self.data.clone(), self.model.clone());
        let (busy, error) = {
            let d = self.data.read(cx);
            (d.busy, d.option_error.clone())
        };
        let mut modal = Vec::new();
        if let Some(error) = error {
            modal.push(notice("settings-modal-error", NoticeTone::Error, error, window, cx).into_any_element());
        }
        modal.push(toggle_row(
            self,
            "Modal browsing",
            Some(
                "Vim-style keys on pages. Off, every key goes to the page as in any other browser; ⌘K, the menus and the mouse still reach everything."
                    .into(),
            ),
            on,
            busy,
            move |value, cx| set_option(&data, &model, BooleanOption::ModalBrowsing, value, cx),
        ));
        let bindings: Vec<AnyElement> = p
            .bindings
            .iter()
            .map(|b| {
                let mut row = FormRow::new(
                    row_id(&format!("binding-{}:{}", b.keys, b.command)),
                    if b.desc.is_empty() { b.command.clone() } else { b.desc.clone() },
                );
                if !b.desc.is_empty() {
                    row = row.detail(b.command.clone());
                }
                row.control(text(b.keys.clone(), TextVariant::Mono, None, &theme)).into_any_element()
            })
            .collect();
        let chars = if p.hint_chars.is_empty() { "the default characters".to_owned() } else { p.hint_chars.clone() };
        vec![
            self.group("modal", None, None, modal, window, cx),
            self.group("bindings", Some("Key bindings"), Some(format!("Link hints use {chars}.")), bindings, window, cx),
        ]
    }
}

/// The red close button at the top of the sidebar, its × showing under the pointer.
fn close_button(press: impl Fn(&mut App) + 'static, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx).settings();
    let id = ElementId::Name("settings-close".into());
    let interaction = Interaction::of(&id, window, cx);
    let hovered = interaction.hovered(cx);
    let ink = theme.with_roles(&[(Role::IconPrimary, settings_art::CLOSE_GLYPH)]);
    let glyph = icon("xmark", Role::IconPrimary, IconSize::Tiny, IconWeight::Bold, &ink, window, cx);
    let button = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label("Close Settings")
        .size(pt(size::ARROW_BUTTON))
        .flex()
        .items_center()
        .justify_center()
        .rounded(pt(Radius::Pill.value()))
        .cursor_pointer()
        .on_click(move |_, _, cx| press(cx))
        .child(
            div()
                .size(pt(size::CLOSE))
                .rounded(pt(Radius::Pill.value()))
                .bg(color(settings_art::CLOSE))
                .border(pt(geometry::HAIRLINE))
                .border_color(color(settings_art::CLOSE_EDGE))
                .flex()
                .items_center()
                .justify_center()
                .when(hovered, |d| d.child(glyph)),
        );
    interaction.wire(button, true).into_any_element()
}

fn history_arrow(
    forward: bool,
    enabled: bool,
    press: impl Fn(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx).settings();
    let id = ElementId::Name(if forward { "settings-forward" } else { "settings-back" }.into());
    let interaction = Interaction::of(&id, window, cx);
    let hovered = interaction.hovered(cx);
    let symbol = if forward { "chevron.right" } else { "chevron.left" };
    let button = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(if forward { "Forward" } else { "Back" })
        .aria_disabled(!enabled)
        .w(pt(size::ARROW_BUTTON - space::HAIR))
        .h(pt(size::ARROW_BUTTON - 3.0 * space::HAIR))
        .flex()
        .items_center()
        .justify_center()
        .rounded(pt(Radius::Pill.value()))
        .fill(if hovered && enabled { Role::FillHover } else { Role::FillTransparent }, &theme)
        .when(enabled, |d| d.cursor_pointer().on_click(move |_, _, cx| press(cx)))
        .child(icon(
            symbol,
            if enabled { Role::IconPrimary } else { Role::IconDisabled },
            IconSize::Regular,
            IconWeight::Medium,
            &theme,
            window,
            cx,
        ));
    interaction.wire(button, enabled).into_any_element()
}

/// A section's picture: its artwork, or the app's icon for About.
pub fn section_icon(section: Section, side: f32, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx).settings();
    // About shows the app icon chosen in Appearance, as the Dock does.
    let app_icon = (section == Section::About).then(|| crate::app_icon::picture(crate::app_icon::current())).flatten();
    if let Some(path) = app_icon {
        return gpui::img(std::path::PathBuf::from(path)).size(pt(side)).flex_none().into_any_element();
    }
    match ART.iter().find(|(s, _, _)| *s == section).and_then(|(_, name, bytes)| picture(name, bytes, None, cx)) {
        Some(image) => picture_element(image).size(pt(side)).flex_none().into_any_element(),
        None => icon("m.square", Role::IconPrimary, IconSize::Large, IconWeight::Regular, &theme, window, cx).into_any_element(),
    }
}

/// How far a page of Settings slides as it arrives.
const PAGE_TRAVEL: f32 = 26.0;

fn category(
    section: Section,
    compact: bool,
    selected: Option<&Highlight>,
    release: Option<String>,
    press: impl Fn(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx).settings();
    let id = ElementId::Name(format!("settings-section-{}", section.id()).into());
    let id_for_tip = id.clone();
    let interaction = Interaction::of(&id, window, cx);
    let hovered = interaction.hovered(cx);
    let about = section == Section::About;
    let badge = if about && !compact { geometry::CONTROL_LARGE } else { size::BADGE };
    let label = div().flex_1().flex().flex_col().child(
        text(if about { "Merlin" } else { section.label() }, TextVariant::Body, Some(Role::TabText), &theme)
            .weight(if selected.is_some() { Weight::Semibold } else { Weight::Regular }),
    );
    let label = if about {
        label.child(text(
            release.map_or_else(|| "About Merlin".to_owned(), |v| format!("Version {v}")),
            TextVariant::Caption,
            None,
            &theme,
        ))
    } else {
        label
    };
    let row = div()
        .id(id)
        .role(gpui::Role::Tab)
        .aria_label(section.label())
        .aria_selected(selected.is_some())
        .flex_none()
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .when(compact, |d| d.justify_center())
        .gap(pt(space::SM))
        .min_h(pt(if about { geometry::ROW_TALL } else { size::CATEGORY }))
        .when(!compact, |d| d.px(pt(space::SM - space::HAIR)))
        .when(section.starts_group(), |d| d.mt(pt(space::MD)))
        .radius(Radius::Control)
        .fill(if hovered && selected.is_none() { Role::FillHover } else { Role::FillTransparent }, &theme)
        .children(selected.map(Highlight::mark))
        .cursor_pointer()
        .on_click(move |_, _, cx| press(cx))
        .child(section_icon(section, badge, window, cx))
        .when(!compact, |d| d.child(label));
    let tip = compact.then(|| merlin_ui::tooltip::TooltipSpec::new(section.label()));
    let row = merlin_ui::tooltip::with_tooltip(row, (id_for_tip, "tip"), tip, window, cx);
    interaction.wire(row, true).into_any_element()
}

/// The version of Merlin running; `None` for a development build.
fn release_version() -> Option<String> {
    merlin_macos::system::release_version()
}

//! Setup's questions, one page each (`onboarding/SetupPages.tsx`): the
//! answers under each heading. Choices are drafts in the wizard until
//! Continue applies them.

use std::rc::Rc;

use gpui::{AnyElement, App, Context, SharedString, WeakEntity, Window, div, prelude::*};
use merlin_macos::setup::{ImportProfile, ImportResult};
use merlin_protocol::vocabulary::{AppearanceAccent, AppearanceMode};
use merlin_state::prefs::{ShellPrefs, SimpleKey};
use merlin_state::setup::{BROWSERS, FAVORITES, Progress, SEARCH_ENGINES, Screen, SetupCode, TabsPlace, current};
use merlin_theme::tokens::setup_ink::SetupInk;
use merlin_theme::tokens::{geometry, setup_layout as l, space};
use merlin_ui::style::{TextVariant, pt};
use serde_json::Value;

use crate::setup_parts::{
    OnPress, Tone, catalog_tile, check_card, group_label, ink_text, notice, on_press, option_card, quiet, secondary, segment_row,
    text_button, tile_grid,
};
use crate::setup_wizard::SetupWizard;

/// macOS choices on the system question, and what is already so.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct System {
    pub default: bool,
    pub dock: bool,
    pub login: bool,
    pub trial: bool,
    pub already_default: bool,
    pub already_docked: bool,
    pub already_login: bool,
}

/// Where imported bookmarks went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Bar,
    Other,
}

/// The import question's state, kept by the wizard so its actions can run it.
#[derive(Clone, Debug, Default)]
pub struct Importer {
    pub browser: Option<(&'static str, &'static str)>,
    /// None while looking.
    pub profiles: Option<Vec<ImportProfile>>,
    pub listing_error: Option<String>,
    pub listing_access: bool,
    pub profile: String,
    pub categories: Vec<&'static str>,
    pub results: Vec<ImportResult>,
    pub place: Option<Place>,
    pub busy: bool,
    pub error: String,
}

impl Importer {
    pub fn ran(&self) -> bool {
        !self.results.is_empty()
    }

    pub fn blocked(&self) -> bool {
        self.listing_access || self.results.iter().any(|r| r.access)
    }

    pub fn failed(&self) -> Vec<String> {
        self.results.iter().filter(|r| r.error.is_some()).map(|r| r.category.clone()).collect()
    }

    pub fn ready(&self) -> bool {
        self.profiles.as_ref().is_some_and(|p| !p.is_empty()) && !self.blocked()
    }
}

pub const IMPORT_CATEGORIES: [(&str, &str, &str, &str); 3] = [
    ("bookmarks", "bookmark", "Bookmarks", "Folders and the bookmarks bar"),
    ("history", "clock.arrow.circlepath", "History", "Pages from the last 90 days"),
    ("tabs", "square.on.square", "Open tabs", "Including pinned tabs"),
];

fn arc_detail(category: &str) -> Option<&'static str> {
    match category {
        "bookmarks" => Some("Pinned tabs and folders from your sidebar"),
        "tabs" => Some("Favorites and Today tabs"),
        _ => None,
    }
}

/// What an import of one category did, in a line (`importOutcome`).
pub fn import_outcome(result: &ImportResult, place: Option<Place>) -> (String, Tone) {
    let tally = merlin_state::setup::ImportTally {
        category: &result.category,
        count: result.count,
        found: result.found,
        skipped: result.skipped,
        error: result.error.as_deref(),
        access: result.access,
    };
    let (text, outcome) = merlin_state::setup::import_outcome(&tally, place == Some(Place::Bar));
    let tone = match outcome {
        merlin_state::setup::Outcome::Added => Tone::Success,
        merlin_state::setup::Outcome::Failed => Tone::Danger,
        merlin_state::setup::Outcome::Nothing => Tone::Quiet,
    };
    (text, tone)
}

/// Every answer a page draws from: saved settings with this question's
/// drafts over them.
#[derive(Clone, Debug)]
pub struct Values {
    pub progress: Progress,
    pub shell: ShellPrefs,
    pub mode: AppearanceMode,
    pub accent: AppearanceAccent,
    pub layout: TabsPlace,
    /// "last" or "start".
    pub startup: String,
    pub search: Option<String>,
    pub managed_search: bool,
    pub blocking: (bool, bool),
    pub blocking_available: bool,
    pub glass_available: bool,
    pub favorites: Vec<String>,
    pub icon: Option<String>,
    pub system: System,
    pub host_options: bool,
    pub code_entry: bool,
    pub code_review: Option<SetupCode>,
    pub installed: bool,
    pub wants_cli: bool,
    pub found: Vec<&'static str>,
    pub customize: bool,
    pub busy: bool,
}

impl Values {
    pub fn sidebar(&self) -> bool {
        self.layout == TabsPlace::Side
    }

    fn value(&self, key: SimpleKey) -> Value {
        current(&self.shell, key)
    }
}

/// A slider's new amount.
type OnAmount = Rc<dyn Fn(f64, &mut App)>;

/// A change the page asks the wizard for.
fn act(wizard: &WeakEntity<SetupWizard>, f: impl Fn(&mut SetupWizard, &mut Context<SetupWizard>) + 'static) -> OnPress {
    let wizard = wizard.clone();
    on_press(move |_, cx| {
        let _ = wizard.update(cx, |w, cx| {
            f(w, cx);
            cx.notify();
        });
    })
}

/// A question's answers as option cards.
struct Rows<'a> {
    label: &'a str,
    ink: &'a SetupInk,
}

impl Rows<'_> {
    fn draw(&self, choices: Vec<(bool, &'static str, &'static str, OnPress)>, window: &mut Window, cx: &mut App) -> AnyElement {
        let cards: Vec<AnyElement> = choices
            .into_iter()
            .map(|(on, title, detail, action)| option_card(title, Some(detail), on, self.ink, action, window, cx))
            .collect();
        div()
            .id(SharedString::from(format!("setup-rows-{}", self.label)))
            .role(gpui::Role::RadioGroup)
            .aria_label(SharedString::from(self.label.to_owned()))
            .flex()
            .flex_col()
            .gap(pt(l::OPTION_GAP))
            .children(cards)
            .into_any_element()
    }
}

/// A preference's choices as option cards.
#[allow(clippy::too_many_arguments)]
fn pick(
    v: &Values,
    w: &WeakEntity<SetupWizard>,
    key: SimpleKey,
    label: &str,
    choices: &[(Value, &'static str, &'static str)],
    ink: &SetupInk,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let now = v.value(key);
    let rows = choices
        .iter()
        .map(|(value, title, detail)| {
            let value = value.clone();
            (now == value, *title, *detail, act(w, move |wz, _| wz.set_option(key, value.clone())))
        })
        .collect();
    Rows { label, ink }.draw(rows, window, cx)
}

fn text(s: &str) -> Value {
    Value::String(s.to_owned())
}

fn toggle(
    v: &Values,
    w: &WeakEntity<SetupWizard>,
    key: SimpleKey,
    label: &str,
    ink: &SetupInk,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let on = v.value(key) == Value::Bool(true);
    check_card(
        label,
        None,
        None,
        on,
        false,
        false,
        None,
        ink,
        act(w, move |wz, _| wz.set_option(key, Value::Bool(!on))),
        window,
        cx,
    )
}

#[allow(clippy::too_many_arguments)]
fn segments(
    v: &Values,
    w: &WeakEntity<SetupWizard>,
    key: SimpleKey,
    title: &str,
    options: &[(&'static str, &'static str)],
    ink: &SetupInk,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let now = v.value(key);
    let now = now.as_str().unwrap_or_default().to_owned();
    let wizard = w.clone();
    let choose = Rc::new(move |id: &'static str, cx: &mut App| {
        let _ = wizard.update(cx, |wz, cx| {
            wz.set_option(key, text(id));
            cx.notify();
        });
    });
    segment_row(title, &now, options, ink, choose, window, cx)
}

/// An amount with a slider, such as the glass's tint (`SetupSlider`).
#[allow(clippy::too_many_arguments)]
fn slider(
    id: &'static str,
    title: &str,
    value: f64,
    unit: String,
    change: OnAmount,
    ink: &SetupInk,
    _window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let look = crate::setup_parts::Look { hovered: false, focused: false };
    crate::setup_parts::choice_card(false, look, ink, cx)
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::SM))
        .min_h(pt(l::TILE))
        .pl(pt(space::LG))
        .pr(pt(space::MD))
        .child(ink_text(SharedString::from(title.to_owned()), TextVariant::CalloutStrong, ink.title).flex_1())
        .child(
            merlin_ui::controls::Slider::new(id, title.to_owned(), value, unit.clone())
                .on_change(move |value, _, cx| change(value, cx)),
        )
        .child(
            ink_text(SharedString::from(unit), TextVariant::Label, ink.row_subtitle)
                .min_w(pt(geometry::TITLEBAR))
                .flex()
                .justify_end(),
        )
        .into_any_element()
}

fn group(label: &str, ink: &SetupInk, body: AnyElement) -> AnyElement {
    div().flex().flex_col().gap(pt(l::LABEL_GAP)).child(group_label(label, ink)).child(body).into_any_element()
}

fn shortcut(keys: &'static str, words: &'static str, ink: &SetupInk) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::MD))
        .min_h(pt(geometry::CONTROL_LARGE))
        .child(div().w(pt(geometry::ROW_TALL)).child(merlin_ui::rule::KeyCap(keys.into())))
        .child(ink_text(words, TextVariant::Callout, ink.subtitle).flex_1())
        .into_any_element()
}

/// The source question: browsers on this Mac, the others, and whether to
/// ask everything.
fn source_page(v: &Values, w: &WeakEntity<SetupWizard>, ink: &SetupInk, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let source = v.progress.source.clone();
    let tile = |id: &'static str, name: &'static str, window: &mut Window, cx: &mut App| {
        catalog_tile(id, name, source == id, false, ink, act(w, move |wz, _| wz.set_source(id)), window, cx)
    };
    let found: Vec<AnyElement> =
        BROWSERS.iter().filter(|b| v.found.contains(&b.id)).map(|b| tile(b.id, b.name, window, cx)).collect();
    let mut others: Vec<AnyElement> = BROWSERS
        .iter()
        .filter(|b| !v.found.contains(&b.id) && b.id != "helium")
        .map(|b| tile(b.id, b.name, window, cx))
        .collect();
    others.push(tile("fresh", "Start from scratch", window, cx));
    let mut out = Vec::new();
    let any_found = !found.is_empty();
    if any_found {
        out.push(group("On this Mac", ink, tile_grid(Some("On this Mac"), found)));
    }
    out.push(
        div()
            .when(any_found, |d| d.mt(pt(l::GROUP_GAP - l::OPTION_GAP)))
            .child(group(if any_found { "Other browsers" } else { "Browsers" }, ink, tile_grid(Some("Other browsers"), others)))
            .into_any_element(),
    );
    let preset = BROWSERS.iter().find(|b| b.id == source);
    let fresh = source == "fresh";
    let detail = match preset {
        Some(p) => format!("Otherwise Merlin keeps {}’s choices", p.name),
        None if fresh => "Starting from scratch asks everything".to_owned(),
        None => "Or choose Start from scratch".to_owned(),
    };
    let value = if preset.is_some() { v.customize } else { fresh };
    let on = value;
    out.push(
        div()
            .mt(pt(l::GROUP_GAP - l::OPTION_GAP))
            .child(check_card(
                "Review every setting",
                Some(&detail),
                None,
                value,
                preset.is_none(),
                false,
                None,
                ink,
                act(w, move |wz, _| wz.set_customize(!on)),
                window,
                cx,
            ))
            .into_any_element(),
    );
    out
}

/// What a setup code would set, before it is applied.
fn code_review(review: &SetupCode, ink: &SetupInk, window: &mut Window, cx: &mut App) -> AnyElement {
    let engine = review.engine.as_deref().and_then(|e| SEARCH_ENGINES.iter().find(|(id, _)| *id == e)).map(|(_, name)| *name);
    let mode = review.mode.as_str();
    let mut lines = vec![
        if review.layout == TabsPlace::Side { "Tabs in the sidebar".to_owned() } else { "Tabs across the top".to_owned() },
        format!("{}{} appearance", mode[..1].to_uppercase(), &mode[1..]),
        if review.startup == "last" { "Restore tabs at launch".to_owned() } else { "Start fresh at launch".to_owned() },
        if review.shell.get(SimpleKey::shared_tabs) == Some(&Value::Bool(true)) {
            "Windows share their tabs".to_owned()
        } else {
            "Each window keeps its own tabs".to_owned()
        },
    ];
    if let Some(engine) = engine {
        lines.push(format!("{engine} for search"));
    }
    if let Some(blocking) = review.blocking {
        lines.push(if blocking.enabled { "Ad and tracker blocking on" } else { "Ad and tracker blocking off" }.to_owned());
    }
    let n = review.favorites.len();
    lines.push(format!("{n} pinned {}", if n == 1 { "site" } else { "sites" }));
    notice("checkmark.seal.fill", "This code sets up", Some(&lines.join("\n")), vec![], ink, window, cx)
}

/// The import question's answers.
pub fn import_page(
    m: &Importer,
    w: &WeakEntity<SetupWizard>,
    ink: &SetupInk,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let name = m.browser.map_or("your browser", |(_, name)| name);
    if m.blocked() {
        let actions = vec![
            secondary(
                "Open Privacy Settings",
                Some("arrow.up.forward.app"),
                false,
                ink,
                act(w, |wz, cx| wz.open_import_access(cx)),
                window,
                cx,
            ),
            quiet("Check again", false, ink, act(w, |wz, cx| wz.check_import(cx)), window, cx),
        ];
        let body = format!(
            "macOS protects what {name} keeps on this Mac. In System Settings › Privacy & Security › Full Disk Access, turn on Merlin, then check again."
        );
        return vec![notice("lock.shield", &format!("Let Merlin read {name}’s data"), Some(&body), actions, ink, window, cx)];
    }
    let Some(profiles) = &m.profiles else {
        return vec![
            ink_text(SharedString::from(format!("Looking for {name} on this Mac…")), TextVariant::Callout, ink.subtitle)
                .into_any_element(),
        ];
    };
    if profiles.is_empty() {
        let body = m
            .listing_error
            .clone()
            .filter(|e| !e.is_empty())
            .unwrap_or_else(|| format!("Open {name} once so it saves its data, then check again."));
        let actions = vec![quiet("Check again", false, ink, act(w, |wz, cx| wz.check_import(cx)), window, cx)];
        return vec![notice(
            "exclamationmark.triangle",
            &format!("Merlin didn’t find {name}’s data"),
            Some(&body),
            actions,
            ink,
            window,
            cx,
        )];
    }
    let mut out = Vec::new();
    if profiles.len() > 1 {
        let label = format!("{name} profile");
        let rows: Vec<AnyElement> = profiles
            .iter()
            .map(|p| {
                let id = p.id.clone();
                option_card(&p.name, None, p.id == m.profile, ink, act(w, move |wz, _| wz.choose_profile(&id)), window, cx)
            })
            .collect();
        let list = div()
            .id("setup-import-profiles")
            .role(gpui::Role::RadioGroup)
            .aria_label(SharedString::from(label.clone()))
            .flex()
            .flex_col()
            .gap(pt(l::OPTION_GAP))
            .children(rows)
            .into_any_element();
        out.push(div().mb(pt(l::GROUP_GAP - l::OPTION_GAP)).child(group(&label, ink, list)).into_any_element());
    }
    let arc = m.browser.is_some_and(|(id, _)| id == "arc");
    for (id, symbol, title, detail) in IMPORT_CATEGORIES {
        let result = m.results.iter().find(|r| r.category == id);
        let done = result.is_some_and(|r| r.error.is_none());
        let status = match result {
            Some(result) => Some(import_outcome(result, m.place)),
            None if m.busy && m.categories.contains(&id) => Some(("Bringing it over…".to_owned(), Tone::Quiet)),
            None => None,
        };
        let detail = if arc { arc_detail(id).unwrap_or(detail) } else { detail };
        let on = m.categories.contains(&id);
        out.push(check_card(
            title,
            Some(detail),
            Some(symbol),
            done || on,
            false,
            m.busy || done,
            status,
            ink,
            act(w, move |wz, _| wz.toggle_import_category(id, !on)),
            window,
            cx,
        ));
    }
    out
}

/// Quiet ways to bring in what setup can't read directly.
pub fn import_links(
    m: &Importer,
    w: &WeakEntity<SetupWizard>,
    ink: &SetupInk,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    vec![
        text_button(
            "Import passwords from a file…",
            Some("key"),
            m.busy,
            ink,
            act(w, |wz, cx| wz.import_tool("passwords", cx)),
            window,
            cx,
        ),
        text_button(
            "Import a bookmarks file…",
            Some("doc"),
            m.busy,
            ink,
            act(w, |wz, cx| wz.import_tool("bookmarks", cx)),
            window,
            cx,
        ),
    ]
}

fn icon_choices(
    v: &Values,
    w: &WeakEntity<SetupWizard>,
    ink: &SetupInk,
    window: &mut Window,
    _cx: &mut App,
) -> Option<AnyElement> {
    let current = v.icon.clone().unwrap_or_else(|| crate::app_icon::current().to_owned());
    let tiles: Vec<AnyElement> = merlin_state::app_icons::VARIANTS
        .iter()
        .filter_map(|(id, name)| {
            let path = crate::app_icon::picture(id)?;
            let on = *id == current;
            let art = gpui::img(std::path::PathBuf::from(path)).size(pt(geometry::CONTROL)).into_any_element();
            let wizard = w.clone();
            Some(
                merlin_ui::controls::PictureChoice::new(SharedString::from(format!("setup-icon-{id}")), *name, on)
                    .icon_size()
                    .picture(art)
                    .on_click(move |_, cx| {
                        let _ = wizard.update(cx, |wz, cx| {
                            wz.set_icon(id);
                            cx.notify();
                        });
                    })
                    .into_any_element(),
            )
        })
        .collect();
    if tiles.len() < 2 {
        return None;
    }
    let _ = window;
    Some(
        div()
            .flex()
            .flex_col()
            .gap(pt(l::LABEL_GAP))
            .mb(pt(l::GROUP_GAP - l::OPTION_GAP))
            .child(group_label("App icon", ink))
            .child(
                div()
                    .id("setup-app-icons")
                    .role(gpui::Role::RadioGroup)
                    .aria_label("App icon")
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(pt(space::SM))
                    .children(tiles),
            )
            .into_any_element(),
    )
}

/// A question's answers.
pub fn page(
    screen: Screen,
    v: &Values,
    w: &WeakEntity<SetupWizard>,
    ink: &SetupInk,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    use SimpleKey as K;
    match screen {
        Screen::Source if v.code_entry => match &v.code_review {
            Some(review) => vec![code_review(review, ink, window, cx)],
            None => vec![SetupWizard::code_field(w, ink, cx)],
        },
        Screen::Source => source_page(v, w, ink, window, cx),
        Screen::Import => vec![],
        Screen::Layout => {
            let side = v.layout == TabsPlace::Side;
            vec![Rows { label: "Tab layout", ink }.draw(
                vec![
                    (side, "In the sidebar", "A vertical list of tabs", act(w, |wz, _| wz.set_layout(TabsPlace::Side))),
                    (!side, "Across the top", "A tab strip above the page", act(w, |wz, _| wz.set_layout(TabsPlace::Top))),
                ],
                window,
                cx,
            )]
        }
        Screen::Address => vec![pick(
            v,
            w,
            K::address_bar,
            "Address bar",
            &[
                (text("toolbar"), "In the toolbar", "Above the page, with the back and forward buttons"),
                (text("sidebar"), "In the sidebar", "Above your tabs, leaving the page more room"),
            ],
            ink,
            window,
            cx,
        )],
        Screen::Command => vec![pick(
            v,
            w,
            K::command_bar_placement,
            "Command bar",
            &[
                (text("field"), "Under the address", "Drops down from the address field"),
                (text("centred"), "In the centre", "Floats over the page"),
            ],
            ink,
            window,
            cx,
        )],
        Screen::NewTab => vec![pick(
            v,
            w,
            K::new_tab_popup,
            "New Tab behavior",
            &[
                (Value::Bool(false), "The New Tab page", "Your favourite sites and a search field"),
                (Value::Bool(true), "The command bar", "Start typing right away"),
            ],
            ink,
            window,
            cx,
        )],
        Screen::Position => {
            let side = v.sidebar();
            vec![pick(
                v,
                w,
                K::new_tab_position,
                "New tab placement",
                &[
                    (text("end"), if side { "At the bottom" } else { "On the right" }, "After the other tabs"),
                    (text("top"), if side { "At the top" } else { "On the left" }, "Before the other tabs"),
                    (
                        text("adjacent"),
                        if side { "Below the current tab" } else { "Beside the current tab" },
                        "Right after the tab you’re on",
                    ),
                ],
                ink,
                window,
                cx,
            )]
        }
        Screen::Tidy => {
            let tidy = v.value(K::tab_tidy_hours) != text("off");
            let mut out = vec![Rows { label: "Inactive tabs", ink }.draw(
                vec![
                    (
                        !tidy,
                        "Keep them open",
                        "Tabs stay until you close them",
                        act(w, |wz, _| wz.set_option(K::tab_tidy_hours, text("off"))),
                    ),
                    (
                        tidy,
                        "Tidy them up",
                        "Close the ones you haven’t used in a while",
                        act(w, move |wz, _| {
                            if !tidy {
                                wz.set_option(K::tab_tidy_hours, text("12"));
                            }
                        }),
                    ),
                ],
                window,
                cx,
            )];
            if tidy {
                out.push(segments(
                    v,
                    w,
                    K::tab_tidy_hours,
                    "Tidy after",
                    &[("12", "12 hours"), ("24", "A day"), ("168", "A week")],
                    ink,
                    window,
                    cx,
                ));
            }
            out
        }
        Screen::Startup => {
            let last = v.startup == "last";
            vec![Rows { label: "At launch", ink }.draw(
                vec![
                    (last, "Restore my tabs", "Pick up where you left off", act(w, |wz, _| wz.set_startup("last"))),
                    (!last, "Start fresh", "Open to a new tab", act(w, |wz, _| wz.set_startup("start"))),
                ],
                window,
                cx,
            )]
        }
        Screen::Sharing => vec![pick(
            v,
            w,
            K::shared_tabs,
            "Window behavior",
            &[
                (Value::Bool(false), "Separate", "Each window has its own tabs"),
                (Value::Bool(true), "Shared", "Normal windows show the same open tabs"),
            ],
            ink,
            window,
            cx,
        )],
        Screen::Habits => vec![
            toggle(v, w, K::adaptive_favorites, "Favorite tiles grow with the sidebar", ink, window, cx),
            segments(
                v,
                w,
                K::peek_modifier,
                "Peek a link with",
                &[("shift", "⇧-click"), ("option", "⌥-click"), ("off", "Off")],
                ink,
                window,
                cx,
            ),
            toggle(v, w, K::undo_reopens_tab, "⌘Z reopens tabs outside text fields", ink, window, cx),
            toggle(v, w, K::group_link_tabs, "⌘-click groups related tabs", ink, window, cx),
        ],
        Screen::Color => {
            let (accent_wizard, theme_wizard) = (w.clone(), w.clone());
            let set_accent: crate::settings_panes::SetAccent = Rc::new(move |accent, cx| {
                let _ = accent_wizard.update(cx, |wz, cx| {
                    wz.set_accent(accent);
                    cx.notify();
                });
            });
            let apply: crate::settings_panes::ApplyTheme = Rc::new(move |theme, cx| {
                let _ = theme_wizard.update(cx, |wz, cx| {
                    wz.set_theme(theme);
                    cx.notify();
                });
            });
            crate::settings_panes::theme_editor(v.shell.workspace_theme.clone(), v.accent, set_accent, apply, window, cx)
        }
        Screen::Appearance => {
            let mode = v.mode;
            let row = |m: AppearanceMode, title, detail| (mode == m, title, detail, act(w, move |wz, _| wz.set_mode(m)));
            vec![Rows { label: "Appearance", ink }.draw(
                vec![
                    row(AppearanceMode::System, "System", "Follow your Mac"),
                    row(AppearanceMode::Light, "Light", "Always light"),
                    row(AppearanceMode::Dark, "Dark", "Always dark"),
                ],
                window,
                cx,
            )]
        }
        Screen::Material => {
            let mut out = vec![pick(
                v,
                w,
                K::interface_style,
                "Window material",
                &[
                    (text("glass"), "Liquid Glass", "Buttons and panels catch the light"),
                    (text("classic"), "Classic", "Solid and quiet"),
                ],
                ink,
                window,
                cx,
            )];
            let glass = v.value(K::interface_style) == text("glass");
            if glass {
                out.push(toggle(v, w, K::glass_tint_with_theme, "Tint the glass with the workspace colour", ink, window, cx));
            }
            if glass && v.shell.glass_tint_with_theme {
                let amount = v.shell.glass_tint_amount;
                let wizard = w.clone();
                out.push(slider(
                    "setup-tint",
                    "Tint strength",
                    amount,
                    format!("{}%", (amount * 100.0).round()),
                    Rc::new(move |value, cx| {
                        let _ = wizard.update(cx, |wz, cx| {
                            wz.set_option(K::glass_tint_amount, Value::from((value * 100.0).round() / 100.0));
                            cx.notify();
                        });
                    }),
                    ink,
                    window,
                    cx,
                ));
            }
            out
        }
        Screen::Frame => {
            let frame = if v.shell.borderless_mode { 0.0 } else { v.shell.page_frame };
            let set = |next: f64| act(w, move |wz, _| wz.set_frame(next));
            let mut out = vec![Rows { label: "Page frame", ink }.draw(
                vec![
                    (frame == 8.0, "Framed", "Rounded corners with a little room around the page", set(8.0)),
                    (frame == 4.0, "Thin", "A slim frame and softer corners", set(4.0)),
                    (frame == 0.0, "Edge to edge", "The page meets the window and the sidebar", set(0.0)),
                ],
                window,
                cx,
            )];
            let wizard = w.clone();
            out.push(slider(
                "setup-frame",
                "Thickness",
                frame / 12.0,
                format!("{frame} pt"),
                Rc::new(move |value, cx| {
                    let _ = wizard.update(cx, |wz, cx| {
                        wz.set_frame((value * 12.0).round());
                        cx.notify();
                    });
                }),
                ink,
                window,
                cx,
            ));
            out
        }
        Screen::SiteColor => {
            let site = !matches!(v.value(K::toolbar_color).as_str(), Some("workspace" | "white"));
            vec![Rows { label: "Toolbar colour", ink }.draw(
                vec![
                    (
                        site,
                        "Use the site colour",
                        "The toolbar blends into the page",
                        act(w, |wz, _| wz.set_option(K::toolbar_color, text("match"))),
                    ),
                    (
                        !site,
                        "Use the workspace colour",
                        "The same colour on every site",
                        act(w, |wz, _| wz.set_option(K::toolbar_color, text("workspace"))),
                    ),
                ],
                window,
                cx,
            )]
        }
        Screen::Details => {
            let mut out: Vec<AnyElement> = icon_choices(v, w, ink, window, cx).into_iter().collect();
            out.push(toggle(v, w, K::hide_toolbar_on_scroll, "Hide the toolbar while scrolling", ink, window, cx));
            out.push(segments(
                v,
                w,
                K::bookmarks_bar,
                "Bookmarks bar",
                &[("always", "Always"), ("newTab", "New Tab"), ("never", "Never")],
                ink,
                window,
                cx,
            ));
            out
        }
        Screen::Search if v.managed_search => {
            vec![notice("lock", "Your organization chooses the search engine", None, vec![], ink, window, cx)]
        }
        Screen::Search => {
            let tiles = SEARCH_ENGINES
                .iter()
                .map(|(id, name)| {
                    let id = *id;
                    catalog_tile(
                        id,
                        name,
                        v.search.as_deref() == Some(id),
                        false,
                        ink,
                        act(w, move |wz, _| wz.set_search(id)),
                        window,
                        cx,
                    )
                })
                .collect();
            vec![tile_grid(Some("Search engine"), tiles)]
        }
        Screen::Privacy => {
            let (enabled, automatic) = v.blocking;
            let available = v.blocking_available;
            let updates = v.shell.update_checks;
            vec![
                check_card(
                    "Block ads and trackers",
                    Some(if available { "Pages load faster and follow you less" } else { "Not available in this build" }),
                    Some("hand.raised"),
                    enabled,
                    !available,
                    false,
                    None,
                    ink,
                    act(w, move |wz, _| wz.set_blocking(Some(!enabled), None)),
                    window,
                    cx,
                ),
                check_card(
                    "Update filter lists automatically",
                    Some("Fetch new lists as the old ones expire"),
                    Some("arrow.clockwise"),
                    automatic,
                    !available,
                    false,
                    None,
                    ink,
                    act(w, move |wz, _| wz.set_blocking(None, Some(!automatic))),
                    window,
                    cx,
                ),
                check_card(
                    "Check for Merlin updates automatically",
                    Some("Check GitHub for a new release every eight hours"),
                    Some("arrow.down.circle"),
                    updates,
                    false,
                    false,
                    None,
                    ink,
                    act(w, move |wz, _| wz.set_option(K::update_checks, Value::Bool(!updates))),
                    window,
                    cx,
                ),
            ]
        }
        Screen::Favorites => {
            let tiles = FAVORITES
                .iter()
                .map(|site| {
                    let id = site.id;
                    catalog_tile(
                        id,
                        site.label,
                        v.favorites.iter().any(|f| f == id),
                        true,
                        ink,
                        act(w, move |wz, _| wz.toggle_favorite(id)),
                        window,
                        cx,
                    )
                })
                .collect();
            vec![tile_grid(None, tiles)]
        }
        Screen::System => {
            let s = v.system;
            let host = v.host_options;
            let mut out = vec![check_card(
                "Set Merlin as default browser",
                Some("Open web links in Merlin"),
                Some("globe"),
                s.default || s.already_default,
                !host || s.already_default,
                false,
                None,
                ink,
                act(w, move |wz, _| {
                    wz.set_system(|sys| {
                        sys.default = !s.default;
                        sys.trial = false;
                    })
                }),
                window,
                cx,
            )];
            if !s.already_default && !s.default {
                out.push(check_card(
                    "Try Merlin for seven days",
                    Some("Check in on this Mac after a week"),
                    Some("clock"),
                    s.trial,
                    false,
                    false,
                    None,
                    ink,
                    act(w, move |wz, _| wz.set_system(|sys| sys.trial = !s.trial)),
                    window,
                    cx,
                ));
            }
            out.push(check_card(
                "Keep Merlin in the Dock",
                Some("Keep the app within reach"),
                Some("rectangle.stack"),
                s.dock || s.already_docked,
                !host || s.already_docked,
                false,
                None,
                ink,
                act(w, move |wz, _| wz.set_system(|sys| sys.dock = !s.dock)),
                window,
                cx,
            ));
            out.push(check_card(
                "Open Merlin at login",
                Some("Ready when you sign in"),
                Some("arrow.clockwise"),
                s.login || s.already_login,
                !host || s.already_login,
                false,
                None,
                ink,
                act(w, move |wz, _| wz.set_system(|sys| sys.login = !s.login)),
                window,
                cx,
            ));
            out
        }
        Screen::Links => vec![pick(
            v,
            w,
            K::external_links,
            "External links",
            &[
                (text("compact"), "Compact Merlin window", "A small window for the link"),
                (text("tab"), "A new tab", "In your main Merlin window"),
            ],
            ink,
            window,
            cx,
        )],
        Screen::Cli => {
            let wants = v.wants_cli;
            vec![check_card(
                "Install the Merlin CLI",
                Some(if v.installed { "Installed at ~/.local/bin/merlin" } else { "Adds merlin to ~/.local/bin" }),
                Some("chevron.left.forwardslash.chevron.right"),
                wants || v.installed,
                v.installed || v.busy,
                false,
                None,
                ink,
                act(w, move |wz, _| wz.select_cli(!wants)),
                window,
                cx,
            )]
        }
        Screen::Finish => {
            let s = &v.shell;
            let mut out = vec![
                shortcut("⌘T", if s.new_tab_popup { "Open the command bar" } else { "Open a new tab" }, ink),
                shortcut(
                    "⌘L",
                    if v.value(K::command_bar_placement) == text("centred") {
                        "Search from the centre of the window"
                    } else {
                        "Search from the address field"
                    },
                    ink,
                ),
                shortcut("⌘S", if v.sidebar() { "Hide the sidebar" } else { "Hide the tab strip" }, ink),
            ];
            if s.undo_reopens_tab {
                out.push(shortcut("⌘Z", "Reopen a closed tab outside text fields", ink));
            }
            out
        }
    }
}

/// A scrolled-back chapter's record of the choices made there (`selectionDetail`).
pub fn selection_detail(screen: Screen, v: &Values) -> String {
    use SimpleKey as K;
    let s = &v.shell;
    let word = |key: K| v.value(key).as_str().unwrap_or_default().to_owned();
    match screen {
        Screen::Source => match BROWSERS.iter().find(|b| b.id == v.progress.source) {
            Some(b) => format!("Starting from {}", b.name),
            None => "Starting from scratch".to_owned(),
        },
        Screen::Import => "Brought over what you chose".to_owned(),
        Screen::Layout => if v.sidebar() { "Tabs in the sidebar" } else { "Tabs along the top" }.to_owned(),
        Screen::Address => if word(K::address_bar) == "sidebar" { "In the sidebar" } else { "In the toolbar" }.to_owned(),
        Screen::Command => {
            if word(K::command_bar_placement) == "centred" { "In the centre" } else { "Under the address field" }.to_owned()
        }
        Screen::NewTab => if s.new_tab_popup { "Open the command bar" } else { "Open the New Tab page" }.to_owned(),
        Screen::Position => format!("New tab position · {}", word(K::new_tab_position)),
        Screen::Tidy => match word(K::tab_tidy_hours).as_str() {
            "off" => "Keep inactive tabs open".to_owned(),
            hours => format!("Tidy after {hours} hours"),
        },
        Screen::Startup => if v.startup == "last" { "Restore the last session" } else { "Open a fresh window" }.to_owned(),
        Screen::Sharing => if s.shared_tabs { "Shared tabs" } else { "Separate windows" }.to_owned(),
        Screen::Habits => format!("Peek at links with {}", word(K::peek_modifier)),
        Screen::Color => match &s.workspace_theme {
            Some(theme) if !theme.stops.is_empty() => theme.stops.join("  ·  "),
            _ => v.accent.as_str().to_owned(),
        },
        Screen::Appearance => format!("Window appearance · {}", v.mode.as_str()),
        Screen::Material => format!("Window material · {}", word(K::interface_style)),
        Screen::Frame => {
            if s.borderless_mode {
                "Borderless window".to_owned()
            } else {
                format!("Page frame · {}", s.page_frame)
            }
        }
        Screen::SiteColor => if matches!(word(K::toolbar_color).as_str(), "workspace" | "white") {
            "Workspace colour"
        } else {
            "Match the website"
        }
        .to_owned(),
        Screen::Details => format!("Bookmarks bar · {}", word(K::bookmarks_bar)),
        Screen::Search => {
            v.search.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| "Use the current search engine".to_owned())
        }
        Screen::Privacy => if v.blocking.0 { "Content blocking on" } else { "Content blocking off" }.to_owned(),
        Screen::Favorites => {
            if v.favorites.is_empty() {
                "No pinned sites".to_owned()
            } else {
                v.favorites.join("  ·  ")
            }
        }
        Screen::System => {
            let sys = v.system;
            let parts: Vec<&str> = [
                (sys.default || sys.already_default, "Default browser"),
                (sys.dock || sys.already_docked, "In the Dock"),
                (sys.login || sys.already_login, "Open at login"),
            ]
            .into_iter()
            .filter_map(|(on, words)| on.then_some(words))
            .collect();
            if parts.is_empty() { "Use current macOS settings".to_owned() } else { parts.join("  ·  ") }
        }
        Screen::Links => if word(K::external_links) == "compact" { "Open a compact window" } else { "Open a tab" }.to_owned(),
        Screen::Cli => if v.installed { "Merlin CLI installed" } else { "Use Merlin without the CLI" }.to_owned(),
        Screen::Finish => Screen::Finish.heading().1.to_owned(),
    }
}

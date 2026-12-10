//! First-run setup's questions (`onboarding/setup.ts`): which screens a
//! setup asks, in what order, browser presets, and setup codes that carry
//! one Mac's choices to another.

use std::collections::BTreeSet;

use merlin_protocol::WelcomeProgress;
use merlin_protocol::vocabulary::{AppearanceAccent, AppearanceMode};
use serde_json::{Map, Value};

use crate::prefs::{ShellPrefs, SimpleKey};
use crate::workspace_theme::{WorkspaceTheme, parse_workspace_theme};

/// A setup question, in the order setup asks them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Screen {
    Source,
    Import,
    Layout,
    Address,
    Command,
    NewTab,
    Position,
    Tidy,
    Startup,
    Sharing,
    Habits,
    Color,
    Appearance,
    Material,
    Frame,
    SiteColor,
    Details,
    Search,
    Privacy,
    Favorites,
    System,
    Links,
    Cli,
    Finish,
}

impl Screen {
    pub const ALL: [Self; 24] = [
        Self::Source,
        Self::Import,
        Self::Layout,
        Self::Address,
        Self::Command,
        Self::NewTab,
        Self::Position,
        Self::Tidy,
        Self::Startup,
        Self::Sharing,
        Self::Habits,
        Self::Color,
        Self::Appearance,
        Self::Material,
        Self::Frame,
        Self::SiteColor,
        Self::Details,
        Self::Search,
        Self::Privacy,
        Self::Favorites,
        Self::System,
        Self::Links,
        Self::Cli,
        Self::Finish,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Import => "import",
            Self::Layout => "layout",
            Self::Address => "address",
            Self::Command => "command",
            Self::NewTab => "newTab",
            Self::Position => "position",
            Self::Tidy => "tidy",
            Self::Startup => "startup",
            Self::Sharing => "sharing",
            Self::Habits => "habits",
            Self::Color => "color",
            Self::Appearance => "appearance",
            Self::Material => "material",
            Self::Frame => "frame",
            Self::SiteColor => "siteColor",
            Self::Details => "details",
            Self::Search => "search",
            Self::Privacy => "privacy",
            Self::Favorites => "favorites",
            Self::System => "system",
            Self::Links => "links",
            Self::Cli => "cli",
            Self::Finish => "finish",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.as_str() == text)
    }

    /// Its place in `ALL`.
    pub fn index(self) -> usize {
        self as usize
    }

    /// Its chapter, from 1 (`CHAPTERS`).
    pub const fn chapter(self) -> usize {
        match self {
            Self::Source | Self::Import => 1,
            Self::Layout | Self::Address | Self::Command => 2,
            Self::NewTab | Self::Position | Self::Tidy | Self::Startup | Self::Sharing | Self::Habits => 3,
            Self::Color | Self::Appearance | Self::Material | Self::Frame | Self::SiteColor | Self::Details => 4,
            Self::Search | Self::Privacy => 5,
            Self::Favorites => 6,
            Self::System | Self::Links => 7,
            Self::Cli => 8,
            Self::Finish => 9,
        }
    }

    /// Where the journey's camera stands for it: one station a screen,
    /// counted from 1, whether or not this setup asks it.
    pub fn station(self) -> usize {
        self.index() + 1
    }
}

/// The chapters setup's progress rail names, in order.
pub const CHAPTERS: [&str; 9] =
    ["Your browser", "Navigation", "Tabs", "Appearance", "Search & privacy", "Pinned sites", "macOS", "Command line", "Ready"];

/// A browser setup can start from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Browser {
    pub id: &'static str,
    pub name: &'static str,
    pub bundle: &'static str,
}

pub const BROWSERS: [Browser; 9] = [
    Browser { id: "arc", name: "Arc", bundle: "company.thebrowser.Browser" },
    Browser { id: "dia", name: "Dia", bundle: "company.thebrowser.dia" },
    Browser { id: "chrome", name: "Chrome", bundle: "com.google.Chrome" },
    Browser { id: "safari", name: "Safari", bundle: "com.apple.Safari" },
    Browser { id: "firefox", name: "Firefox", bundle: "org.mozilla.firefox" },
    Browser { id: "zen", name: "Zen", bundle: "app.zen-browser.zen" },
    Browser { id: "brave", name: "Brave", bundle: "com.brave.Browser" },
    Browser { id: "edge", name: "Edge", bundle: "com.microsoft.edgemac" },
    Browser { id: "helium", name: "Helium", bundle: "net.imput.helium" },
];

pub fn browser(id: &str) -> Option<&'static Browser> {
    BROWSERS.iter().find(|b| b.id == id)
}

/// A site setup offers to pin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Favorite {
    pub id: &'static str,
    pub label: &'static str,
    pub url: &'static str,
}

pub const FAVORITES: [Favorite; 12] = [
    Favorite { id: "gmail", label: "Gmail", url: "https://mail.google.com/" },
    Favorite { id: "calendar", label: "Calendar", url: "https://calendar.google.com/" },
    Favorite { id: "slack", label: "Slack", url: "https://app.slack.com/" },
    Favorite { id: "notion", label: "Notion", url: "https://www.notion.so/" },
    Favorite { id: "figma", label: "Figma", url: "https://www.figma.com/" },
    Favorite { id: "github", label: "GitHub", url: "https://github.com/" },
    Favorite { id: "linear", label: "Linear", url: "https://linear.app/" },
    Favorite { id: "docs", label: "Docs", url: "https://docs.google.com/" },
    Favorite { id: "drive", label: "Drive", url: "https://drive.google.com/" },
    Favorite { id: "outlook", label: "Outlook", url: "https://outlook.office.com/mail/" },
    Favorite { id: "youtube", label: "YouTube", url: "https://www.youtube.com/" },
    Favorite { id: "spotify", label: "Spotify", url: "https://open.spotify.com/" },
];

/// Search engines setup offers, by Chromium's setup key.
pub const SEARCH_ENGINES: [(&str, &str); 7] = [
    ("google", "Google"),
    ("bing", "Bing"),
    ("duckduckgo", "DuckDuckGo"),
    ("ecosia", "Ecosia"),
    ("brave", "Brave Search"),
    ("kagi", "Kagi"),
    ("startpage", "Startpage"),
];

/// Where setup is: the question, the browser it starts from ("" none,
/// "fresh", or a browser's id), whether every question is asked, and the
/// sites chosen to pin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub screen: Screen,
    pub source: String,
    pub custom: bool,
    pub favorites: Vec<String>,
}

impl Default for Progress {
    fn default() -> Self {
        read_progress(None)
    }
}

/// Saved progress, keeping current ids and dropping old or unknown values.
pub fn read_progress(value: Option<&WelcomeProgress>) -> Progress {
    let screen = value.and_then(|v| v.screen.as_deref()).and_then(Screen::parse).unwrap_or(Screen::Source);
    let source = value.and_then(|v| v.source.as_deref()).unwrap_or_default();
    let source = if browser(source).is_some() || source == "fresh" { source.to_owned() } else { String::new() };
    let mut seen = BTreeSet::new();
    let favorites = value
        .and_then(|v| v.favorites.as_ref())
        .into_iter()
        .flatten()
        .filter(|id| FAVORITES.iter().any(|f| f.id == id.as_str()) && seen.insert(id.as_str().to_owned()))
        .cloned()
        .collect();
    Progress { screen, source, custom: value.and_then(|v| v.custom) != Some(false), favorites }
}

impl Progress {
    /// As Chromium saves it.
    pub fn to_welcome(&self) -> WelcomeProgress {
        WelcomeProgress {
            screen: Some(self.screen.as_str().to_owned()),
            source: Some(self.source.clone()),
            custom: Some(self.custom),
            favorites: Some(self.favorites.clone()),
        }
    }

    /// A browser chosen and its preset kept: only the preset's questions.
    fn preset(&self) -> bool {
        !self.source.is_empty() && self.source != "fresh" && !self.custom
    }
}

/// Where tabs go: down the side or along the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabsPlace {
    Side,
    Top,
}

impl TabsPlace {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Side => "side",
            Self::Top => "top",
        }
    }
}

const PRESET_SCREENS: [Screen; 10] = [
    Screen::Source,
    Screen::Import,
    Screen::Color,
    Screen::Material,
    Screen::Frame,
    Screen::Privacy,
    Screen::Favorites,
    Screen::System,
    Screen::Cli,
    Screen::Finish,
];

/// The questions this setup asks. `importable` when the chosen browser's
/// data is on this Mac.
pub fn route(progress: &Progress, layout: TabsPlace, glass: bool, importable: bool) -> Vec<Screen> {
    let preset = progress.preset();
    Screen::ALL
        .into_iter()
        .filter(|&screen| {
            let skipped = (screen == Screen::Address && layout == TabsPlace::Top)
                || (screen == Screen::Material && !glass)
                || (screen == Screen::Import && !importable);
            !skipped && (!preset || PRESET_SCREENS.contains(&screen))
        })
        .collect()
}

/// How setup moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Next,
    Back,
    /// On to the next chapter.
    Skip,
}

pub fn next_screen(current: Screen, route: &[Screen], movement: Move) -> Screen {
    if movement == Move::Back {
        return route.iter().copied().rfind(|s| *s < current).unwrap_or(current);
    }
    route
        .iter()
        .copied()
        .find(|s| *s > current && (movement != Move::Skip || s.chapter() > current.chapter()))
        .unwrap_or(Screen::Finish)
}

/// The preferences setup asks about, and what each may be in a setup code.
#[derive(Clone, Copy, Debug)]
enum Allowed {
    Strings(&'static [&'static str]),
    Flag,
    /// 0 to 1.
    Amount,
    /// A whole number of points, 0 to 12.
    Frame,
}

const SETUP_KEYS: [(SimpleKey, &str, Allowed); 19] = [
    (SimpleKey::address_bar, "addressBar", Allowed::Strings(&["sidebar", "toolbar"])),
    (SimpleKey::command_bar_placement, "commandBarPlacement", Allowed::Strings(&["field", "centred"])),
    (SimpleKey::new_tab_popup, "newTabPopup", Allowed::Flag),
    (SimpleKey::new_tab_position, "newTabPosition", Allowed::Strings(&["top", "end", "adjacent"])),
    (SimpleKey::tab_tidy_hours, "tabTidyHours", Allowed::Strings(&["off", "12", "24", "168"])),
    (SimpleKey::shared_tabs, "sharedTabs", Allowed::Flag),
    (SimpleKey::adaptive_favorites, "adaptiveFavorites", Allowed::Flag),
    (SimpleKey::peek_modifier, "peekModifier", Allowed::Strings(&["off", "shift", "option"])),
    (SimpleKey::undo_reopens_tab, "undoReopensTab", Allowed::Flag),
    (SimpleKey::group_link_tabs, "groupLinkTabs", Allowed::Flag),
    (SimpleKey::interface_style, "interfaceStyle", Allowed::Strings(&["glass", "classic"])),
    (SimpleKey::glass_tint_with_theme, "glassTintWithTheme", Allowed::Flag),
    (SimpleKey::glass_tint_amount, "glassTintAmount", Allowed::Amount),
    (SimpleKey::borderless_mode, "borderlessMode", Allowed::Flag),
    (SimpleKey::page_frame, "pageFrame", Allowed::Frame),
    (SimpleKey::toolbar_color, "toolbarColor", Allowed::Strings(&["match", "soft", "vivid", "workspace", "white"])),
    (SimpleKey::hide_toolbar_on_scroll, "hideToolbarOnScroll", Allowed::Flag),
    (SimpleKey::bookmarks_bar, "bookmarksBar", Allowed::Strings(&["always", "newTab", "never"])),
    (SimpleKey::external_links, "externalLinks", Allowed::Strings(&["tab", "compact"])),
];

impl Allowed {
    fn admits(self, value: &Value) -> bool {
        match self {
            Self::Strings(list) => value.as_str().is_some_and(|s| list.contains(&s)),
            Self::Flag => value.is_boolean(),
            Self::Amount => value.as_f64().is_some_and(|n| (0.0..=1.0).contains(&n)),
            Self::Frame => value.as_f64().is_some_and(|n| n.fract() == 0.0 && (0.0..=12.0).contains(&n)) && !value.is_string(),
        }
    }
}

/// Setup's answers to the preferences it asks about, as JSON values
/// (`Partial<SetupPreferences>`), in the order given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SetupPatch(pub Vec<(SimpleKey, Value)>);

impl SetupPatch {
    pub fn set(&mut self, key: SimpleKey, value: Value) {
        self.0.retain(|(k, _)| *k != key);
        self.0.push((key, value));
    }

    pub fn get(&self, key: SimpleKey) -> Option<&Value> {
        self.0.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The preferences with these answers.
    pub fn apply(&self, prefs: &mut ShellPrefs) {
        for (key, value) in &self.0 {
            prefs.read_simple(*key, raw(value).as_deref());
        }
    }

    /// The keys it changes.
    pub fn keys(&self) -> impl Iterator<Item = SimpleKey> + '_ {
        self.0.iter().map(|(k, _)| *k)
    }
}

/// A JSON answer as the preference store spells it.
fn raw(value: &Value) -> Option<String> {
    match value {
        Value::Bool(true) => Some("on".to_owned()),
        Value::Bool(false) => Some("off".to_owned()),
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => n.as_f64().map(|n| if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{n}") }),
        _ => None,
    }
}

/// A setup preference as JSON, as `prefs` has it.
fn current(prefs: &ShellPrefs, key: SimpleKey) -> Value {
    use crate::prefs::Choice;
    let text = |s: &str| Value::String(s.to_owned());
    // Whole numbers as JavaScript writes them.
    let number = |n: f64| if n.fract() == 0.0 { Value::from(n as i64) } else { Value::from(n) };
    match key {
        SimpleKey::address_bar => text(prefs.address_bar.as_str()),
        SimpleKey::command_bar_placement => text(prefs.command_bar_placement.as_str()),
        SimpleKey::new_tab_popup => Value::Bool(prefs.new_tab_popup),
        SimpleKey::new_tab_position => text(prefs.new_tab_position.as_str()),
        SimpleKey::tab_tidy_hours => text(prefs.tab_tidy_hours.as_str()),
        SimpleKey::shared_tabs => Value::Bool(prefs.shared_tabs),
        SimpleKey::adaptive_favorites => Value::Bool(prefs.adaptive_favorites),
        SimpleKey::peek_modifier => text(prefs.peek_modifier.as_str()),
        SimpleKey::undo_reopens_tab => Value::Bool(prefs.undo_reopens_tab),
        SimpleKey::group_link_tabs => Value::Bool(prefs.group_link_tabs),
        SimpleKey::interface_style => text(prefs.interface_style.as_str()),
        SimpleKey::glass_tint_with_theme => Value::Bool(prefs.glass_tint_with_theme),
        SimpleKey::glass_tint_amount => number(prefs.glass_tint_amount),
        SimpleKey::borderless_mode => Value::Bool(prefs.borderless_mode),
        SimpleKey::page_frame => number(prefs.page_frame),
        SimpleKey::toolbar_color => text(prefs.toolbar_color.as_str()),
        SimpleKey::hide_toolbar_on_scroll => Value::Bool(prefs.hide_toolbar_on_scroll),
        SimpleKey::bookmarks_bar => text(prefs.bookmarks_bar.as_str()),
        SimpleKey::external_links => text(prefs.external_links.as_str()),
        _ => Value::Null,
    }
}

/// What a browser setup starts from sets.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub layout: TabsPlace,
    pub engine: &'static str,
    pub shell: SetupPatch,
}

pub fn browser_preset(source: &str) -> Preset {
    let (arc, dia, zen) = (source == "arc", source == "dia", source == "zen");
    let sidebar = arc || dia || zen;
    let text = |s: &str| Value::String(s.to_owned());
    let shell = SetupPatch(vec![
        (SimpleKey::address_bar, text(if arc || zen { "sidebar" } else { "toolbar" })),
        (SimpleKey::command_bar_placement, text(if arc || zen { "centred" } else { "field" })),
        (SimpleKey::new_tab_popup, Value::Bool(arc || zen)),
        (SimpleKey::new_tab_position, text(if arc || zen { "top" } else { "end" })),
        (SimpleKey::tab_tidy_hours, text(if arc { "12" } else { "off" })),
        (SimpleKey::shared_tabs, Value::Bool(arc)),
        (SimpleKey::adaptive_favorites, Value::Bool(arc || zen)),
        (SimpleKey::peek_modifier, text(if sidebar && !zen { "shift" } else { "option" })),
        (SimpleKey::undo_reopens_tab, Value::Bool(arc)),
        (SimpleKey::group_link_tabs, Value::Bool(dia)),
        (SimpleKey::toolbar_color, text(if dia || source == "safari" { "match" } else { "white" })),
        (SimpleKey::hide_toolbar_on_scroll, Value::Bool(arc || dia)),
        (SimpleKey::bookmarks_bar, text(if sidebar || source == "safari" { "never" } else { "newTab" })),
        (SimpleKey::external_links, text(if arc || dia { "compact" } else { "tab" })),
    ]);
    Preset {
        layout: if sidebar { TabsPlace::Side } else { TabsPlace::Top },
        engine: match source {
            "brave" => "brave",
            "edge" => "bing",
            _ => "google",
        },
        shell,
    }
}

const CODE_PREFIX: &str = "MERLIN1:";
const CODE_LIMIT: usize = 8192;

/// Content blocking as a setup code carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blocking {
    pub enabled: bool,
    pub automatic: bool,
}

/// One Mac's setup, for another.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupCode {
    pub layout: TabsPlace,
    /// "last" or "start".
    pub startup: String,
    pub mode: AppearanceMode,
    pub accent: AppearanceAccent,
    pub engine: Option<String>,
    pub blocking: Option<Blocking>,
    pub favorites: Vec<String>,
    pub theme: Option<WorkspaceTheme>,
    pub shell: SetupPatch,
}

/// The code for `options` with `prefs`' answers to setup's preferences
/// (its `shell` is ignored).
pub fn make_setup_code(options: &SetupCode, prefs: &ShellPrefs) -> String {
    let mut data = Map::new();
    data.insert("layout".into(), options.layout.as_str().into());
    data.insert("startup".into(), options.startup.clone().into());
    data.insert("mode".into(), options.mode.as_str().into());
    data.insert("accent".into(), options.accent.as_str().into());
    if let Some(engine) = &options.engine {
        data.insert("engine".into(), engine.clone().into());
    }
    data.insert("favorites".into(), options.favorites.clone().into());
    if let Some(blocking) = options.blocking {
        data.insert("blocking".into(), serde_json::json!({ "enabled": blocking.enabled, "automatic": blocking.automatic }));
    }
    data.insert("theme".into(), options.theme.as_ref().and_then(|t| serde_json::to_value(t).ok()).unwrap_or(Value::Null));
    let shell: Map<String, Value> = SETUP_KEYS.iter().map(|(key, name, _)| ((*name).to_owned(), current(prefs, *key))).collect();
    data.insert("shell".into(), Value::Object(shell));
    format!("{CODE_PREFIX}{}", encode_uri_component(&Value::Object(data).to_string()))
}

/// A setup code's choices; `None` for anything else, or a code that asks
/// for more than setup's own preferences.
pub fn read_setup_code(input: &str) -> Option<SetupCode> {
    let code = input.trim();
    if !code.starts_with(CODE_PREFIX) || code.len() > CODE_LIMIT {
        return None;
    }
    let data: Value = serde_json::from_str(&decode_uri_component(&code[CODE_PREFIX.len()..])?).ok()?;
    let data = data.as_object()?;
    let text = |key: &str| data.get(key).and_then(Value::as_str);
    let layout = match text("layout")? {
        "side" => TabsPlace::Side,
        "top" => TabsPlace::Top,
        _ => return None,
    };
    let startup = text("startup").filter(|s| *s == "last" || *s == "start")?.to_owned();
    let mode = AppearanceMode::ALL.into_iter().find(|m| Some(m.as_str()) == text("mode"))?;
    let accent = AppearanceAccent::ALL.into_iter().find(|a| Some(a.as_str()) == text("accent"))?;
    let shell = data.get("shell")?.as_object()?;
    let favorites = data.get("favorites")?.as_array()?;
    if favorites.len() > FAVORITES.len() {
        return None;
    }
    let mut chosen: Vec<String> = Vec::new();
    for id in favorites {
        let id = id.as_str().filter(|id| FAVORITES.iter().any(|f| f.id == *id))?;
        if !chosen.iter().any(|c| c == id) {
            chosen.push(id.to_owned());
        }
    }
    let engine = match data.get("engine") {
        None => None,
        Some(engine) => Some(engine.as_str().filter(|e| SEARCH_ENGINES.iter().any(|(id, _)| id == e))?.to_owned()),
    };
    let blocking = match data.get("blocking") {
        None => None,
        Some(Value::Object(b)) if b.len() == 2 => {
            Some(Blocking { enabled: b.get("enabled")?.as_bool()?, automatic: b.get("automatic")?.as_bool()? })
        }
        Some(_) => return None,
    };
    let theme = match data.get("theme") {
        Some(Value::Null) => None,
        Some(value) => Some(parse_workspace_theme(value)?),
        None => return None,
    };
    let mut patch = SetupPatch::default();
    for (name, value) in shell {
        let (key, _, allowed) = SETUP_KEYS.iter().find(|(_, n, _)| n == name)?;
        if !allowed.admits(value) {
            return None;
        }
        patch.0.push((*key, value.clone()));
    }
    Some(SetupCode { layout, startup, mode, accent, engine, blocking, favorites: chosen, theme, shell: patch })
}

/// JavaScript's `encodeURIComponent`.
fn encode_uri_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// JavaScript's `decodeURIComponent`; `None` where it would throw.
fn decode_uri_component(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let hex = text.get(at + 1..at + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn progress(source: &str, custom: bool) -> Progress {
        read_progress(Some(&WelcomeProgress {
            screen: None,
            source: Some(source.to_owned()),
            custom: Some(custom),
            favorites: None,
        }))
    }

    #[test]
    fn fresh_skipped_and_customized_setups_use_the_full_route_and_respect_platform_and_layout() {
        for source in ["", "fresh", "arc"] {
            let p = progress(source, true);
            assert_eq!(route(&p, TabsPlace::Side, true, true), Screen::ALL.to_vec());
            let short: Vec<Screen> =
                Screen::ALL.into_iter().filter(|s| ![Screen::Address, Screen::Material, Screen::Import].contains(s)).collect();
            assert_eq!(route(&p, TabsPlace::Top, false, false), short);
        }
    }

    #[test]
    fn the_import_step_follows_the_browser_choice_only_when_its_data_is_on_this_mac() {
        let arc = progress("arc", false);
        assert_eq!(next_screen(Screen::Source, &route(&arc, TabsPlace::Side, true, true), Move::Next), Screen::Import);
        assert_eq!(next_screen(Screen::Import, &route(&arc, TabsPlace::Side, true, true), Move::Next), Screen::Color);
        assert_eq!(next_screen(Screen::Source, &route(&arc, TabsPlace::Side, true, false), Move::Next), Screen::Color);
        assert_eq!(next_screen(Screen::Source, &route(&arc, TabsPlace::Side, true, true), Move::Skip), Screen::Color);
        let saved = WelcomeProgress { screen: Some("import".into()), ..Default::default() };
        assert_eq!(read_progress(Some(&saved)).screen, Screen::Import);
    }

    #[test]
    fn the_preset_supplies_behaviour_while_back_and_skip_use_the_current_route() {
        let preset = browser_preset("arc");
        assert_eq!(preset.layout, TabsPlace::Side);
        assert_eq!(preset.shell.get(SimpleKey::command_bar_placement), Some(&Value::from("centred")));
        let short = route(&progress("arc", false), preset.layout, true, false);
        assert_eq!(next_screen(Screen::Source, &short, Move::Next), Screen::Color);
        assert_eq!(next_screen(Screen::Color, &short, Move::Back), Screen::Source);
        assert_eq!(next_screen(Screen::Color, &short, Move::Skip), Screen::Privacy);
        let full = route(&progress("arc", true), preset.layout, true, false);
        assert_eq!(next_screen(Screen::Position, &full, Move::Back), Screen::NewTab);
        assert_eq!(next_screen(Screen::Position, &full, Move::Skip), Screen::Color);
    }

    #[test]
    fn progress_keeps_current_ids_and_filters_old_or_unknown_values() {
        let old = WelcomeProgress {
            screen: Some("workspace".into()),
            source: Some("unknown".into()),
            custom: None,
            favorites: Some(vec!["github".into(), "github".into(), "unknown".into()]),
        };
        assert_eq!(
            read_progress(Some(&old)),
            Progress { screen: Screen::Source, source: String::new(), custom: true, favorites: vec!["github".into()] }
        );
        let links = WelcomeProgress { screen: Some("links".into()), ..Default::default() };
        assert_eq!(read_progress(Some(&links)).screen, Screen::Links);
    }

    #[test]
    fn setup_codes_round_trip_preferences_and_reject_system_side_effects() {
        let mut prefs = ShellPrefs::default();
        let patch = SetupPatch(vec![
            (SimpleKey::new_tab_position, Value::from("adjacent")),
            (SimpleKey::shared_tabs, Value::Bool(true)),
            (SimpleKey::external_links, Value::from("compact")),
        ]);
        patch.apply(&mut prefs);
        let options = SetupCode {
            layout: TabsPlace::Side,
            startup: "start".into(),
            mode: AppearanceMode::Dark,
            accent: AppearanceAccent::Ocean,
            engine: Some("kagi".into()),
            blocking: None,
            favorites: vec!["github".into(), "gmail".into()],
            theme: None,
            shell: SetupPatch::default(),
        };
        let code = make_setup_code(&options, &prefs);
        let read = read_setup_code(&code).expect("the code reads back");
        let mut applied = ShellPrefs::default();
        read.shell.apply(&mut applied);
        assert_eq!(applied, prefs);
        assert_eq!(SetupCode { shell: SetupPatch::default(), ..read.clone() }, options);
        assert_eq!(read.shell.0.len(), SETUP_KEYS.len());
        let invalid = |shell: Value| {
            let mut data = serde_json::json!({ "layout": "side", "startup": "start", "mode": "dark", "accent": "ocean",
                "engine": "kagi", "favorites": ["github", "gmail"], "theme": null });
            data["shell"] = shell;
            format!("{CODE_PREFIX}{}", encode_uri_component(&data.to_string()))
        };
        assert!(read_setup_code(&invalid(serde_json::json!({ "makeDefaultBrowser": true }))).is_none());
        assert!(read_setup_code(&invalid(serde_json::json!({ "newTabPosition": "somewhere" }))).is_none());
        assert!(read_setup_code(&invalid(serde_json::json!({ "pageFrame": 4 }))).is_some());
        assert!(read_setup_code(&invalid(serde_json::json!({ "pageFrame": 4.5 }))).is_none());
        assert!(read_setup_code("MERLIN1:%").is_none());
    }

    #[test]
    fn codes_from_the_react_shell_read_the_same() {
        let react = "MERLIN1:%7B%22layout%22%3A%22top%22%2C%22startup%22%3A%22last%22%2C%22mode%22%3A%22light%22%2C%22accent%22%3A%22fern%22%2C%22favorites%22%3A%5B%5D%2C%22theme%22%3Anull%2C%22shell%22%3A%7B%22pageFrame%22%3A8%2C%22glassTintAmount%22%3A0.35%7D%7D";
        let code = read_setup_code(react).expect("reads");
        assert_eq!(code.layout, TabsPlace::Top);
        assert_eq!(code.accent, AppearanceAccent::Fern);
        let mut prefs = ShellPrefs::default();
        code.shell.apply(&mut prefs);
        assert_eq!(prefs.page_frame, 8.0);
        assert_eq!(prefs.glass_tint_amount, 0.35);
    }
}

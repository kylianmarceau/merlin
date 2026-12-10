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
pub fn current(prefs: &ShellPrefs, key: SimpleKey) -> Value {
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

impl Screen {
    /// Its question and the line under it (`headings` in `SetupPages.tsx`).
    pub const fn heading(self) -> (&'static str, &'static str) {
        match self {
            Self::Source => {
                ("Which browser feels like home?", "Merlin starts from its settings. You can change any of them later.")
            }
            Self::Import => (
                "Bring your things along",
                "Merlin copies them from this Mac. Nothing is uploaded, and the other browser stays as it is.",
            ),
            Self::Layout => ("Where do your tabs belong?", "See how each layout feels in your window."),
            Self::Address => ("Place the address bar", "Choose where navigation sits when tabs are in the sidebar."),
            Self::Command => ("Place the command bar", "Choose where Merlin searches when you press ⌘L."),
            Self::NewTab => ("Open a new tab", "Choose what you see when you press ⌘T."),
            Self::Position => ("Place new tabs", "Choose where a new tab lands in your tab list."),
            Self::Tidy => ("Manage inactive tabs", "Keep them open or move them to Recently Closed after a set time."),
            Self::Startup => ("Pick up where you left off", "Choose what Merlin opens when you return."),
            Self::Sharing => ("Share tabs between windows", "Choose whether normal windows show the same tab list."),
            Self::Habits => ("Customize tab shortcuts", "Make your favorite sites and link actions easier to reach."),
            Self::Color => ("Choose a workspace colour", "Pick a colour or blend up to three colours for your window."),
            Self::Appearance => ("Set your appearance", "Follow macOS or choose a light or dark window."),
            Self::Material => ("Choose a window material", "Set how buttons, fields, and panels look."),
            Self::Frame => ("Frame the page", "Adjust the space between the page and the window."),
            Self::SiteColor => ("Choose a toolbar colour", "Keep your workspace colour or let each site tint the toolbar."),
            Self::Details => ("Set the finishing details", "Choose an app icon, toolbar behavior, and bookmarks bar."),
            Self::Search => ("Choose a search engine", "Merlin uses it when you enter search terms."),
            Self::Privacy => ("Set your privacy controls", "Choose what Merlin blocks and which updates it checks for."),
            Self::Favorites => ("Pin your favorite sites", "Keep the sites you visit most within reach when you open Merlin."),
            Self::System => ("Make Merlin at home", "Choose how Merlin fits into macOS. Continue applies the selected changes."),
            Self::Links => ("Open links from other apps", "Choose where links from Mail, Messages, and other apps appear."),
            Self::Cli => (
                "Use Merlin from Terminal",
                "Install the Merlin CLI to open pages, list tabs, and work with workspaces from your Mac.",
            ),
            Self::Finish => ("Your workspace is ready", "Start browsing or try Merlin’s keyboard shortcuts in the field guide."),
        }
    }
}

/// A place in setup's scroll document and the station the camera stands
/// at when it is at the top of the window (`SetupJourney.tsx`'s stops).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub y: f64,
    pub station: f64,
}

/// Where the journey's camera stands with the document scrolled to `y` in
/// a window `height` tall (`MerlinSnowJourney.update`): it travels from one
/// stop's station to the next as the next page rises into view.
pub fn travel_station(stops: &[Stop], y: f64, height: f64) -> f64 {
    let Some(first) = stops.first() else { return 0.0 };
    let mut station = first.station;
    for pair in stops.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b.y <= a.y {
            continue;
        }
        let start = a.y.max(b.y - height);
        let progress = ((y - start) / (b.y - start).max(1.0)).clamp(0.0, 1.0);
        station = a.station + (b.station - a.station) * progress;
        if y < b.y {
            break;
        }
    }
    station
}

/// A chapter page's fade and drift as the document scrolls past it
/// (`SetupJourney.tsx`, where the native page dissolve is unavailable): its
/// opacity, and how far down it is moved. `top` and `bottom` are where the
/// page rests: its own top, and its top once a taller page has scrolled
/// to its end.
pub fn chapter_motion(y: f64, top: f64, bottom: f64, height: f64) -> (f64, f64) {
    let range = [top - height * 0.68, top, (top + 1.0).max(bottom), bottom + height * 0.58];
    let opacity = interpolate(y, range, [0.0, 1.0, 1.0, 0.0]);
    let drift = interpolate(y, range, [-height * 0.43, 0.0, 0.0, height * 0.34]);
    (opacity, drift)
}

/// The film's opacity as setup scrolls away from it.
pub fn film_opacity(y: f64, height: f64) -> f64 {
    interpolate3(y, [0.0, height * 0.13, height * 0.96], [1.0, 1.0, 0.0])
}

fn interpolate(x: f64, input: [f64; 4], output: [f64; 4]) -> f64 {
    if x <= input[0] {
        return output[0];
    }
    for i in 0..3 {
        if x <= input[i + 1] {
            let span = input[i + 1] - input[i];
            let t = if span > 0.0 { (x - input[i]) / span } else { 1.0 };
            return output[i] + (output[i + 1] - output[i]) * t;
        }
    }
    output[3]
}

fn interpolate3(x: f64, input: [f64; 3], output: [f64; 3]) -> f64 {
    interpolate(x, [input[0], input[1], input[2], input[2]], [output[0], output[1], output[2], output[2]])
}

/// How long the camera takes between stations `distance` apart, in
/// milliseconds (`duration.chapterScroll` plus a little for each doubling).
pub fn travel_time(base: f64, distance: f64) -> f64 {
    base + (80.0 * distance.max(1.0).log2()).min(240.0)
}

/// The ease of a trip between chapters (`curve.chapter`): smootherstep.
pub fn chapter_curve(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// An answer's accessible name: its title, and its detail after a comma.
pub fn answer_label(title: &str, detail: Option<&str>) -> String {
    match detail {
        Some(detail) if !detail.is_empty() => format!("{title}, {detail}"),
        _ => title.to_owned(),
    }
}

/// One category's import, as the importer reports it.
#[derive(Clone, Copy, Debug)]
pub struct ImportTally<'a> {
    pub category: &'a str,
    pub count: u64,
    pub found: Option<u64>,
    pub skipped: Option<u64>,
    pub error: Option<&'a str>,
    /// macOS kept Merlin from reading the browser's data.
    pub access: bool,
}

/// How an import went, for its line's tone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Added,
    Nothing,
    Failed,
}

/// `1234567` as "1,234,567".
pub fn thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// What an import of one category did, in a line (`importOutcome`);
/// `on_bar` when the bookmarks went onto Merlin's empty Bookmarks Bar.
pub fn import_outcome(tally: &ImportTally, on_bar: bool) -> (String, Outcome) {
    if let Some(error) = tally.error {
        let text = if tally.access { "macOS didn’t allow Merlin to read this." } else { error };
        return (text.to_owned(), Outcome::Failed);
    }
    let found = tally.found.unwrap_or(tally.count + tally.skipped.unwrap_or(0));
    if found == 0 {
        return ("Nothing to bring over".to_owned(), Outcome::Nothing);
    }
    if tally.count == 0 {
        return ("Already in Merlin".to_owned(), Outcome::Nothing);
    }
    let n = thousands(tally.count);
    let one = tally.count == 1;
    let text = match tally.category {
        "bookmarks" => format!("{n} added to {}", if on_bar { "your Bookmarks Bar" } else { "Other Bookmarks" }),
        "history" => format!("{n} {} added to History", if one { "page" } else { "pages" }),
        _ => format!("{n} {} opened", if one { "tab" } else { "tabs" }),
    };
    (text, Outcome::Added)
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
    #[test]
    fn the_camera_travels_as_the_next_page_rises() {
        let h = 800.0;
        let stops = [Stop { y: 0.0, station: 0.0 }, Stop { y: h, station: 1.0 }, Stop { y: 2.0 * h, station: 3.0 }];
        assert_eq!(travel_station(&stops, 0.0, h), 0.0);
        assert!((travel_station(&stops, 200.0, h) - 0.25).abs() < 1e-9);
        assert_eq!(travel_station(&stops, h, h), 1.0);
        assert!((travel_station(&stops, 1.5 * h, h) - 2.0).abs() < 1e-9);
        assert_eq!(travel_station(&stops, 2.0 * h, h), 3.0);
        assert_eq!(travel_station(&stops, 3.0 * h, h), 3.0);
        assert_eq!(travel_station(&[], 10.0, h), 0.0);
        // A tall page holds its station until the next one rises.
        let tall = [Stop { y: 0.0, station: 1.0 }, Stop { y: 2000.0, station: 2.0 }];
        assert_eq!(travel_station(&tall, 600.0, h), 1.0);
        assert!((travel_station(&tall, 1600.0, h) - 0.5 - 1.0).abs() < 1e-9);
    }

    #[test]
    fn chapters_fade_in_from_above_and_out_below() {
        let h = 1000.0;
        assert_eq!(chapter_motion(1000.0, 1000.0, 1000.0, h), (1.0, 0.0));
        let (o, d) = chapter_motion(320.0, 1000.0, 1000.0, h);
        assert_eq!(o, 0.0);
        assert_eq!(d, -430.0);
        let (o, d) = chapter_motion(1290.0, 1000.0, 1000.0, h);
        assert!((o - 0.5).abs() < 0.01 && (d - 170.0).abs() < 1.0, "{o} {d}");
        assert_eq!(chapter_motion(5000.0, 1000.0, 1000.0, h), (0.0, 340.0));
        assert_eq!(film_opacity(0.0, h), 1.0);
        assert_eq!(film_opacity(130.0, h), 1.0);
        assert_eq!(film_opacity(960.0, h), 0.0);
    }

    #[test]
    fn every_screen_has_a_heading() {
        for screen in Screen::ALL {
            let (title, detail) = screen.heading();
            assert!(!title.is_empty() && !detail.is_empty(), "{screen:?}");
        }
        assert_eq!(answer_label("In the sidebar", Some("A vertical list of tabs")), "In the sidebar, A vertical list of tabs");
        assert_eq!(answer_label("Gmail", None), "Gmail");
        assert_eq!(travel_time(500.0, 1.0), 500.0);
        assert_eq!(travel_time(500.0, 64.0), 740.0);
    }

    #[test]
    fn import_outcomes_read_as_react_writes_them() {
        let tally = |category, count, found, error, access| ImportTally { category, count, found, skipped: None, error, access };
        assert_eq!(
            import_outcome(&tally("bookmarks", 1200, Some(1200), None, false), true).0,
            "1,200 added to your Bookmarks Bar"
        );
        assert_eq!(import_outcome(&tally("bookmarks", 2, Some(2), None, false), false).0, "2 added to Other Bookmarks");
        assert_eq!(import_outcome(&tally("history", 1, Some(1), None, false), false).0, "1 page added to History");
        assert_eq!(import_outcome(&tally("tabs", 3, Some(3), None, false), false), ("3 tabs opened".into(), Outcome::Added));
        assert_eq!(import_outcome(&tally("tabs", 0, Some(0), None, false), false).0, "Nothing to bring over");
        assert_eq!(import_outcome(&tally("tabs", 0, Some(2), None, false), false).0, "Already in Merlin");
        assert_eq!(
            import_outcome(&tally("tabs", 0, None, Some("No"), true), false),
            ("macOS didn’t allow Merlin to read this.".into(), Outcome::Failed)
        );
        assert_eq!(thousands(1234567), "1,234,567");
        assert_eq!(thousands(12), "12");
    }
}

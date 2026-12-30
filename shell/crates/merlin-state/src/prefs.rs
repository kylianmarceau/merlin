//! Preferences the shell keeps itself, in AppKit's user defaults rather than
//! the Chromium profile (`state/shellPrefs.ts`, `state/shellPrefsStorage.ts`).
//!
//! Each is saved under `MerlinShell.<key>` with the same keys and encodings
//! the React shell used, so either shell reads the other's. A default value
//! is never written: an absent key always means "the default", including for
//! Chromium, which reads `MerlinShell.warnBeforeClosingWindow` itself.

use std::fmt;

use crate::engines::{SiteEngines, parse_site_engines};
use crate::favourite_folders::{FavouriteFolder, parse_folders};
use crate::hot_key::HotKey;
use crate::link_rules::{LinkPlace, LinkRule, parse_rules};
use crate::private_site_prefs::PrivateSitePrefs;
use crate::spaces::{Space, read_space_catalog, write_space_catalog};
use crate::translation::TranslationRules;
use crate::workspace_theme::{WorkspaceTheme, parse_workspace_theme};

/// Where preferences are kept: `MerlinShell.<key>` in user defaults.
pub trait PreferenceStore {
    fn read(&self, key: &str) -> Option<String>;
    /// Writes `value`, or removes the key for `None`.
    fn write(&self, key: &str, value: Option<&str>);
}

/// A preference that takes one of a fixed set of words.
pub trait Choice: Sized + Copy + PartialEq + 'static {
    const ALL: &'static [Self];
    fn as_str(self) -> &'static str;
    fn parse(raw: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|c| c.as_str() == raw)
    }
}

macro_rules! choice {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name { $($variant),+ }
        impl Choice for $name {
            const ALL: &'static [Self] = &[$(Self::$variant),+];
            fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }
        }
    };
}

choice!(
    /// Glass draws popovers, fields and buttons in Liquid Glass; Classic keeps them solid.
    InterfaceStyle { Glass = "glass", Classic = "classic" }
);
choice!(AddressBarPlace { Sidebar = "sidebar", Toolbar = "toolbar" });
choice!(
    /// What ⌘S leaves of the sidebar.
    SidebarFold { Icons = "icons", Hidden = "hidden" }
);
choice!(
    /// ⌘L edits the address in its field, or in a field over the page.
    CommandBarPlace { Field = "field", Centred = "centred" }
);
choice!(TabGlow { Full = "full", Soft = "soft", Off = "off" });
choice!(ScrollBars { System = "system", Thin = "thin" });
choice!(BarSize { Default = "default", Large = "large" });
choice!(
    /// What Return does with a page that is already open in a tab.
    OpenPageReturn { Switch = "switch", Open = "open" }
);
choice!(SearchPreference { Website = "website", Search = "search" });
choice!(
    /// Activate a selection on Control release, on each Tab release or on each press.
    CtrlTabMode { Preview = "preview", OnTabRelease = "tabRelease", Immediate = "immediate" }
);
choice!(
    /// Control-Tab's tabs: cards five to a row, or one under the other.
    CtrlTabLayout { Grid = "grid", Vertical = "vertical" }
);
choice!(
    /// When the bookmarks bar shows.
    BookmarksBarWhen { Always = "always", NewTab = "newTab", Never = "never" }
);
choice!(NewTabPosition { End = "end", Top = "top", Adjacent = "adjacent" });
choice!(NewTabDesign { Echo = "echo", Keycap = "keycap", Merlin98 = "merlin98", Signal = "signal" });
choice!(TabTidyHours { Off = "off", Twelve = "12", Day = "24", Week = "168" });
choice!(PeekModifier { Off = "off", Shift = "shift", Option = "option" });
choice!(
    /// How the active tab and toolbar take the site's colour with tabs on top.
    ToolbarColor { Match = "match", Soft = "soft", Vivid = "vivid", Workspace = "workspace", White = "white" }
);
choice!(
    /// "Auto" follows the running build: Beta while it is a pre-release.
    UpdateChannel { Auto = "auto", Stable = "stable", Beta = "beta" }
);

/// Limits of the page frame, in points.
pub const PAGE_FRAME: (f64, f64, f64) = (0.0, 12.0, 8.0);
/// Limits of the sidebar's width, in points: (min, max, default).
pub const SIDEBAR_WIDTH: (f64, f64, f64) = (180.0, 400.0, 190.0);
/// How much of the Space's colour tinted glass takes by default.
pub const GLASS_TINT: f64 = 0.8;

/// How a value is saved.
trait Codec<T> {
    fn read(&self, raw: Option<&str>, default: &T) -> T;
    fn write(&self, value: &T, default: &T) -> Option<String>;
}

/// A switch saved as "on" or "off".
struct Flag;
impl Codec<bool> for Flag {
    fn read(&self, raw: Option<&str>, default: &bool) -> bool {
        match raw {
            Some("on") => true,
            Some("off") => false,
            _ => *default,
        }
    }
    fn write(&self, value: &bool, default: &bool) -> Option<String> {
        (value != default).then(|| if *value { "on" } else { "off" }.to_owned())
    }
}

struct OneOf;
impl<T: Choice> Codec<T> for OneOf {
    fn read(&self, raw: Option<&str>, default: &T) -> T {
        raw.and_then(T::parse).unwrap_or(*default)
    }
    fn write(&self, value: &T, default: &T) -> Option<String> {
        (value != default).then(|| value.as_str().to_owned())
    }
}

/// A number, clamped to its range.
struct Amount(f64, f64);
impl Codec<f64> for Amount {
    fn read(&self, raw: Option<&str>, default: &f64) -> f64 {
        match raw.map(str::trim).and_then(|r| if r.is_empty() { Some(0.0) } else { r.parse::<f64>().ok() }) {
            Some(n) if n.is_finite() => n.clamp(self.0, self.1),
            _ => *default,
        }
    }
    fn write(&self, value: &f64, default: &f64) -> Option<String> {
        (value != default).then(|| js_number(*value))
    }
}

/// A number as JavaScript's `String(n)` writes it.
fn js_number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e21 { format!("{}", n as i64) } else { format!("{n}") }
}

/// The workspace colour as JSON.
struct ThemeJson;
impl Codec<Option<WorkspaceTheme>> for ThemeJson {
    fn read(&self, raw: Option<&str>, _: &Option<WorkspaceTheme>) -> Option<WorkspaceTheme> {
        let value: serde_json::Value = serde_json::from_str(raw?).ok()?;
        parse_workspace_theme(&value)
    }
    fn write(&self, value: &Option<WorkspaceTheme>, _: &Option<WorkspaceTheme>) -> Option<String> {
        value.as_ref().and_then(|theme| serde_json::to_string(theme).ok())
    }
}

/// A shortcut, or none.
struct Keys;
impl Codec<Option<HotKey>> for Keys {
    fn read(&self, raw: Option<&str>, _: &Option<HotKey>) -> Option<HotKey> {
        raw.and_then(HotKey::parse)
    }
    fn write(&self, value: &Option<HotKey>, _: &Option<HotKey>) -> Option<String> {
        value.as_ref().map(HotKey::encode)
    }
}

/// What was chosen about translating.
struct Translating;
impl Codec<TranslationRules> for Translating {
    fn read(&self, raw: Option<&str>, _: &TranslationRules) -> TranslationRules {
        raw.and_then(TranslationRules::parse).unwrap_or_default()
    }
    fn write(&self, value: &TranslationRules, _: &TranslationRules) -> Option<String> {
        value.encode()
    }
}

/// Where links open.
struct Place;
impl Codec<LinkPlace> for Place {
    fn read(&self, raw: Option<&str>, default: &LinkPlace) -> LinkPlace {
        raw.and_then(LinkPlace::parse).unwrap_or_else(|| default.clone())
    }
    fn write(&self, value: &LinkPlace, default: &LinkPlace) -> Option<String> {
        (value != default).then(|| value.encode())
    }
}

/// Saved as "on"/"off" before it had three choices.
struct BookmarksBarCodec;
impl Codec<BookmarksBarWhen> for BookmarksBarCodec {
    fn read(&self, raw: Option<&str>, default: &BookmarksBarWhen) -> BookmarksBarWhen {
        match raw {
            Some("on") => BookmarksBarWhen::Always,
            Some("off") => BookmarksBarWhen::Never,
            Some(raw) => BookmarksBarWhen::parse(raw).unwrap_or(*default),
            None => *default,
        }
    }
    fn write(&self, value: &BookmarksBarWhen, default: &BookmarksBarWhen) -> Option<String> {
        OneOf.write(value, default)
    }
}

macro_rules! shell_prefs {
    ($($(#[$meta:meta])* $field:ident: $ty:ty = $default:expr, $key:literal, $codec:expr;)*) => {
        /// `ShellPrefs`: every window's shared preferences.
        #[derive(Clone, Debug, PartialEq)]
        pub struct ShellPrefs {
            $($(#[$meta])* pub $field: $ty,)*
            /// Sites with DRM-protected video open in WebKit.
            pub protected_video_in_webkit: bool,
            /// Sites the person moved to the other engine by hand.
            pub site_engines: SiteEngines,
            /// Favourites gathered into folders, by their pinned home pages.
            pub favourite_folders: Vec<FavouriteFolder>,
            /// Where links from apps and to sites open.
            pub link_rules: Vec<LinkRule>,
            /// In-memory site choices for open private sessions.
            pub private_sessions: PrivateSitePrefs,
            /// The spaces, in the switcher's order, the same in every window.
            pub spaces: Vec<Space>,
            pub closed_spaces: Vec<Space>,
            /// The spaces have been read; until then no window makes its first. Not saved.
            pub spaces_loaded: bool,
        }

        impl Default for ShellPrefs {
            fn default() -> Self {
                Self {
                    $($field: $default,)*
                    protected_video_in_webkit: true,
                    site_engines: SiteEngines::new(),
                    favourite_folders: Vec::new(),
                    link_rules: Vec::new(),
                    private_sessions: PrivateSitePrefs::new(),
                    spaces: Vec::new(),
                    closed_spaces: Vec::new(),
                    spaces_loaded: false,
                }
            }
        }

        /// A preference saved as one value.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[allow(non_camel_case_types)]
        pub enum SimpleKey { $($field),* }

        impl SimpleKey {
            pub const ALL: &'static [SimpleKey] = &[$(SimpleKey::$field),*];

            /// The user-defaults key, without `MerlinShell.`.
            pub fn key(self) -> &'static str {
                match self { $(Self::$field => $key),* }
            }

            pub fn parse(key: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|k| k.key() == key)
            }
        }

        impl ShellPrefs {
            /// Sets one simple preference from its saved form.
            pub fn read_simple(&mut self, key: SimpleKey, raw: Option<&str>) {
                let defaults = ShellPrefs::default();
                match key { $(SimpleKey::$field => self.$field = $codec.read(raw, &defaults.$field)),* }
            }

            /// One simple preference's saved form; `None` for the default.
            pub fn encode_simple(&self, key: SimpleKey) -> Option<String> {
                let defaults = ShellPrefs::default();
                match key { $(SimpleKey::$field => $codec.write(&self.$field, &defaults.$field)),* }
            }
        }
    };
}

shell_prefs! {
    /// New tabs start as a pop-up over the current page.
    new_tab_popup: bool = false, "newTabPopup", Flag;
    /// The full New Tab page keeps its design even when the pop-up is enabled.
    new_tab_design: NewTabDesign = NewTabDesign::Echo, "newTabDesign", OneOf;
    quiet_new_tab: bool = false, "quietNewTab", Flag;
    /// A new tab has shown the panel its colours are mixed in, as it does once.
    colours_met: bool = false, "coloursMet", Flag;
    // Unset is Match. Soft was the default before and saved nothing.
    toolbar_color: ToolbarColor = ToolbarColor::Match, "toolbarColor", OneOf;
    /// The window shell takes the site's colour, not the workspace's.
    shell_follows_site: bool = false, "shellFollowsSite", Flag;
    workspace_theme: Option<WorkspaceTheme> = None, "workspaceTheme", ThemeJson;
    interface_style: InterfaceStyle = InterfaceStyle::Glass, "interfaceStyle", OneOf;
    /// The glass takes the workspace colour.
    glass_tint_with_theme: bool = false, "glassTintWithTheme", Flag;
    /// How much of the workspace colour, 0 to 1.
    glass_tint_amount: f64 = GLASS_TINT, "glassTintAmount", Amount(0.0, 1.0);
    address_bar: AddressBarPlace = AddressBarPlace::Sidebar, "addressBar", OneOf;
    command_bar_placement: CommandBarPlace = CommandBarPlace::Field, "commandBarPlacement", OneOf;
    sidebar_fold: SidebarFold = SidebarFold::Icons, "sidebarFold", OneOf;
    compact_toolbar: bool = false, "compactToolbar", Flag;
    show_bookmarks: bool = true, "showBookmarks", Flag;
    bookmarks_bar: BookmarksBarWhen = BookmarksBarWhen::NewTab, "bookmarksBar", BookmarksBarCodec;
    /// The sidebar shows the Bookmarks bar folder under the pinned tabs.
    sidebar_bookmarks: bool = true, "sidebarBookmarks", Flag;
    sidebar_bookmarks_folded: bool = false, "sidebarBookmarksFolded", Flag;
    /// The sidebar's width in points.
    sidebar_width: f64 = SIDEBAR_WIDTH.2, "sidebarWidth", Amount(SIDEBAR_WIDTH.0, SIDEBAR_WIDTH.1);
    /// When to activate a tab. Chromium's separate ctrlTab preference chooses the order.
    ctrl_tab_mode: CtrlTabMode = CtrlTabMode::Preview, "ctrlTabMode", OneOf;
    ctrl_tab_layout: CtrlTabLayout = CtrlTabLayout::Grid, "ctrlTabLayout", OneOf;
    /// Chromium reads `MerlinShell.newTabPosition` itself.
    new_tab_position: NewTabPosition = NewTabPosition::End, "newTabPosition", OneOf;
    tab_tidy_hours: TabTidyHours = TabTidyHours::Off, "tabTidyHours", OneOf;
    shared_tabs: bool = false, "sharedTabs", Flag;
    adaptive_favorites: bool = true, "adaptiveFavorites", Flag;
    /// Links to other sites from a pinned tab open in a new one. Chromium
    /// reads `MerlinShell.pinnedTabsStay` itself.
    pinned_tabs_stay: bool = true, "pinnedTabsStay", Flag;
    peek_modifier: PeekModifier = PeekModifier::Off, "peekModifier", OneOf;
    undo_reopens_tab: bool = false, "undoReopensTab", Flag;
    group_link_tabs: bool = false, "groupLinkTabs", Flag;
    hide_toolbar_on_scroll: bool = false, "hideToolbarOnScroll", Flag;
    /// Where links from other apps that no rule is for open.
    external_links: LinkPlace = LinkPlace::Tab, "externalLinks", Place;
    /// Opens the field for a compact window over any app.
    compact_key: Option<HotKey> = None, "compactShortcut", Keys;
    /// Pages in a language the person doesn't read are offered a translation.
    offer_translation: bool = true, "offerTranslation", Flag;
    translation: TranslationRules = TranslationRules::default(), "translation", Translating;
    /// The link rules count for links on pages too. Chromium reads
    /// `MerlinShell.linkRulesInside` itself.
    link_rules_inside: bool = false, "linkRulesInside", Flag;
    bookmarks_bar_size: BarSize = BarSize::Default, "bookmarksBarSize", OneOf;
    borderless_mode: bool = false, "borderlessMode", Flag;
    /// Points between the page and the window's edges.
    page_frame: f64 = PAGE_FRAME.2, "pageFrame", Amount(PAGE_FRAME.0, PAGE_FRAME.1);
    page_frame_zero_in_full_screen: bool = false, "pageFrameZeroInFullScreen", Flag;
    page_frame_zero_when_tabs_hidden: bool = false, "pageFrameZeroWhenTabsHidden", Flag;
    selected_tab_glow: TabGlow = TabGlow::Soft, "selectedTabGlow", OneOf;
    /// The selected tab's highlight glides to the tab picked in the sidebar.
    selected_tab_glides: bool = true, "selectedTabGlides", Flag;
    page_scroll_bars: ScrollBars = ScrollBars::System, "pageScrollBars", OneOf;
    warn_before_quitting: bool = false, "warnBeforeQuitting", Flag;
    warn_before_closing_window: bool = true, "warnBeforeClosingWindow", Flag;
    search_preference: SearchPreference = SearchPreference::Website, "searchPreference", OneOf;
    open_page_return: OpenPageReturn = OpenPageReturn::Switch, "openPageReturn", OneOf;
    update_checks: bool = false, "updateChecks", Flag;
    update_channel: UpdateChannel = UpdateChannel::Auto, "updateChannel", OneOf;
}

/// Keys saved as JSON or otherwise kept apart from the simple ones.
pub mod keys {
    pub const PROTECTED_VIDEO_IN_WEBKIT: &str = "protectedVideoInWebKit";
    pub const SITE_ENGINES: &str = "siteEngines";
    pub const FAVOURITE_FOLDERS: &str = "favouriteFolders";
    pub const LINK_RULES: &str = "linkRules";
    pub const SPACES: &str = "spaces";
}

impl ShellPrefs {
    /// Every preference as saved; absent keys keep their defaults.
    pub fn load(store: &dyn PreferenceStore) -> Self {
        let mut prefs = Self::default();
        for key in SimpleKey::ALL {
            prefs.read_simple(*key, store.read(key.key()).as_deref());
        }
        prefs.protected_video_in_webkit = store.read(keys::PROTECTED_VIDEO_IN_WEBKIT).as_deref() != Some("off");
        prefs.site_engines = parse_site_engines(store.read(keys::SITE_ENGINES).as_deref());
        prefs.favourite_folders = parse_folders(store.read(keys::FAVOURITE_FOLDERS).as_deref());
        prefs.link_rules = parse_rules(store.read(keys::LINK_RULES).as_deref());
        let catalog = read_space_catalog(store.read(keys::SPACES).as_deref());
        prefs.spaces = catalog.spaces;
        prefs.closed_spaces = catalog.closed_spaces;
        prefs.spaces_loaded = true;
        prefs
    }

    /// Follows a change another window or Chromium made to a saved key.
    pub fn reread(&mut self, key: &str, raw: Option<&str>) {
        if let Some(simple) = SimpleKey::parse(key) {
            self.read_simple(simple, raw);
        } else if key == keys::FAVOURITE_FOLDERS {
            self.favourite_folders = parse_folders(raw);
        } else if key == keys::LINK_RULES {
            self.link_rules = parse_rules(raw);
        } else if key == keys::SPACES {
            let catalog = read_space_catalog(raw);
            self.spaces = catalog.spaces;
            self.closed_spaces = catalog.closed_spaces;
        }
    }

    /// Saves one simple preference as it is now.
    pub fn save_simple(&self, key: SimpleKey, store: &dyn PreferenceStore) {
        store.write(key.key(), self.encode_simple(key).as_deref());
    }

    /// The saved form of the site engines; none saves nothing.
    pub fn encode_site_engines(&self) -> Option<String> {
        (!self.site_engines.is_empty()).then(|| serde_json::to_string(&self.site_engines).unwrap_or_default())
    }

    /// The saved form of the favourite folders; none saves nothing.
    pub fn encode_favourite_folders(&self) -> Option<String> {
        (!self.favourite_folders.is_empty()).then(|| serde_json::to_string(&self.favourite_folders).unwrap_or_default())
    }

    /// The saved form of the spaces.
    pub fn encode_spaces(&self) -> String {
        write_space_catalog(&self.spaces, &self.closed_spaces)
    }
}

impl fmt::Display for SimpleKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Defaults(RefCell<HashMap<String, String>>);

    impl PreferenceStore for Defaults {
        fn read(&self, key: &str) -> Option<String> {
            self.0.borrow().get(key).cloned()
        }
        fn write(&self, key: &str, value: Option<&str>) {
            match value {
                Some(value) => self.0.borrow_mut().insert(key.into(), value.into()),
                None => self.0.borrow_mut().remove(key),
            };
        }
    }

    #[test]
    fn defaults_are_never_written() {
        let store = Defaults::default();
        let prefs = ShellPrefs::default();
        for key in SimpleKey::ALL {
            prefs.save_simple(*key, &store);
        }
        assert!(store.0.borrow().is_empty());
    }

    #[test]
    fn the_tint_amount_keeps_to_its_range_and_reaches_the_glass() {
        let store = Defaults::default();
        // Settings of an earlier version, which nothing reads any more.
        store.write("glassTransparency", Some("0.25"));
        store.write("glassBlur", Some("0.4"));
        store.write("glassTintWithTheme", Some("on"));
        let mut prefs = ShellPrefs::load(&store);
        for (raw, expected) in [("0.43", 0.43), ("-1", 0.0), ("1.5", 1.0), ("NaN", GLASS_TINT)] {
            prefs.reread("glassTintAmount", Some(raw));
            assert_eq!(crate::glass::glass_look(&prefs, true, None).tint, expected);
        }
    }

    #[test]
    fn favourite_rows_adapt_by_default_and_remember_a_fixed_grid() {
        let store = Defaults::default();
        let mut prefs = ShellPrefs::load(&store);
        assert!(prefs.adaptive_favorites);
        prefs.adaptive_favorites = false;
        prefs.save_simple(SimpleKey::adaptive_favorites, &store);
        assert_eq!(store.read("adaptiveFavorites").as_deref(), Some("off"));
        assert!(!ShellPrefs::load(&store).adaptive_favorites);
    }

    #[test]
    fn values_round_trip_under_the_react_shells_keys_and_encodings() {
        let store = Defaults::default();
        let prefs = ShellPrefs {
            warn_before_closing_window: false,
            sidebar_width: 240.0,
            glass_tint_amount: 0.25,
            tab_tidy_hours: TabTidyHours::Day,
            command_bar_placement: CommandBarPlace::Centred,
            ..ShellPrefs::default()
        };
        for key in SimpleKey::ALL {
            prefs.save_simple(*key, &store);
        }
        let saved = store.0.borrow().clone();
        assert_eq!(saved["warnBeforeClosingWindow"], "off");
        assert_eq!(saved["sidebarWidth"], "240");
        assert_eq!(saved["glassTintAmount"], "0.25");
        assert_eq!(saved["tabTidyHours"], "24");
        assert_eq!(saved["commandBarPlacement"], "centred");
        assert_eq!(saved.len(), 5);
        let read = ShellPrefs::load(&store);
        assert_eq!(read.sidebar_width, 240.0);
        assert_eq!(read.tab_tidy_hours, TabTidyHours::Day);
        assert!(!read.warn_before_closing_window);
        assert!(read.spaces_loaded);
    }

    #[test]
    fn control_tab_previews_by_default_and_remembers_immediate_switching() {
        let store = Defaults::default();
        let mut prefs = ShellPrefs::load(&store);
        assert_eq!(prefs.ctrl_tab_mode, CtrlTabMode::Preview);
        for (mode, raw) in [(CtrlTabMode::OnTabRelease, "tabRelease"), (CtrlTabMode::Immediate, "immediate")] {
            prefs.ctrl_tab_mode = mode;
            prefs.save_simple(SimpleKey::ctrl_tab_mode, &store);
            assert_eq!(store.read("ctrlTabMode").as_deref(), Some(raw));
            assert_eq!(ShellPrefs::load(&store).ctrl_tab_mode, mode);
        }
        prefs.reread("ctrlTabMode", Some("unknown"));
        assert_eq!(prefs.ctrl_tab_mode, CtrlTabMode::Preview);
        prefs.save_simple(SimpleKey::ctrl_tab_mode, &store);
        assert!(store.read("ctrlTabMode").is_none());
    }

    #[test]
    fn control_tab_shows_a_grid_unless_the_vertical_one_was_chosen() {
        let store = Defaults::default();
        let mut prefs = ShellPrefs::load(&store);
        assert_eq!(prefs.ctrl_tab_layout, CtrlTabLayout::Grid);
        prefs.ctrl_tab_layout = CtrlTabLayout::Vertical;
        prefs.save_simple(SimpleKey::ctrl_tab_layout, &store);
        assert_eq!(store.read("ctrlTabLayout").as_deref(), Some("vertical"));
        assert_eq!(ShellPrefs::load(&store).ctrl_tab_layout, CtrlTabLayout::Vertical);
    }

    #[test]
    fn new_tab_design_persists_independently_of_the_popup_and_defaults_to_echo() {
        let store = Defaults::default();
        store.write("newTabPopup", Some("on"));
        let mut prefs = ShellPrefs::load(&store);
        assert_eq!(prefs.new_tab_design, NewTabDesign::Echo);
        for (design, raw) in [
            (NewTabDesign::Keycap, Some("keycap")),
            (NewTabDesign::Merlin98, Some("merlin98")),
            (NewTabDesign::Signal, Some("signal")),
            (NewTabDesign::Echo, None),
        ] {
            prefs.new_tab_design = design;
            prefs.save_simple(SimpleKey::new_tab_design, &store);
            assert_eq!(store.read("newTabDesign").as_deref(), raw);
            let loaded = ShellPrefs::load(&store);
            assert_eq!(loaded.new_tab_design, design);
            assert!(loaded.new_tab_popup);
        }
        prefs.reread("newTabDesign", Some("merlin98"));
        assert_eq!(prefs.new_tab_design, NewTabDesign::Merlin98);
        prefs.reread("newTabDesign", Some("unknown"));
        assert_eq!(prefs.new_tab_design, NewTabDesign::Echo);
    }

    #[test]
    fn values_out_of_range_or_unknown_fall_back() {
        let store = Defaults::default();
        store.write("sidebarWidth", Some("9000"));
        store.write("pageFrame", Some("nonsense"));
        store.write("interfaceStyle", Some("chrome"));
        store.write("bookmarksBar", Some("on"));
        store.write("protectedVideoInWebKit", Some("off"));
        let read = ShellPrefs::load(&store);
        assert_eq!(read.sidebar_width, SIDEBAR_WIDTH.1);
        assert_eq!(read.page_frame, PAGE_FRAME.2);
        assert_eq!(read.interface_style, InterfaceStyle::Glass);
        assert_eq!(read.bookmarks_bar, BookmarksBarWhen::Always);
        assert!(!read.protected_video_in_webkit);
    }
}

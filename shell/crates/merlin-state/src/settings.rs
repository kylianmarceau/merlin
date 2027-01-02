//! Settings' sections, its Back and Forward, and its search
//! (`settings/navigation.ts`, `settings/searchIndex.ts`).

/// A section of Settings, in the sidebar's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    About,
    General,
    Privacy,
    Appearance,
    Workspaces,
    Blocking,
    Performance,
    Extensions,
    Keys,
    Config,
}

impl Section {
    pub const ALL: [Section; 10] = [
        Self::About,
        Self::General,
        Self::Privacy,
        Self::Appearance,
        Self::Workspaces,
        Self::Blocking,
        Self::Performance,
        Self::Extensions,
        Self::Keys,
        Self::Config,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::About => "about",
            Self::General => "general",
            Self::Privacy => "privacy",
            Self::Appearance => "appearance",
            Self::Workspaces => "workspaces",
            Self::Blocking => "blocking",
            Self::Performance => "performance",
            Self::Extensions => "extensions",
            Self::Keys => "keys",
            Self::Config => "config",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::About => "About",
            Self::General => "General",
            Self::Privacy => "Privacy",
            Self::Appearance => "Appearance",
            Self::Workspaces => "Spaces",
            Self::Blocking => "Blocking",
            Self::Performance => "Performance",
            Self::Extensions => "Extensions",
            Self::Keys => "Keys",
            Self::Config => "Config File",
        }
    }

    /// Whether a gap comes before it in the sidebar, starting a group.
    pub fn starts_group(self) -> bool {
        matches!(self, Self::General | Self::Appearance | Self::Blocking | Self::Config)
    }
}

/// One place in Settings' history: a section, or a search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub section: Section,
    pub query: String,
    /// The row a search result led to, lit a moment.
    pub highlight: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct History {
    pub pages: Vec<Page>,
    pub index: usize,
}

impl Default for History {
    fn default() -> Self {
        Self { pages: vec![Page { section: Section::Appearance, query: String::new(), highlight: None }], index: 0 }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Navigation {
    Open { section: Section, highlight: Option<String> },
    Search(String),
    Step(i32),
}

impl History {
    pub fn current(&self) -> &Page {
        &self.pages[self.index]
    }

    pub fn can_back(&self) -> bool {
        self.index > 0
    }

    pub fn can_forward(&self) -> bool {
        self.index + 1 < self.pages.len()
    }

    /// Where `action` leads. One search is one entry however much is
    /// typed; clearing it goes back to where it started; a new section
    /// drops what was ahead.
    pub fn navigate(&self, action: Navigation) -> History {
        let (pages, index) = (&self.pages, self.index);
        let current = &pages[index];
        match action {
            Navigation::Step(by) => {
                let next = (index as i64 + i64::from(by)).clamp(0, pages.len() as i64 - 1) as usize;
                History { pages: pages.clone(), index: next }
            }
            Navigation::Search(query) => {
                if query.is_empty() && !current.query.is_empty() {
                    return History { pages: pages[..index].to_vec(), index: index.saturating_sub(1) };
                }
                if !current.query.is_empty() {
                    let mut pages = pages[..index].to_vec();
                    pages.push(Page { query, ..current.clone() });
                    return History { pages, index };
                }
                if query.is_empty() {
                    return self.clone();
                }
                let mut pages = pages[..=index].to_vec();
                pages.push(Page { section: current.section, query, highlight: None });
                History { pages, index: index + 1 }
            }
            Navigation::Open { section, highlight } => {
                if current.query.is_empty() && current.section == section && current.highlight == highlight {
                    return self.clone();
                }
                let mut pages = pages[..=index].to_vec();
                pages.push(Page { section, query: String::new(), highlight });
                History { pages, index: index + 1 }
            }
        }
    }
}

/// When a setting is hidden, reveal the control that makes it available.
/// Search remains useful without changing a preference on the user's behalf.
pub fn appearance_target<'a>(title: &'a str, prefs: &crate::ShellPrefs, top: bool, liquid: bool) -> &'a str {
    use crate::prefs::{InterfaceStyle, ToolbarColor};
    match title {
        "Interface style" | "Tint glass with the space colour" | "Tint amount" if !liquid => "Appearance",
        "Tint glass with the space colour" | "Tint amount" if prefs.interface_style != InterfaceStyle::Glass => "Interface style",
        "Tint amount" if !prefs.glass_tint_with_theme => "Tint glass with the space colour",
        "Tint the window with the site colour"
            if matches!(prefs.toolbar_color, ToolbarColor::White | ToolbarColor::Workspace) =>
        {
            "Site colour"
        }
        "Bookmarks bar" | "Bookmarks in the sidebar" if !prefs.show_bookmarks => "Show bookmarks",
        "Bookmarks in the sidebar" | "Sidebar width" if top => "Tab position",
        "Frame around the page" if prefs.borderless_mode => "Borderless mode",
        _ => title,
    }
}

/// A setting Settings' search can find: its row's title, its section and
/// other words people use for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub section: Section,
    pub title: &'static str,
    pub words: &'static str,
}

const fn hit(section: Section, title: &'static str, words: &'static str) -> Hit {
    Hit { section, title, words }
}

use Section::{Appearance as A, Blocking as B, General as G, Keys as K, Performance as P, Privacy as V};

pub const INDEX: &[Hit] = &[
    hit(A, "Colour scheme", "appearance theme auto system dark light mode color colour scheme"),
    hit(
        A,
        "Space colour",
        "window tint accent gradient customise sidebar neutral pink red orange yellow green blue purple plum grey",
    ),
    hit(A, "Reduce motion", "animation accessibility"),
    hit(A, "Interface style", "glass classic liquid frosted transparency blur"),
    hit(A, "Tint glass with the space colour", ""),
    hit(A, "Tint amount", ""),
    hit(A, "New Tab design", "page start theme style echo keycap merlin 98 signal"),
    hit(A, "Open new tabs as a pop-up", "new tab popup"),
    hit(A, "Quiet New Tab", "motion animations"),
    hit(A, "Address Bar", "url omnibox toolbar sidebar"),
    hit(A, "Hiding the Sidebar", "fold icons collapse narrow rail command s"),
    hit(A, "⌘L opens the command bar", "command l centre location"),
    hit(A, "Compact toolbar", ""),
    hit(A, "Tab position", "sidebar top vertical horizontal layout"),
    hit(A, "Site colour", "theme color toolbar tint"),
    hit(A, "Tint the window with the site colour", ""),
    hit(A, "New tabs open", "position top end"),
    hit(A, "Favorite tiles adapt to the sidebar", ""),
    hit(A, "Hide toolbar while scrolling", ""),
    hit(A, "Sidebar width", ""),
    hit(A, "Default page zoom", "zoom size scale"),
    hit(A, "Show bookmarks", "favourites star"),
    hit(A, "Bookmarks bar", ""),
    hit(A, "Bookmarks in the sidebar", ""),
    hit(A, "Borderless mode", "frame edge"),
    hit(A, "Frame around the page", "border padding inset"),
    hit(A, "Zero in full screen", ""),
    hit(A, "Zero in full screen when tabs are hidden", ""),
    hit(A, "Glow around the selected tab", "shadow"),
    hit(A, "Glide to the tab you pick", "highlight animation motion slide selected"),
    hit(A, "Scroll bars", "scrollbars thin overlay"),
    hit(A, "App Icon", "dock"),
    hit(G, "Open Merlin at login", "startup"),
    hit(G, "Warn before quitting", "command q"),
    hit(G, "Warn before closing a window with multiple tabs", ""),
    hit(G, "Automatic Picture in Picture", "auto pip float videos switch tabs window"),
    hit(G, "Windows and tabs", "restore session reopen quit"),
    hit(G, "Control-Tab order", "ctrl tab ctrl-tab recent first switches"),
    hit(G, "Control-Tab timing", "ctrl tab ctrl-tab switcher preview on release immediately press hold"),
    hit(G, "Control-Tab layout", "ctrl tab ctrl-tab switcher preview grid cards vertical list rows"),
    hit(G, "Tidy inactive tabs", ""),
    hit(G, "Share normal tabs across windows", ""),
    hit(G, "Keep pinned tabs on their site", "links other sites new tab stay in place"),
    hit(G, "Peek at a link with", ""),
    hit(G, "⌘Z reopens closed tabs outside text fields", ""),
    hit(G, "⌘-click groups related tabs", ""),
    hit(G, "Where links from other apps open", "link rules open in space app site slack mail compact window default"),
    hit(G, "Open a compact window from any app", "shortcut global hot key quick search small little"),
    hit(G, "Offer to translate pages", "translation foreign language german french spanish"),
    hit(G, "Translate pages into", "translation language"),
    hit(G, "Languages on this Mac", "translation downloaded models remove space"),
    hit(G, "Try a link", "link rules test"),
    hit(G, "Use these rules inside Merlin too", "link rules pages"),
    hit(G, "When input looks like a website", "command bar search"),
    hit(G, "When a page is already open", "return enter switch to tab open again duplicate"),
    hit(G, "Search engine", "google duckduckgo kagi default"),
    hit(G, "Downloads folder", "save location"),
    hit(G, "Ask where to save each file", "download"),
    hit(G, "Check for updates automatically", "update"),
    hit(G, "Update channel", "beta stable"),
    hit(G, "Import from another browser", "chrome safari firefox"),
    hit(G, "Bring your spaces from Arc", "import sidebar folders"),
    hit(G, "Export bookmarks", "html"),
    hit(G, "Open protected video sites in WebKit", "netflix drm safari"),
    hit(G, "Sites you moved", ""),
    hit(G, "Allow command-line access", "merlin command line cli browserctl socket"),
    hit(V, "Offer to save passwords", "passwords keychain"),
    hit(V, "Clear browsing data", "history cookies cache delete"),
    hit(B, "Block ads and trackers", "ad blocker adblock"),
    hit(B, "Hidden by you", "hide element page put back zap"),
    hit(B, "Your rules", "custom filters ublock own block rules"),
    hit(B, "Filter lists", "add a list address subscribe easylist ublock brave"),
    hit(B, "Update filter lists automatically", "easylist"),
    hit(P, "Memory Saver", "sleep tabs discard"),
    hit(V, "Phishing and malware warnings", "safe browsing security reputation"),
    hit(P, "Sleeping tabs", "count refresh memory"),
    hit(P, "Energy Saver", "battery"),
    hit(K, "Modal browsing", "vim keyboard keys bindings"),
];

/// The settings that match every word typed, best first: title matches
/// before ones found only in the other words.
pub fn search(query: &str) -> Vec<Hit> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(usize, usize, Hit)> = INDEX
        .iter()
        .enumerate()
        .filter_map(|(order, hit)| {
            let title = hit.title.to_lowercase();
            let all = format!("{title} {} {}", hit.words, hit.section.id());
            if !words.iter().all(|w| all.contains(w)) {
                return None;
            }
            let in_title = words.iter().filter(|w| title.contains(*w)).count();
            Some((in_title * 2 + usize::from(title.starts_with(words[0])), order, *hit))
        })
        .collect();
    // Best first; equal scores keep the index's order.
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, hit)| hit).collect()
}

/// The heading over search results.
pub fn results_title(count: usize) -> String {
    match count {
        0 => "No results".to_owned(),
        1 => "1 matching setting".to_owned(),
        n => format!("{n} matching settings"),
    }
}

/// Ad blocking's filter lists: id, name and what each blocks.
pub const FILTER_LISTS: [(&str, &str, &str); 4] = [
    ("easylist", "EasyList", "Advertising requests and page elements."),
    ("easyprivacy", "EasyPrivacy", "Tracking requests."),
    ("ublock", "uBlock compatibility", "Scriptlets, quick fixes and site recovery rules."),
    ("brave", "Brave compatibility", "Vetted site-specific fixes."),
];

/// The groups with `id` turned on or off, in their order.
pub fn with_list(groups: &[String], id: &str, on: bool) -> Vec<String> {
    let mut next: Vec<String> = groups.iter().filter(|g| g.as_str() != id).cloned().collect();
    if on {
        next.push(id.to_owned());
    }
    next
}

/// A home folder written as ~.
pub fn tilde(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("/Users/") {
        let end = rest.find('/').unwrap_or(rest.len());
        if end > 0 {
            return format!("~{}", &rest[end..]);
        }
    }
    path.to_owned()
}

/// "macOS" for what Chromium calls the system.
pub fn os_name(os: &str) -> String {
    if os == "Mac OS X" { "macOS".to_owned() } else { os.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_reveals_the_parent_of_a_hidden_setting() {
        use crate::prefs::{InterfaceStyle, ToolbarColor};
        let mut prefs = crate::ShellPrefs {
            interface_style: InterfaceStyle::Classic,
            toolbar_color: ToolbarColor::Workspace,
            show_bookmarks: false,
            glass_tint_with_theme: false,
            borderless_mode: true,
            ..Default::default()
        };
        let sidebar = "Bookmarks in the sidebar";
        assert_eq!(appearance_target(sidebar, &prefs, true, true), "Show bookmarks");
        prefs.show_bookmarks = true;
        assert_eq!(appearance_target(sidebar, &prefs, true, true), "Tab position");
        assert_eq!(appearance_target(sidebar, &prefs, false, true), sidebar);
        assert_eq!(appearance_target("Frame around the page", &prefs, false, true), "Borderless mode");
        assert_eq!(appearance_target("Tint the window with the site colour", &prefs, false, true), "Site colour");
        assert_eq!(appearance_target("Tint amount", &prefs, false, true), "Interface style");
        assert_eq!(appearance_target("Interface style", &prefs, false, false), "Appearance");
        prefs.interface_style = InterfaceStyle::Glass;
        assert_eq!(appearance_target("Tint amount", &prefs, false, false), "Appearance");
        assert_eq!(appearance_target("Tint amount", &prefs, false, true), "Tint glass with the space colour");
        prefs.glass_tint_with_theme = true;
        assert_eq!(appearance_target("Tint amount", &prefs, false, true), "Tint amount");
    }

    fn search_for(history: &History, query: &str) -> History {
        history.navigate(Navigation::Search(query.to_owned()))
    }

    #[test]
    fn typing_one_search_creates_one_history_entry_and_back_from_a_result_restores_the_query() {
        let start = History::default();
        let typing = search_for(&start, "t");
        let results = search_for(&typing, "tabs");
        assert_eq!(results.pages.len(), 2);
        let found = results.navigate(Navigation::Open { section: Section::General, highlight: Some("Windows and tabs".into()) });
        let back = found.navigate(Navigation::Step(-1));
        assert_eq!(back.current().query, "tabs");
        assert_eq!(back.navigate(Navigation::Step(1)), found);
        assert_eq!(search_for(&back, ""), start);
    }

    #[test]
    fn choosing_another_section_after_going_back_discards_the_forward_history() {
        let general = History::default().navigate(Navigation::Open { section: Section::General, highlight: None });
        let back = general.navigate(Navigation::Step(-1));
        let privacy = back.navigate(Navigation::Open { section: Section::Privacy, highlight: None });
        assert_eq!(privacy.pages.iter().map(|p| p.section).collect::<Vec<_>>(), [Section::Appearance, Section::Privacy]);
        assert_eq!(privacy.navigate(Navigation::Step(1)), privacy);
        assert_eq!(privacy.navigate(Navigation::Open { section: Section::Privacy, highlight: None }), privacy);
    }

    #[test]
    fn search_matches_every_word_titles_first() {
        assert!(search("").is_empty());
        assert_eq!(search("tab pos")[0].title, "Tab position");
        assert_eq!(search("dark")[0].title, "Colour scheme");
        assert_eq!(search("glass blur")[0].title, "Interface style");
        assert_eq!(search("ctrl-tab recent")[0].title, "Control-Tab order");
        for query in ["ctrl tab preview", "tab switcher", "control-tab release", "immediately"] {
            let hit = search(query)[0];
            assert_eq!(hit.section, Section::General);
            assert_eq!(hit.title, "Control-Tab timing");
        }
        assert_eq!(search("ctrl-tab vertical")[0].title, "Control-Tab layout");
        for query in ["new tab page", "Echo", "Keycap", "Merlin 98", "Signal"] {
            let hit = search(query)[0];
            assert_eq!(hit.section, Section::Appearance);
            assert_eq!(hit.title, "New Tab design");
        }
        assert!(search("vertical").iter().any(|h| h.title == "Tab position"));
        assert!(search("zzz").is_empty());
        assert_eq!(results_title(1), "1 matching setting");
    }

    #[test]
    fn filter_lists_and_paths() {
        assert_eq!(with_list(&["easylist".into()], "brave", true), ["easylist", "brave"]);
        assert_eq!(with_list(&["easylist".into(), "brave".into()], "easylist", false), ["brave"]);
        assert_eq!(tilde("/Users/someone/Downloads"), "~/Downloads");
        assert_eq!(tilde("/Users/someone"), "~");
        assert_eq!(tilde("/Volumes/Disk"), "/Volumes/Disk");
        assert_eq!(os_name("Mac OS X"), "macOS");
    }
}

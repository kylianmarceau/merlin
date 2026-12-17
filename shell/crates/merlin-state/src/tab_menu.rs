//! A tab's right-click menu (`tabMenu` in `state/actions.ts`): the items
//! for what the tab is and where it sits, and what a chosen item does.

use std::sync::Arc;

use merlin_protocol::vocabulary::GroupColor;
use merlin_protocol::{Tab, TabEngine, TabGroup};

use crate::engines::can_use_webkit;
use crate::pinned::{PinnedHome, away_from_home};
use crate::splits::tab_units;
use crate::webkit_model::can_sleep_tab;

/// One entry of a menu, before the shell draws it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Action { id: String, title: String, symbol: Option<String>, enabled: bool, checked: bool, destructive: bool },
    Submenu { title: String, symbol: Option<String>, enabled: bool, children: Vec<Entry> },
    Separator,
}

impl Entry {
    pub(crate) fn action(id: impl Into<String>, title: impl Into<String>, symbol: &str) -> Self {
        Self::plain(id, title).symbol(symbol)
    }

    /// A submenu of `children`.
    pub(crate) fn submenu(title: impl Into<String>, symbol: Option<&str>, children: Vec<Entry>) -> Self {
        Self::Submenu { title: title.into(), symbol: symbol.map(str::to_owned), enabled: true, children }
    }

    /// An item with no symbol.
    pub(crate) fn plain(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self::Action { id: id.into(), title: title.into(), symbol: None, enabled: true, checked: false, destructive: false }
    }

    pub(crate) fn symbol(self, symbol: &str) -> Self {
        match self {
            Self::Action { id, title, enabled, checked, destructive, .. } => {
                Self::Action { id, title, symbol: Some(symbol.to_owned()), enabled, checked, destructive }
            }
            other => other,
        }
    }

    pub(crate) fn destructive(self) -> Self {
        match self {
            Self::Action { id, title, symbol, enabled, checked, .. } => {
                Self::Action { id, title, symbol, enabled, checked, destructive: true }
            }
            other => other,
        }
    }

    pub(crate) fn enabled(self, on: bool) -> Self {
        match self {
            Self::Action { id, title, symbol, checked, destructive, .. } => {
                Self::Action { id, title, symbol, enabled: on, checked, destructive }
            }
            Self::Submenu { title, symbol, children, .. } => Self::Submenu { title, symbol, enabled: on, children },
            Self::Separator => Self::Separator,
        }
    }

    pub(crate) fn checked(self, on: bool) -> Self {
        match self {
            Self::Action { id, title, symbol, enabled, destructive, .. } => {
                Self::Action { id, title, symbol, enabled, checked: on, destructive }
            }
            other => other,
        }
    }
}

/// The symbols a tab can show in place of its page's icon (Change Icon),
/// with their names in the menu.
pub const TAB_SYMBOLS: [(&str, &str); 21] = [
    ("star", "Star"),
    ("heart", "Heart"),
    ("bolt", "Bolt"),
    ("flag", "Flag"),
    ("bookmark", "Bookmark"),
    ("book", "Book"),
    ("briefcase", "Briefcase"),
    ("cart", "Cart"),
    ("envelope", "Envelope"),
    ("bubble.left", "Chat"),
    ("calendar", "Calendar"),
    ("chart.bar", "Chart"),
    ("newspaper", "News"),
    ("film", "Film"),
    ("music.note", "Music"),
    ("gamecontroller", "Game"),
    ("house", "House"),
    ("graduationcap", "School"),
    ("paintpalette", "Palette"),
    ("leaf", "Leaf"),
    ("airplane", "Travel"),
];

/// A space the tab could move to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceChoice {
    pub id: String,
    pub name: String,
    /// Its icon, when it is one menus can show.
    pub symbol: Option<String>,
}

/// What the menu needs to know about the window.
#[derive(Clone, Debug, Default)]
pub struct TabMenuFacts<'a> {
    pub tabs: &'a [Arc<Tab>],
    pub active_id: Option<&'a str>,
    pub groups: &'a [TabGroup],
    /// The page a pinned tab was pinned on.
    pub home: Option<&'a PinnedHome>,
    /// The tab is a favourite inside a folder.
    pub in_folder: bool,
    /// The symbol and name the person gave the tab.
    pub look_symbol: Option<&'a str>,
    pub look_named: bool,
    /// The window has spaces, and these are the others.
    pub spaces: bool,
    pub other_spaces: &'a [SpaceChoice],
}

/// What a chosen item does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabChoice {
    Pin(bool),
    LeaveFolder,
    Rename,
    UsePageTitle,
    Duplicate(String),
    Bookmark,
    BackToPinnedPage,
    Reload,
    Sleep,
    KeepAwake(bool),
    Mute(bool),
    CopyLink,
    CloseBelow(Vec<String>),
    /// Open the site in WebKit (true) or back in Chromium (false).
    OpenInWebKit(bool),
    Split,
    Unsplit,
    NewWindow,
    NewGroup,
    Ungroup,
    /// Move before this tab; `None` moves it to the end.
    MoveBefore(Option<String>),
    Close,
    CloseOthers(Vec<String>),
    Group(String),
    Space(String),
    /// An empty symbol goes back to the site's icon.
    Icon(String),
}

fn is_page(url: &str) -> bool {
    !url.is_empty() && !["about:", "chrome:", "merlin:"].iter().any(|scheme| url.starts_with(scheme))
}

struct Places {
    previous: Option<Arc<Tab>>,
    next: Option<Arc<Tab>>,
    after_next: Option<Arc<Tab>>,
    others: Vec<String>,
    below: Vec<String>,
}

fn places(tabs: &[Arc<Tab>], tab: &Tab) -> Places {
    // A split view's tabs move as one, so Move Up and Down step over whole splits.
    let units = tab_units(tabs);
    let unit = units.iter().position(|u| u.iter().any(|t| t.id == tab.id)).unwrap_or(0);
    let first = |i: Option<usize>| i.and_then(|i| units.get(i)).and_then(|u| u.first().cloned());
    let index = tabs.iter().position(|t| t.id == tab.id).unwrap_or(0);
    Places {
        previous: first(unit.checked_sub(1)),
        next: first(Some(unit + 1)),
        after_next: first(Some(unit + 2)),
        others: tabs.iter().filter(|t| t.id != tab.id && !t.pinned).map(|t| t.id.clone()).collect(),
        below: tabs[index + 1..].iter().filter(|t| !t.pinned).map(|t| t.id.clone()).collect(),
    }
}

/// The menu for `tab_id`, or `None` when the window has no such tab.
pub fn tab_menu(facts: &TabMenuFacts<'_>, tab_id: &str) -> Option<Vec<Entry>> {
    let tab = facts.tabs.iter().find(|t| t.id == tab_id)?;
    let places = places(facts.tabs, tab);
    let shown_together =
        tab.split.is_some() && facts.tabs.iter().any(|t| Some(t.id.as_str()) == facts.active_id && t.split == tab.split);
    let page = is_page(&tab.url);
    let muted = tab.muted == Some(true);
    let groups: Vec<&TabGroup> = facts.groups.iter().filter(|g| Some(&g.id) != tab.group.as_ref()).collect();
    let mut items =
        vec![if tab.pinned { Entry::action("pin", "Unpin Tab", "pin.slash") } else { Entry::action("pin", "Pin Tab", "pin") }];
    if facts.in_folder {
        items.push(Entry::action("unfold", "Remove from Folder", "folder.badge.minus"));
    }
    if tab.pinned && facts.home.is_some_and(|home| away_from_home(tab, Some(home))) {
        items.push(Entry::action("home", "Back to Pinned Page", "arrow.uturn.backward"));
    }
    items.push(Entry::action("duplicate", "Duplicate Tab", "doc.on.doc").enabled(!tab.url.is_empty()));
    items.push(Entry::action("reload", "Reload Tab", "arrow.clockwise"));
    if let Some(awake) = tab.keep_awake
        && tab.shared_from.is_none()
    {
        let sleep = Entry::plain("sleep", "Sleep This Tab");
        let keep = Entry::plain("awake", "Keep Tab Awake");
        items.push(sleep.enabled(can_sleep_tab(tab, facts.active_id)));
        items.push(keep.checked(awake).enabled(tab.discarded != Some(true)));
    }
    if tab.audible || muted {
        items.push(if muted {
            Entry::action("mute", "Unmute Tab", "speaker.wave.2")
        } else {
            Entry::action("mute", "Mute Tab", "speaker.slash")
        });
    }
    items.push(Entry::Separator);
    items.push(Entry::action("rename", "Rename Tab…", "pencil"));
    let mut icons: Vec<Entry> = TAB_SYMBOLS
        .iter()
        .map(|(name, title)| Entry::action(format!("icon:{name}"), *title, name).checked(facts.look_symbol == Some(name)))
        .collect();
    icons.push(Entry::Separator);
    icons.push(Entry::action("icon:", "Use the Site’s Icon", "globe").enabled(facts.look_symbol.is_some()));
    items.push(Entry::Submenu {
        title: "Change Icon".into(),
        symbol: Some("face.smiling".into()),
        enabled: true,
        children: icons,
    });
    if facts.look_named {
        items.push(Entry::action("unname", "Use the Page’s Title", "arrow.counterclockwise"));
    }
    items.push(Entry::Separator);
    items.push(
        if tab.bookmarked == Some(true) {
            Entry::action("bookmark", "Remove Bookmark", "bookmark.fill")
        } else {
            Entry::action("bookmark", "Add to Bookmarks Bar", "bookmark")
        }
        .enabled(page),
    );
    items.push(Entry::action("copy", "Copy Link", "link").enabled(page));
    // Sites Chromium can't play open in WebKit; either can show any site.
    if can_use_webkit(&tab.url) {
        items.push(if tab.engine == Some(TabEngine::Webkit) {
            Entry::action("chromium", "Open Site in Chromium", "globe")
        } else {
            Entry::action("webkit", "Open Site in WebKit", "safari")
        });
    }
    items.push(Entry::Separator);
    items.push(if tab.split.is_some() {
        Entry::action("unsplit", "Separate Split View", "rectangle.portrait.and.arrow.right")
    } else {
        Entry::action("split", "Open in Split View", "rectangle.split.2x1")
            .enabled(Some(tab.id.as_str()) != facts.active_id && !shown_together)
    });
    items.push(Entry::action("window", "Move to New Window", "arrow.up.forward.app").enabled(facts.tabs.len() > 1));
    // Favourites show in every space.
    if facts.spaces && !tab.pinned && !facts.other_spaces.is_empty() {
        let children = facts
            .other_spaces
            .iter()
            .map(|s| {
                let item = Entry::plain(format!("space:{}", s.id), s.name.clone());
                match &s.symbol {
                    Some(symbol) => item.symbol(symbol),
                    None => item,
                }
            })
            .collect();
        items.push(Entry::Submenu {
            title: "Move to Space".into(),
            symbol: Some("square.stack".into()),
            enabled: true,
            children,
        });
    }
    items.push(Entry::Separator);
    // Chromium keeps pinned tabs out of groups.
    items.push(Entry::action("group-new", "Add to New Group…", "rectangle.stack.badge.plus").enabled(!tab.pinned));
    if !groups.is_empty() {
        let children =
            groups.iter().map(|g| Entry::plain(format!("group:{}", g.id), crate::tab_groups::group_title(g))).collect();
        items.push(Entry::Submenu {
            title: "Add to Group".into(),
            symbol: Some("rectangle.stack".into()),
            enabled: !tab.pinned,
            children,
        });
    }
    if tab.group.is_some() {
        items.push(Entry::action("ungroup", "Remove from Group", "rectangle.stack.badge.minus"));
    }
    items.push(Entry::Separator);
    let same_kind = |other: &Option<Arc<Tab>>| other.as_ref().is_some_and(|o| o.pinned == tab.pinned);
    items.push(Entry::action("up", "Move Up", "arrow.up").enabled(same_kind(&places.previous)));
    items.push(Entry::action("down", "Move Down", "arrow.down").enabled(same_kind(&places.next)));
    items.push(Entry::Separator);
    items.push(Entry::action("close", "Close Tab", "xmark"));
    items.push(Entry::action("others", "Close Other Tabs", "xmark.square").enabled(!places.others.is_empty()));
    items.push(Entry::action("below", "Close Tabs Below", "arrow.down.to.line").enabled(!places.below.is_empty()));
    Some(items)
}

/// What choosing `id` from `tab_id`'s menu does.
pub fn tab_choice(facts: &TabMenuFacts<'_>, tab_id: &str, id: &str) -> Option<TabChoice> {
    let tab = facts.tabs.iter().find(|t| t.id == tab_id)?;
    let places = places(facts.tabs, tab);
    Some(match id {
        "pin" => TabChoice::Pin(!tab.pinned),
        "unfold" => TabChoice::LeaveFolder,
        "rename" => TabChoice::Rename,
        "unname" => TabChoice::UsePageTitle,
        "duplicate" => TabChoice::Duplicate(tab.url.clone()),
        "bookmark" => TabChoice::Bookmark,
        "home" => TabChoice::BackToPinnedPage,
        "reload" => TabChoice::Reload,
        "sleep" => TabChoice::Sleep,
        "awake" => TabChoice::KeepAwake(tab.keep_awake != Some(true)),
        "mute" => TabChoice::Mute(tab.muted != Some(true)),
        "copy" => TabChoice::CopyLink,
        "below" => TabChoice::CloseBelow(places.below),
        "webkit" => TabChoice::OpenInWebKit(true),
        "chromium" => TabChoice::OpenInWebKit(false),
        "split" => TabChoice::Split,
        "unsplit" => TabChoice::Unsplit,
        "window" => TabChoice::NewWindow,
        "group-new" => TabChoice::NewGroup,
        "ungroup" => TabChoice::Ungroup,
        "up" => TabChoice::MoveBefore(Some(places.previous?.id.clone())),
        "down" => TabChoice::MoveBefore(places.after_next.map(|t| t.id.clone())),
        "close" => TabChoice::Close,
        "others" => TabChoice::CloseOthers(places.others),
        _ => {
            if let Some(group) = id.strip_prefix("group:") {
                TabChoice::Group(group.to_owned())
            } else if let Some(space) = id.strip_prefix("space:") {
                TabChoice::Space(space.to_owned())
            } else {
                TabChoice::Icon(id.strip_prefix("icon:")?.to_owned())
            }
        }
    })
}

/// What a group's menu item does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupChoice {
    Rename,
    Colour(GroupColor),
    Collapse(bool),
    Ungroup,
    Close,
}

/// A colour's name in the menu.
pub fn colour_title(color: GroupColor) -> String {
    let name = color.as_str();
    name[..1].to_uppercase() + &name[1..]
}

/// A tab group's right-click menu (`groupMenu`). A group holding every tab
/// in the window can't fold away, which would leave nothing to show.
pub fn group_menu(tabs: &[Arc<Tab>], group: &TabGroup) -> Vec<Entry> {
    let holds_every_tab = tabs.iter().all(|t| t.group.as_ref() == Some(&group.id));
    let colours = GroupColor::ALL
        .iter()
        .map(|c| Entry::plain(format!("tint:{}", c.as_str()), colour_title(*c)).checked(group.color == *c))
        .collect();
    vec![
        Entry::plain("rename", "Rename Group…"),
        Entry::Submenu { title: "Colour".into(), symbol: None, enabled: true, children: colours },
        Entry::plain("collapse", if group.collapsed { "Expand Group" } else { "Collapse Group" })
            .enabled(group.collapsed || !holds_every_tab),
        Entry::Separator,
        Entry::plain("ungroup", "Ungroup"),
        Entry::plain("close", "Close Group").destructive(),
    ]
}

/// What choosing `id` from a group's menu does.
pub fn group_choice(group: &TabGroup, id: &str) -> Option<GroupChoice> {
    Some(match id {
        "rename" => GroupChoice::Rename,
        "collapse" => GroupChoice::Collapse(!group.collapsed),
        "ungroup" => GroupChoice::Ungroup,
        "close" => GroupChoice::Close,
        _ => {
            let name = id.strip_prefix("tint:")?;
            GroupChoice::Colour(*GroupColor::ALL.iter().find(|c| c.as_str() == name)?)
        }
    })
}

/// A favourite folder tile's own menu (`folderMenu`): rename it, or put
/// its favourites back as tiles of their own.
pub fn folder_menu() -> Vec<Entry> {
    vec![Entry::action("rename", "Rename Folder…", "pencil"), Entry::action("ungroup", "Ungroup Folder", "folder.badge.minus")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(id: &str, url: &str) -> Arc<Tab> {
        Arc::new(Tab { id: id.into(), url: url.into(), ..Default::default() })
    }

    fn ids(items: &[Entry]) -> Vec<String> {
        items
            .iter()
            .map(|e| match e {
                Entry::Action { id, enabled, .. } => format!("{id}{}", if *enabled { "" } else { "-" }),
                Entry::Submenu { title, .. } => format!("[{title}]"),
                Entry::Separator => "|".into(),
            })
            .collect()
    }

    #[test]
    fn a_plain_tab_has_the_usual_items() {
        let tabs = [tab("1", "https://a.test/"), tab("2", "https://b.test/"), tab("3", "https://c.test/")];
        let facts = TabMenuFacts { tabs: &tabs, active_id: Some("1"), ..Default::default() };
        let items = tab_menu(&facts, "2").expect("a menu");
        assert_eq!(
            ids(&items).join(" "),
            "pin duplicate reload | rename [Change Icon] | bookmark copy webkit | split window | group-new | up down | close others below"
        );
        assert_eq!(tab_menu(&facts, "9"), None);
    }

    #[test]
    fn the_first_and_last_tabs_cannot_move_past_the_ends() {
        let tabs = [tab("1", "about:blank"), tab("2", "https://b.test/")];
        let facts = TabMenuFacts { tabs: &tabs, active_id: Some("1"), ..Default::default() };
        let first = ids(&tab_menu(&facts, "1").expect("a menu")).join(" ");
        assert!(first.contains("up-") && first.contains(" down ") && first.contains("bookmark-") && first.contains("split-"));
        assert!(ids(&tab_menu(&facts, "2").expect("a menu")).join(" ").contains("below-"));
        assert_eq!(tab_choice(&facts, "1", "down"), Some(TabChoice::MoveBefore(None)));
        assert_eq!(tab_choice(&facts, "2", "up"), Some(TabChoice::MoveBefore(Some("1".into()))));
        assert_eq!(tab_choice(&facts, "1", "up"), None);
    }

    #[test]
    fn choices_name_what_they_act_on() {
        let pinned = Arc::new(Tab { id: "p".into(), url: "https://p.test/".into(), pinned: true, ..Default::default() });
        let tabs = [pinned, tab("1", "https://a.test/"), tab("2", "https://b.test/")];
        let facts = TabMenuFacts { tabs: &tabs, active_id: Some("1"), ..Default::default() };
        assert_eq!(tab_choice(&facts, "1", "others"), Some(TabChoice::CloseOthers(vec!["2".into()])));
        assert_eq!(tab_choice(&facts, "p", "below"), Some(TabChoice::CloseBelow(vec!["1".into(), "2".into()])));
        assert_eq!(tab_choice(&facts, "p", "pin"), Some(TabChoice::Pin(false)));
        assert_eq!(tab_choice(&facts, "1", "icon:star"), Some(TabChoice::Icon("star".into())));
        assert_eq!(tab_choice(&facts, "1", "icon:"), Some(TabChoice::Icon(String::new())));
        assert_eq!(tab_choice(&facts, "1", "group:g"), Some(TabChoice::Group("g".into())));
        assert_eq!(tab_choice(&facts, "1", "nonsense"), None);
    }

    #[test]
    fn sound_sleep_and_groups_show_when_they_apply() {
        let noisy = Arc::new(Tab {
            id: "1".into(),
            url: "https://a.test/".into(),
            audible: true,
            keep_awake: Some(false),
            group: Some("g".into()),
            ..Default::default()
        });
        let tabs = [noisy, tab("2", "https://b.test/")];
        let groups = [
            TabGroup { id: "g".into(), title: "Mine".into(), color: GroupColor::Blue, collapsed: false },
            TabGroup { id: "h".into(), title: String::new(), color: GroupColor::Blue, collapsed: false },
        ];
        let facts = TabMenuFacts { tabs: &tabs, active_id: Some("2"), groups: &groups, ..Default::default() };
        let items = ids(&tab_menu(&facts, "1").expect("a menu")).join(" ");
        assert!(items.contains("sleep- awake mute"), "a playing tab cannot sleep: {items}");
        assert!(items.contains("[Add to Group] ungroup"), "{items}");
    }
    #[test]
    fn a_group_menu_offers_its_colours_and_folds_unless_it_holds_every_tab() {
        let tabs = [
            Arc::new(Tab { id: "1".into(), group: Some("g".into()), ..Default::default() }),
            Arc::new(Tab { id: "2".into(), ..Default::default() }),
        ];
        let group = TabGroup { id: "g".into(), title: String::new(), color: GroupColor::Cyan, collapsed: false };
        let items = group_menu(&tabs, &group);
        assert_eq!(ids(&items).join(" "), "rename [Colour] collapse | ungroup close");
        let Entry::Submenu { children, .. } = &items[1] else { panic!("the colours") };
        assert!(
            children
                .iter()
                .any(|c| matches!(c, Entry::Action { id, checked: true, title, .. } if id == "tint:cyan" && title == "Cyan"))
        );
        assert!(ids(&group_menu(&tabs[..1], &group)).contains(&"collapse-".to_owned()));
        assert_eq!(group_choice(&group, "tint:orange"), Some(GroupChoice::Colour(GroupColor::Orange)));
        assert_eq!(group_choice(&group, "collapse"), Some(GroupChoice::Collapse(true)));
        assert_eq!(group_choice(&group, "tint:mauve"), None);
    }
}

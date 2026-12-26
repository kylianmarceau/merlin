//! The space menus (`spaceSwitchMenu` and `spaceMenu` in
//! `state/actions.ts`): the spaces to choose from and New Space, from the
//! space at the start of the strip; and a space's own menu, from its
//! switcher button or heading.

use crate::space_colour::{SPACE_COLOURS, named, worn};
use crate::spaces::{
    HOME_DATA, MAX_SPACES, SPACE_ICONS, Space, data_left_unused, data_of, list_names, saved_name_for, sharing_with,
};
use crate::tab_menu::Entry;
use crate::workspace_theme::WorkspaceTheme;
use merlin_protocol::vocabulary::AppearanceAccent;

/// What a chosen item does.
#[derive(Clone, Debug, PartialEq)]
pub enum SpaceAction {
    Go(String),
    /// New Space, keeping its own data or not: the naming dialog.
    New {
        own_data: bool,
    },
    Reopen(String),
    /// This Space: its own menu.
    Edit(String),
    Rename(String),
    Icon {
        space: String,
        icon: String,
    },
    /// One of the colours, in place of whatever it wore.
    Theme {
        space: String,
        theme: WorkspaceTheme,
    },
    /// The space shows, and its colours open over it.
    EditTheme(String),
    /// `:space save` under this name.
    Save(String),
    Move {
        space: String,
        to: usize,
    },
    Close(String),
    /// Delete Space: asked first.
    Delete(String),
}

/// An icon's name in the menu: its symbol's first word.
pub fn space_icon_title(icon: &str) -> String {
    match icon {
        "chevron.left.forwardslash.chevron.right" => "Code".into(),
        "circle.fill" => "Dot".into(),
        _ => {
            let word = icon.split('.').next().unwrap_or(icon);
            let mut chars = word.chars();
            chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
        }
    }
}

/// The symbol a space shows in menus: its icon, when it is a symbol.
fn menu_symbol(space: &Space) -> Option<&str> {
    SPACE_ICONS.contains(&space.icon.as_str()).then_some(space.icon.as_str())
}

fn reopen_menu(closed: &[Space]) -> Vec<Entry> {
    if closed.is_empty() {
        return vec![];
    }
    vec![Entry::submenu(
        "Reopen Closed Space",
        Some("arrow.uturn.backward"),
        closed.iter().map(|s| Entry::plain(format!("reopen:{}", s.id), s.name.clone())).collect(),
    )]
}

/// The spaces to choose from, and New Space.
pub fn switch_menu(spaces: &[Space], closed: &[Space], active: Option<&str>) -> Vec<Entry> {
    let room = spaces.len() < MAX_SPACES;
    let mut items: Vec<Entry> = spaces
        .iter()
        .map(|s| {
            let item = Entry::plain(format!("go:{}", s.id), s.name.clone()).checked(Some(s.id.as_str()) == active);
            match menu_symbol(s) {
                Some(symbol) => item.symbol(symbol),
                None => item,
            }
        })
        .collect();
    items.push(Entry::Separator);
    items.push(Entry::action("new", "New Space…", "plus").enabled(room));
    items.push(Entry::action("new-own", "New Space with Its Own Data…", "person.crop.rectangle.stack").enabled(room));
    items.extend(reopen_menu(closed));
    if active.is_some() {
        items.push(Entry::action("edit", "This Space", "ellipsis"));
    }
    items
}

/// A space's own menu: which data it uses, rename, icon, colour, keep it on
/// disk, order, New Space, reopen, close and delete. `None` for a space that
/// is gone.
pub fn space_menu(
    space_id: &str,
    spaces: &[Space],
    closed: &[Space],
    active: Option<&str>,
    accent: AppearanceAccent,
) -> Option<Vec<Entry>> {
    let at = spaces.iter().position(|s| s.id == space_id)?;
    let space = &spaces[at];
    let save_as = space.saved.clone().unwrap_or_else(|| saved_name_for(&space.name));
    let catalog: Vec<Space> = spaces.iter().chain(closed).cloned().collect();
    let sharers = sharing_with(&catalog, space_id);
    // Which data it uses, as Arc names a space's profile; Home's data alone needs no word.
    let note = if !sharers.is_empty() {
        Some(format!("Shares data with {}", list_names(&sharers)))
    } else if data_of(space) != HOME_DATA {
        Some("Keeps its own data".to_owned())
    } else {
        None
    };
    let room = spaces.len() < MAX_SPACES;
    let mut items = Vec::new();
    if let Some(note) = note {
        items.push(Entry::action("data", note, "person.crop.rectangle.stack").enabled(false));
        items.push(Entry::Separator);
    }
    items.push(Entry::action("rename", "Rename Space…", "pencil"));
    items.push(Entry::submenu(
        "Change Icon",
        Some("face.smiling"),
        SPACE_ICONS
            .iter()
            .map(|icon| Entry::action(format!("icon:{icon}"), space_icon_title(icon), icon).checked(space.icon == *icon))
            .collect(),
    ));
    let (wears, edited) = worn(space.theme.as_ref(), accent);
    let mut colours: Vec<Entry> = SPACE_COLOURS
        .iter()
        .map(|colour| Entry::plain(format!("theme:{}", colour.name), colour.name).checked(!edited && colour == wears))
        .collect();
    colours.push(Entry::Separator);
    colours.push(Entry::action("theme:edit", format!("{} colours…", space.name), "paintpalette").checked(edited));
    items.push(Entry::submenu("Colour", Some("paintpalette"), colours));
    items.push(Entry::Separator);
    let saved_title = space.saved.as_ref().map_or_else(|| "Save Space".to_owned(), |name| format!("Saved as {name}"));
    items.push(
        Entry::action("save", saved_title, "arrow.down.to.line")
            .enabled(space.saved.is_none() && !save_as.is_empty() && Some(space_id) == active),
    );
    items.push(Entry::action("left", "Move Left", "chevron.left").enabled(at > 0));
    items.push(Entry::action("right", "Move Right", "chevron.right").enabled(at + 1 < spaces.len()));
    items.push(Entry::Separator);
    items.push(Entry::action("new", "New Space", "plus").enabled(room));
    items.push(Entry::action("new-own", "New Space with Its Own Data", "person.crop.rectangle.stack").enabled(room));
    items.extend(reopen_menu(closed));
    items.push(Entry::plain("close", "Close Space").enabled(spaces.len() > 1 && !space.deleting));
    items.push(
        Entry::action("delete", if space.deleting { "Finish Deleting Space…" } else { "Delete Space…" }, "trash")
            .enabled(spaces.len() > 1)
            .destructive(),
    );
    Some(items)
}

/// What the item `id` chosen from a menu of `space_id` (or the switch
/// menu, with the space showing) does.
pub fn space_action(id: &str, space_id: &str, spaces: &[Space]) -> Option<SpaceAction> {
    let space = || space_id.to_owned();
    if let Some(to) = id.strip_prefix("reopen:") {
        return Some(SpaceAction::Reopen(to.to_owned()));
    }
    if let Some(to) = id.strip_prefix("go:") {
        return Some(SpaceAction::Go(to.to_owned()));
    }
    if let Some(icon) = id.strip_prefix("icon:") {
        return Some(SpaceAction::Icon { space: space(), icon: icon.to_owned() });
    }
    let at = spaces.iter().position(|s| s.id == space_id);
    Some(match id {
        "new" => SpaceAction::New { own_data: false },
        "new-own" => SpaceAction::New { own_data: true },
        "edit" => SpaceAction::Edit(space()),
        "rename" => SpaceAction::Rename(space()),
        "save" => {
            let named = spaces.get(at?)?;
            SpaceAction::Save(named.saved.clone().unwrap_or_else(|| saved_name_for(&named.name)))
        }
        "left" => SpaceAction::Move { space: space(), to: at?.checked_sub(1)? },
        "right" => SpaceAction::Move { space: space(), to: at? + 1 },
        "close" => SpaceAction::Close(space()),
        "delete" => SpaceAction::Delete(space()),
        "theme:edit" => SpaceAction::EditTheme(space()),
        other => SpaceAction::Theme { space: space(), theme: named(other.strip_prefix("theme:")?)?.theme() },
    })
}

/// The question Delete Space asks first: it closes the space's tabs, and
/// deletes its data when no other space uses it.
pub fn delete_question(space: &Space, tabs: usize, catalog: &[Space]) -> Vec<Entry> {
    let title = if tabs > 0 {
        format!("Delete {} and close its {tabs} tab{}?", space.name, if tabs == 1 { "" } else { "s" })
    } else {
        format!("Delete {}?", space.name)
    };
    let mut items = vec![Entry::plain("info", title).enabled(false)];
    if data_left_unused(catalog, &space.id) {
        items.push(
            Entry::plain("data", "Its logins, history, passwords, bookmarks and extensions are deleted too.").enabled(false),
        );
    }
    items.push(Entry::action("yes", "Delete Space", "trash").destructive());
    items.push(Entry::plain("no", "Cancel"));
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spaces() -> Vec<Space> {
        vec![Space::new("home", "Home", "house"), Space::new("work", "Work", "briefcase")]
    }

    const ACCENT: AppearanceAccent = AppearanceAccent::Ocean;

    fn ids(items: &[Entry]) -> Vec<String> {
        items
            .iter()
            .map(|e| match e {
                Entry::Action { id, enabled, checked, .. } => {
                    format!("{id}{}{}", if *enabled { "" } else { "-" }, if *checked { "*" } else { "" })
                }
                Entry::Submenu { title, .. } => format!("[{title}]"),
                Entry::Separator => "|".into(),
            })
            .collect()
    }

    #[test]
    fn the_switch_menu_ticks_the_space_showing() {
        let closed = [Space::new("old", "Old", "leaf")];
        let items = switch_menu(&spaces(), &closed, Some("work"));
        assert_eq!(ids(&items), ["go:home", "go:work*", "|", "new", "new-own", "[Reopen Closed Space]", "edit"]);
    }

    #[test]
    fn a_spaces_menu_says_whose_data_it_uses_and_where_it_can_move() {
        let mut all = spaces();
        all[1].data = Some("work-data".into());
        let items = space_menu("work", &all, &[], Some("work"), ACCENT).unwrap();
        assert!(matches!(&items[0], Entry::Action { title, enabled: false, .. } if title == "Keeps its own data"));
        let ids = ids(&items);
        assert!(ids.contains(&"save".to_owned()), "the space showing can be saved");
        assert!(ids.contains(&"left".to_owned()) && ids.contains(&"right-".to_owned()));
        assert_eq!(ids.last().map(String::as_str), Some("delete"));
        assert_eq!(space_menu("gone", &all, &[], None, ACCENT), None);
    }

    #[test]
    fn a_spaces_menu_ticks_the_colour_it_wears() {
        let ticked = |all: &[Space]| {
            let items = space_menu("work", all, &[], None, ACCENT).unwrap();
            let colours = items.into_iter().find_map(|item| match item {
                Entry::Submenu { title, children, .. } if title == "Colour" => Some(children),
                _ => None,
            });
            let ids = ids(&colours.unwrap());
            assert_eq!(ids.len(), SPACE_COLOURS.len() + 2, "every colour, then the panel they are mixed in");
            ids.into_iter().filter(|id| id.ends_with('*')).collect::<Vec<_>>()
        };
        let mut all = spaces();
        assert_eq!(ticked(&all), ["theme:Blue*"], "one without its own wears the accent's");
        all[1].theme = Some(named("Red").unwrap().theme());
        assert_eq!(ticked(&all), ["theme:Red*"]);
        all[1].theme = Some(WorkspaceTheme::new("#2F5266"));
        assert_eq!(ticked(&all), ["theme:edit*"]);
    }

    #[test]
    fn choices_name_what_they_do() {
        let all = spaces();
        assert_eq!(
            space_action("theme:Orange", "work", &all),
            Some(SpaceAction::Theme { space: "work".into(), theme: WorkspaceTheme::new("#D87249") })
        );
        assert_eq!(space_action("theme:edit", "work", &all), Some(SpaceAction::EditTheme("work".into())));
        assert_eq!(space_action("theme:Beige", "work", &all), None);
        assert_eq!(space_action("left", "work", &all), Some(SpaceAction::Move { space: "work".into(), to: 0 }));
        assert_eq!(space_action("left", "home", &all), None);
        assert_eq!(space_action("save", "work", &all), Some(SpaceAction::Save("Work".into())));
        assert_eq!(space_action("go:home", "work", &all), Some(SpaceAction::Go("home".into())));
        assert_eq!(space_icon_title("chevron.left.forwardslash.chevron.right"), "Code");
        assert_eq!(space_icon_title("briefcase.fill"), "Briefcase");
    }

    #[test]
    fn deleting_asks_first_and_says_when_the_data_goes_too() {
        let mut all = spaces();
        all[1].data = Some("work-data".into());
        let items = delete_question(&all[1], 2, &all);
        assert!(matches!(&items[0], Entry::Action { title, .. } if title == "Delete Work and close its 2 tabs?"));
        assert_eq!(ids(&items), ["info-", "data-", "yes", "no"]);
    }
}

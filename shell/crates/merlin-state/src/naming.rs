//! The naming dialog's rules (`tabs/GroupNameDialog.tsx`): what it shows
//! for each thing it names, and which names it refuses.

use merlin_protocol::{Snapshot, TabGroup};

use crate::favourite_folders::{FavouriteFolder, folder_title};
use crate::format::tab_title;
use crate::spaces::{Space, next_name};
use crate::store::GroupDialog;

/// What the dialog shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Naming {
    /// Which dialog: each opening starts from its thing's name.
    pub key: String,
    /// The name it starts from.
    pub name: String,
    pub label: &'static str,
    pub icon: &'static str,
    pub placeholder: String,
    pub accept: &'static str,
    /// A new space: whether it keeps data of its own.
    pub own_data: Option<bool>,
}

/// What the dialog shows for `dialog`; `None` when its group, tab, folder or
/// space went away (closed, or ungrouped elsewhere), which takes the dialog
/// with it.
pub fn naming(
    dialog: &GroupDialog,
    snapshot: Option<&Snapshot>,
    spaces: &[Space],
    folders: &[FavouriteFolder],
) -> Option<Naming> {
    Some(match dialog {
        GroupDialog::RenameTab { tab_id } => {
            let tab = snapshot?.tabs.iter().find(|t| &t.id == tab_id)?;
            let mut untitled = (**tab).clone();
            untitled.name = None;
            Naming {
                key: format!("renameTab:{tab_id}"),
                name: tab.name.clone().unwrap_or_default(),
                label: "Rename Tab",
                icon: "pencil",
                placeholder: tab_title(&untitled, "New Tab"),
                accept: "Rename",
                own_data: None,
            }
        }
        GroupDialog::RenameFolder { folder_id } => {
            let folder = folders.iter().find(|f| &f.id == folder_id)?;
            Naming {
                key: format!("folder:{folder_id}"),
                name: folder.name.clone(),
                label: "Rename Folder",
                icon: "folder",
                placeholder: folder_title(folder, folder.members.len()),
                accept: "Rename",
                own_data: None,
            }
        }
        GroupDialog::NewSpace { own_data, .. } => Naming {
            key: "newSpace".into(),
            name: String::new(),
            label: "New Space",
            icon: "square.stack",
            placeholder: next_name(spaces),
            accept: "Create Space",
            own_data: Some(*own_data),
        },
        GroupDialog::RenameSpace { space_id } => {
            let space = spaces.iter().find(|s| &s.id == space_id)?;
            Naming {
                key: format!("space:{space_id}"),
                name: space.name.clone(),
                label: "Rename Space",
                icon: "square.stack",
                placeholder: space.name.clone(),
                accept: "Rename",
                own_data: None,
            }
        }
        GroupDialog::New { tab_id } => Naming {
            key: format!("new:{tab_id}"),
            name: String::new(),
            label: "Name the New Group",
            icon: "rectangle.stack",
            placeholder: "Group name (optional)".into(),
            accept: "Create Group",
            own_data: None,
        },
        GroupDialog::Rename { group_id } => {
            let group = snapshot?.groups.as_ref()?.iter().find(|g| &g.id == group_id)?;
            Naming {
                key: format!("rename:{group_id}"),
                name: group.title.clone(),
                label: "Rename Group",
                icon: "rectangle.stack",
                placeholder: "Group name".into(),
                accept: "Rename",
                own_data: None,
            }
        }
    })
}

/// Why a name is refused, and one that would do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub says: &'static str,
    pub free: Option<String>,
}

/// What is wrong with `name`, which shakes the pop-up: a group renamed to
/// nothing or to another group's name, and a space renamed to nothing. A
/// new space left unnamed takes the next "Space n"; tabs and folders left
/// unnamed show their own titles again.
pub fn mistake(dialog: &GroupDialog, name: &str, groups: &[TabGroup]) -> Option<Mistake> {
    let trimmed = name.trim();
    let empty = |says| trimmed.is_empty().then_some(Mistake { says, free: None });
    let own = match dialog {
        GroupDialog::RenameSpace { .. } => return empty("A Space needs a name."),
        GroupDialog::New { .. } if trimmed.is_empty() => return None,
        GroupDialog::New { .. } => None,
        GroupDialog::Rename { group_id } => Some(group_id.as_str()),
        _ => return None,
    };
    let taken =
        |name: &str| groups.iter().any(|g| Some(g.id.as_str()) != own && g.title.trim().to_lowercase() == name.to_lowercase());
    empty("A group needs a name.").or_else(|| {
        taken(trimmed).then(|| Mistake { says: "Another group is called that. Try", free: Some(free_name(trimmed, taken)) })
    })
}

/// `name` with the next number after it that isn't taken.
fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let numbered = name.rsplit_once(' ').and_then(|(stem, number)| Some((stem, number.parse::<u32>().ok()?.checked_add(1)?)));
    let (stem, next) = numbered.unwrap_or((name, 2));
    (next..).map(|n| format!("{stem} {n}")).find(|name| !taken(name)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use merlin_protocol::vocabulary::GroupColor;

    use super::*;
    use crate::testing;

    fn group(id: &str, title: &str) -> TabGroup {
        TabGroup { id: id.into(), title: title.into(), color: GroupColor::Blue, collapsed: false }
    }

    #[test]
    fn a_tab_is_renamed_from_its_own_name_over_its_page_title() {
        let mut tab = testing::tab("1");
        tab.title = "Docs".into();
        tab.url = "https://example.com/".into();
        tab.name = Some("Mine".into());
        let mut snapshot = testing::snapshot_value();
        snapshot.tabs = vec![Arc::new(tab)];
        let shown = naming(&GroupDialog::RenameTab { tab_id: "1".into() }, Some(&snapshot), &[], &[]).unwrap();
        assert_eq!((shown.name.as_str(), shown.placeholder.as_str(), shown.accept), ("Mine", "Docs", "Rename"));
        // A tab that closes takes its dialog with it.
        assert_eq!(naming(&GroupDialog::RenameTab { tab_id: "2".into() }, Some(&snapshot), &[], &[]), None);
    }

    #[test]
    fn a_new_space_offers_the_next_name_and_its_data_choice() {
        let spaces = [Space::new("home", "Home", "house")];
        let shown = naming(&GroupDialog::NewSpace { theme: None, own_data: true }, None, &spaces, &[]).unwrap();
        assert_eq!((shown.placeholder.as_str(), shown.own_data, shown.accept), ("Space 2", Some(true), "Create Space"));
    }

    #[test]
    fn groups_refuse_nothing_and_each_others_names_and_spaces_refuse_nothing() {
        let groups = [group("a", "Work"), group("b", "Play")];
        let rename = GroupDialog::Rename { group_id: "a".into() };
        let says = |dialog: &GroupDialog, name: &str| mistake(dialog, name, &groups).map(|mistake| mistake.says);
        assert_eq!(says(&rename, "  "), Some("A group needs a name."));
        assert_eq!(says(&rename, " play "), Some("Another group is called that. Try"));
        assert_eq!(says(&rename, "work"), None, "its own name is fine");
        let new = GroupDialog::New { tab_id: "1".into() };
        assert_eq!(says(&new, ""), None, "a new group may go unnamed");
        assert!(says(&new, "Work").is_some());
        assert_eq!(says(&GroupDialog::RenameSpace { space_id: "s".into() }, " "), Some("A Space needs a name."));
        assert_eq!(says(&GroupDialog::NewSpace { theme: None, own_data: false }, ""), None);
        assert_eq!(says(&GroupDialog::RenameTab { tab_id: "1".into() }, ""), None);
    }

    #[test]
    fn a_taken_name_comes_with_one_that_is_free() {
        let groups = [group("a", "Work"), group("b", "Play"), group("c", "play 2"), group("d", "Room 101")];
        let free = |name: &str| mistake(&GroupDialog::New { tab_id: "1".into() }, name, &groups).and_then(|mistake| mistake.free);
        assert_eq!(free("Work").as_deref(), Some("Work 2"));
        assert_eq!(free(" Play").as_deref(), Some("Play 3"), "the second is taken too");
        assert_eq!(free("play 2").as_deref(), Some("play 3"));
        assert_eq!(free("Room 101").as_deref(), Some("Room 102"));
        assert_eq!(free("Else"), None);
    }
}

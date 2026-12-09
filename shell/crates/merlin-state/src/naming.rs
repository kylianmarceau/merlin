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

/// Whether `name` is refused, which shakes the pop-up: a group renamed to
/// nothing or to another group's name, and a space renamed to nothing. A
/// new space left unnamed takes the next "Space n"; tabs and folders left
/// unnamed show their own titles again.
pub fn refused(dialog: &GroupDialog, name: &str, groups: &[TabGroup]) -> bool {
    let trimmed = name.trim();
    let own = match dialog {
        GroupDialog::RenameSpace { .. } => return trimmed.is_empty(),
        GroupDialog::New { .. } => None,
        GroupDialog::Rename { group_id } => Some(group_id.as_str()),
        _ => return false,
    };
    let taken = !trimmed.is_empty()
        && groups.iter().any(|g| Some(g.id.as_str()) != own && g.title.trim().to_lowercase() == trimmed.to_lowercase());
    taken || (own.is_some() && trimmed.is_empty())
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
        assert!(refused(&rename, "  ", &groups));
        assert!(refused(&rename, " play ", &groups));
        assert!(!refused(&rename, "work", &groups), "its own name is fine");
        let new = GroupDialog::New { tab_id: "1".into() };
        assert!(!refused(&new, "", &groups), "a new group may go unnamed");
        assert!(refused(&new, "Work", &groups));
        assert!(refused(&GroupDialog::RenameSpace { space_id: "s".into() }, " ", &groups));
        assert!(!refused(&GroupDialog::NewSpace { theme: None, own_data: false }, "", &groups));
        assert!(!refused(&GroupDialog::RenameTab { tab_id: "1".into() }, "", &groups));
    }
}

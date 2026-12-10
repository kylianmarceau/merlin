//! Folders of favourites (`state/favouriteFolders.ts`): one tile holding
//! several pinned sites. Pinned tabs come and go with windows and sessions,
//! so a folder names its members by their pinned home page ([`home_key`]).

use std::sync::Arc;

use merlin_protocol::Tab;
use serde::{Deserialize, Serialize};

/// `FavouriteFolder`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavouriteFolder {
    pub id: String,
    pub name: String,
    pub members: Vec<String>,
}

/// A slot of the favourite grid.
#[derive(Clone, Debug, PartialEq)]
pub enum GridItem {
    Tab { id: String, tab: Arc<Tab> },
    Folder { id: String, folder: FavouriteFolder, tabs: Vec<Arc<Tab>> },
}

impl GridItem {
    /// The slot's ID.
    pub fn id(&self) -> &str {
        match self {
            Self::Tab { id, .. } | Self::Folder { id, .. } => id,
        }
    }
}

impl GridItem {
    /// The tabs in the slot.
    pub fn tabs(&self) -> Vec<Arc<Tab>> {
        match self {
            Self::Tab { tab, .. } => vec![tab.clone()],
            Self::Folder { tabs, .. } => tabs.clone(),
        }
    }
}

/// Where tab `tab_id` lands among the pinned tabs when slot `id` moves to
/// `index`: the engine counts pinned tabs, not slots, and a folder holds
/// several.
pub fn flat_index(items: &[GridItem], id: &str, index: usize, tab_id: &str) -> Option<usize> {
    let ids: Vec<String> = items.iter().map(|i| i.id().to_owned()).collect();
    crate::favourite_grid::place_at(&ids, id, index)
        .iter()
        .filter_map(|slot| items.iter().find(|i| i.id() == slot))
        .flat_map(GridItem::tabs)
        .position(|t| t.id == tab_id)
}

/// A favourite's key, with its space data for spaces that keep their own.
pub fn favourite_folder_key(url: &str, data: Option<&str>) -> String {
    match data {
        None | Some("") | Some("Default") => home_key(url),
        Some(data) => format!("{data}|{}", home_key(url)),
    }
}

/// A pinned page as a folder remembers it: origin and path, no query or fragment.
pub fn home_key(url: &str) -> String {
    let Ok(parsed) = url::Url::parse(url) else { return url.to_owned() };
    let host = match (parsed.host_str(), parsed.port()) {
        (Some(host), Some(port)) => format!("{}:{port}", host.to_lowercase()),
        (Some(host), None) => host.to_lowercase(),
        (None, _) => String::new(),
    };
    let path = parsed.path().trim_end_matches('/');
    format!("{}://{host}{path}", parsed.scheme())
}

/// The folder's slot ID.
pub fn folder_item_id(folder_id: &str) -> String {
    format!("folder:{folder_id}")
}

/// The grid's slots for the pinned tabs in order: a folder takes the place
/// of its first member present and gathers the rest; a folder with only
/// one member here shows as that tab.
pub fn grid_items(pinned: &[Arc<Tab>], key_of: impl Fn(&Tab) -> String, folders: &[FavouriteFolder]) -> Vec<GridItem> {
    let mut items: Vec<GridItem> = Vec::new();
    for tab in pinned {
        let key = key_of(tab);
        let Some(folder) = folders.iter().find(|f| f.members.contains(&key)) else {
            items.push(GridItem::Tab { id: tab.id.clone(), tab: tab.clone() });
            continue;
        };
        let slot = folder_item_id(&folder.id);
        match items.iter_mut().find(|item| item.id() == slot) {
            Some(GridItem::Folder { tabs, .. }) => tabs.push(tab.clone()),
            _ => items.push(GridItem::Folder { id: slot, folder: folder.clone(), tabs: vec![tab.clone()] }),
        }
    }
    items
        .into_iter()
        .map(|item| match item {
            GridItem::Folder { tabs, .. } if tabs.len() < 2 => {
                let tab = tabs[0].clone();
                GridItem::Tab { id: tab.id.clone(), tab }
            }
            item => item,
        })
        .collect()
}

/// Folders that still hold two or more members.
fn pruned(folders: Vec<FavouriteFolder>) -> Vec<FavouriteFolder> {
    folders.into_iter().filter(|f| f.members.len() >= 2).collect()
}

fn without(folders: &[FavouriteFolder], key: &str) -> Vec<FavouriteFolder> {
    folders
        .iter()
        .map(|f| FavouriteFolder { members: f.members.iter().filter(|m| *m != key).cloned().collect(), ..f.clone() })
        .collect()
}

/// `key` dropped onto `target`: it joins the target's folder, or the two
/// make a new one. It leaves any folder it was in first.
pub fn fold_into(folders: &[FavouriteFolder], key: &str, target: &str, new_id: &str) -> Vec<FavouriteFolder> {
    if key == target {
        return folders.to_vec();
    }
    let mut rest = without(folders, key);
    match rest.iter_mut().find(|f| f.members.iter().any(|m| m == target)) {
        Some(home) => home.members.push(key.to_owned()),
        None => rest.push(FavouriteFolder {
            id: new_id.to_owned(),
            name: String::new(),
            members: vec![target.to_owned(), key.to_owned()],
        }),
    }
    pruned(rest)
}

/// `key` taken out of its folder; a folder of one goes.
pub fn leave_folder(folders: &[FavouriteFolder], key: &str) -> Vec<FavouriteFolder> {
    pruned(without(folders, key))
}

pub fn rename_folder(folders: &[FavouriteFolder], id: &str, name: &str) -> Vec<FavouriteFolder> {
    folders
        .iter()
        .map(|f| if f.id == id { FavouriteFolder { name: name.trim().to_owned(), ..f.clone() } } else { f.clone() })
        .collect()
}

pub fn ungroup_folder(folders: &[FavouriteFolder], id: &str) -> Vec<FavouriteFolder> {
    folders.iter().filter(|f| f.id != id).cloned().collect()
}

/// Removes only members of dedicated data that was deleted.
pub fn forget_data_folders(folders: &[FavouriteFolder], data: &str) -> Vec<FavouriteFolder> {
    if data.is_empty() || data == "Default" {
        return folders.to_vec();
    }
    let prefix = format!("{data}|");
    pruned(
        folders
            .iter()
            .map(|f| FavouriteFolder {
                members: f.members.iter().filter(|key| !key.starts_with(&prefix)).cloned().collect(),
                ..f.clone()
            })
            .collect(),
    )
}

/// The folders as saved; anything malformed is dropped.
pub fn parse_folders(raw: Option<&str>) -> Vec<FavouriteFolder> {
    let Some(Ok(serde_json::Value::Array(items))) = raw.map(serde_json::from_str::<serde_json::Value>) else {
        return Vec::new();
    };
    let folders = items
        .into_iter()
        .filter_map(|item| {
            let folder: FavouriteFolder = serde_json::from_value(item).ok()?;
            if folder.id.is_empty() {
                return None;
            }
            let mut members: Vec<String> = Vec::new();
            for member in folder.members {
                if !members.contains(&member) {
                    members.push(member);
                }
            }
            Some(FavouriteFolder { members, ..folder })
        })
        .collect::<Vec<_>>();
    pruned(folders)
}

/// A folder's name as shown: its own, or its members' count.
pub fn folder_title(folder: &FavouriteFolder, count: usize) -> String {
    if folder.name.is_empty() { format!("{count} Favourites") } else { folder.name.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(id: &str, url: &str) -> Arc<Tab> {
        Arc::new(Tab { id: id.into(), title: id.into(), url: url.into(), pinned: true, ..Tab::default() })
    }

    fn key(t: &Tab) -> String {
        home_key(&t.url)
    }

    fn folder(id: &str, name: &str, members: &[&str]) -> FavouriteFolder {
        FavouriteFolder { id: id.into(), name: name.into(), members: members.iter().map(|m| m.to_string()).collect() }
    }

    #[test]
    fn a_pinned_pages_key_keeps_its_origin_and_path_not_its_query_or_fragment() {
        assert_eq!(home_key("https://Mail.Example.com/inbox/?tab=1#x"), "https://mail.example.com/inbox");
        assert_eq!(home_key("https://example.com/"), "https://example.com");
    }

    #[test]
    fn a_folder_takes_the_place_of_its_first_member_and_gathers_the_rest() {
        let pinned =
            [tab("a", "https://a.test/"), tab("b", "https://b.test/"), tab("c", "https://c.test/"), tab("d", "https://d.test/")];
        let items = grid_items(&pinned, key, &[folder("f", "Mail", &["https://d.test", "https://b.test"])]);
        assert_eq!(items.iter().map(GridItem::id).collect::<Vec<_>>(), ["a", "folder:f", "c"]);
        let GridItem::Folder { tabs, .. } = &items[1] else { panic!() };
        assert_eq!(tabs.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["b", "d"]);
    }

    #[test]
    fn a_tile_moved_past_a_folder_lands_after_all_of_its_tabs() {
        let pinned =
            [tab("a", "https://a.test/"), tab("b", "https://b.test/"), tab("c", "https://c.test/"), tab("d", "https://d.test/")];
        // Slots: a, folder:f (b, c), d.
        let items = grid_items(&pinned, key, &[folder("f", "", &["https://b.test", "https://c.test"])]);
        assert_eq!(flat_index(&items, "a", 1, "a"), Some(2));
        assert_eq!(flat_index(&items, "d", 0, "d"), Some(0));
        assert_eq!(flat_index(&items, "a", 2, "a"), Some(3));
    }

    #[test]
    fn a_folder_with_one_member_here_shows_as_that_tab() {
        let pinned = [tab("a", "https://a.test/"), tab("b", "https://b.test/")];
        let items = grid_items(&pinned, key, &[folder("f", "", &["https://b.test", "https://gone.test"])]);
        assert!(items.iter().all(|i| matches!(i, GridItem::Tab { .. })));
        assert_eq!(items.iter().map(GridItem::id).collect::<Vec<_>>(), ["a", "b"]);
    }

    #[test]
    fn dropping_onto_a_tile_makes_a_folder_or_joins_the_one_it_is_in() {
        let folders = fold_into(&[], "https://b.test", "https://a.test", "f1");
        assert_eq!(folders, [folder("f1", "", &["https://a.test", "https://b.test"])]);
        let folders = fold_into(&folders, "https://c.test", "https://b.test", "f2");
        assert_eq!(folders[0].members, ["https://a.test", "https://b.test", "https://c.test"]);
        let folders = fold_into(&[folder("f", "", &["x", "y"])], "y", "z", "g");
        assert_eq!(folders, [folder("g", "", &["z", "y"])]);
    }

    #[test]
    fn leaving_renaming_and_ungrouping() {
        let folders = [folder("f", "", &["a", "b", "c"])];
        assert_eq!(leave_folder(&folders, "c")[0].members, ["a", "b"]);
        assert!(leave_folder(&leave_folder(&folders, "c"), "b").is_empty());
        assert_eq!(rename_folder(&folders, "f", "  Work ")[0].name, "Work");
        assert!(ungroup_folder(&folders, "f").is_empty());
    }

    #[test]
    fn saved_folders_are_read_back_and_anything_malformed_is_dropped() {
        assert_eq!(
            parse_folders(Some(r#"[{"id":"f","name":"Mail","members":["a","b","a"]}]"#)),
            [folder("f", "Mail", &["a", "b"])]
        );
        assert!(parse_folders(Some(r#"[{"id":"f","members":["a","b"]}, 3, null]"#)).is_empty());
        assert!(parse_folders(Some("not json")).is_empty());
        assert!(parse_folders(None).is_empty());
    }

    #[test]
    fn deleting_dedicated_data_removes_only_its_keys_and_prunes_single_member_folders() {
        let folders = [
            folder("a", "", &["https://home.test", "Profile 1|https://private.test"]),
            folder("b", "Keep", &["Profile 10|https://work.test", "https://home2.test", "Profile 1|https://more.test"]),
        ];
        assert_eq!(
            forget_data_folders(&folders, "Profile 1"),
            [folder("b", "Keep", &["Profile 10|https://work.test", "https://home2.test"])]
        );
    }
}

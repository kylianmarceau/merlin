//! Arc's spaces, as Merlin finds them on this Mac, and what each becomes
//! here: a space with its name, icon and colours, its folders as closed tab
//! groups (or bookmarks), and its tabs, asleep until they are opened.

use std::collections::HashSet;

use merlin_protocol::vocabulary::AppearanceAccent as Accent;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::space_colour::for_new_space;
use crate::spaces::{SPACE_ICONS, Space, clean_name, new_space_id, next_name};
use crate::workspace_theme::WorkspaceTheme;

/// A tab, inside the folders it is kept in.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct ArcPage {
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub folders: Vec<String>,
}

/// One of Arc's spaces (`arcSpaces` in OnboardingImport.swift).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ArcSpace {
    pub name: String,
    pub icon: String,
    /// "#rrggbb", at most three.
    pub colors: Vec<String>,
    pub favourites: Vec<ArcPage>,
    pub pinned: Vec<ArcPage>,
    pub open: Vec<ArcPage>,
}

/// What pinned folders become.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Folders {
    #[default]
    Groups,
    Bookmarks,
}

/// Where an import's bookmarks go, as the first-run import has it.
const BOOKMARKS: [&str; 2] = ["Imported from Arc", "Bookmarks Bar"];

/// The most entries, and bytes of them, that go to Chromium at once.
const BATCH: usize = 20;
const BATCH_BYTES: usize = 56 * 1024;
const LONGEST_TITLE: usize = 300;

/// The icons Arc draws in one colour that Merlin has too, by Arc's names.
const ICONS: [(&str, &str); 26] = [
    ("home", "house"),
    ("work", "briefcase"),
    ("school", "graduationcap"),
    ("palette", "paintpalette"),
    ("colorPalette", "paintpalette"),
    ("code", "chevron.left.forwardslash.chevron.right"),
    ("codeSlash", "chevron.left.forwardslash.chevron.right"),
    ("terminal", "chevron.left.forwardslash.chevron.right"),
    ("fire", "flame"),
    ("lightning", "bolt"),
    ("flash", "bolt"),
    ("sparkle", "sparkles"),
    ("planet", "atom"),
    ("cafe", "cup.and.saucer"),
    ("coffee", "cup.and.saucer"),
    ("musicalNote", "music.note"),
    ("musicalNotes", "music.note"),
    ("videocam", "film"),
    ("gameController", "gamecontroller"),
    ("bag", "cart"),
    ("barbell", "dumbbell"),
    ("fitness", "dumbbell"),
    ("paw", "pawprint"),
    ("sunny", "sun.max"),
    ("sun", "sun.max"),
    ("earth", "globe"),
];

/// Arc's icon as one a space can have here.
fn icon(name: &str) -> Option<String> {
    if name.is_empty() || !name.is_ascii() {
        // An emoji, which a space can have as it is.
        return (!name.is_empty() && name.encode_utf16().count() <= 16).then(|| name.to_owned());
    }
    let known = ICONS.iter().find(|(arc, _)| arc.eq_ignore_ascii_case(name)).map(|(_, icon)| *icon);
    known.or_else(|| SPACE_ICONS.iter().copied().find(|icon| icon.eq_ignore_ascii_case(name))).map(str::to_owned)
}

impl ArcSpace {
    /// Its colours over the window.
    pub fn theme(&self) -> Option<WorkspaceTheme> {
        let first = self.colors.first()?;
        Some(WorkspaceTheme { stops: self.colors.clone(), ..WorkspaceTheme::new(first.clone()) })
    }

    /// Its folders, with how many tabs are in each and in the ones inside it.
    pub fn folders(&self) -> Vec<(&str, usize)> {
        let mut folders: Vec<(&str, usize)> = Vec::new();
        for name in self.pinned.iter().filter_map(|page| page.folders.first()) {
            match folders.iter_mut().find(|(known, _)| known == name) {
                Some((_, count)) => *count += 1,
                None => folders.push((name, 1)),
            }
        }
        folders
    }

    /// Its pinned tabs outside every folder.
    pub fn loose(&self) -> impl Iterator<Item = &ArcPage> {
        self.pinned.iter().filter(|page| page.folders.is_empty())
    }
}

/// What a page is called in a list.
pub fn page_title(page: &ArcPage) -> String {
    if page.title.trim().is_empty() { crate::format::display_host(&page.url) } else { page.title.trim().to_owned() }
}

/// Reads the list, and settles how each space will look beside `spaces`:
/// one Arc gave no icon or colour gets the next of Merlin's own.
pub fn read_arc_spaces(raw: &str, spaces: &[Space], accent: Accent) -> Vec<ArcSpace> {
    let mut found: Vec<ArcSpace> = serde_json::from_str(raw).unwrap_or_default();
    let mut beside = spaces.to_vec();
    for space in &mut found {
        space.name = clean_name(&space.name);
        if space.name.is_empty() {
            space.name = next_name(&beside);
        }
        space.icon = icon(&space.icon).unwrap_or_else(|| crate::space_manager::fresh_icon(&beside));
        space
            .colors
            .retain(|color| color.len() == 7 && color.starts_with('#') && color[1..].bytes().all(|b| b.is_ascii_hexdigit()));
        space.colors.truncate(3);
        if space.colors.is_empty() {
            space.colors.push(for_new_space(&beside, accent).hex.to_owned());
        }
        beside.push(Space { theme: space.theme(), ..Space::new("", space.name.clone(), space.icon.clone()) });
    }
    found
}

/// What to make of the spaces chosen.
#[derive(Debug, Default)]
pub struct Bringing {
    pub spaces: Vec<Space>,
    /// What to hand `setup.importBatch`, in order: a category and its entries.
    pub batches: Vec<(&'static str, Vec<Value>)>,
}

/// The spaces and tabs `chosen` become. Favourites show in every space here,
/// so each comes once, and not again if it is in `favourites` already.
pub fn bring<'a>(chosen: impl IntoIterator<Item = &'a ArcSpace>, folders: Folders, favourites: &HashSet<String>) -> Bringing {
    let mut out = Bringing::default();
    let mut known = favourites.clone();
    let (mut pinned, mut tabs, mut bookmarks) = (Vec::new(), Vec::new(), Vec::new());
    for space in chosen {
        let id = new_space_id();
        for page in &space.favourites {
            if known.insert(page.url.clone()) {
                pinned.push(json!({"url": page.url, "title": title(page), "pinned": true}));
            }
        }
        for page in &space.pinned {
            match (page.folders.first(), folders) {
                (Some(_), Folders::Bookmarks) => {
                    let path: Vec<&str> = BOOKMARKS
                        .into_iter()
                        .chain([space.name.as_str()])
                        .chain(page.folders.iter().map(String::as_str))
                        .collect();
                    bookmarks.push(json!({"url": page.url, "title": title(page), "folders": path}));
                }
                // Groups hold no groups: a folder's own folders join it.
                (Some(folder), Folders::Groups) => {
                    tabs.push(json!({"url": page.url, "title": title(page), "space": id, "group": clean_name(folder)}));
                }
                (None, _) => tabs.push(json!({"url": page.url, "title": title(page), "space": id})),
            }
        }
        tabs.extend(space.open.iter().map(|page| json!({"url": page.url, "title": title(page), "space": id})));
        out.spaces.push(Space { theme: space.theme(), ..Space::new(id, space.name.clone(), space.icon.clone()) });
    }
    for (category, entries) in [("tabs", pinned), ("tabs", tabs), ("bookmarks", bookmarks)] {
        batches(category, entries, &mut out.batches);
    }
    out
}

fn title(page: &ArcPage) -> String {
    page_title(page).chars().take(LONGEST_TITLE).collect()
}

fn batches(category: &'static str, entries: Vec<Value>, out: &mut Vec<(&'static str, Vec<Value>)>) {
    let (mut batch, mut bytes) = (Vec::new(), 0);
    for entry in entries {
        let size = entry.to_string().len() + 1;
        if !batch.is_empty() && (batch.len() == BATCH || bytes + size > BATCH_BYTES) {
            out.push((category, std::mem::take(&mut batch)));
            bytes = 0;
        }
        bytes += size;
        batch.push(entry);
    }
    if !batch.is_empty() {
        out.push((category, batch));
    }
}

const NUMBERS: [&str; 12] = ["One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve"];

/// What the button that brings `chosen` of `all` spaces says.
pub fn bring_label(chosen: usize, all: usize) -> String {
    let number = |n: usize| NUMBERS.get(n - 1).map_or_else(|| n.to_string(), |word| (*word).to_owned());
    match chosen {
        0 => "Pick a Space".to_owned(),
        1 => "Bring One Space".to_owned(),
        2 if all == 2 => "Bring Both Spaces".to_owned(),
        n if n == all => format!("Bring All {}", number(n)),
        n => format!("Bring {} Spaces", number(n)),
    }
}

/// What is said once they are here.
pub fn brought_text(names: &[String]) -> String {
    let who = match names {
        [_, _, _, _, ..] => format!("{} spaces from Arc are", names.len()),
        [one] => format!("{one} is"),
        some => format!("{} are", crate::spaces::list_names(some)),
    };
    format!("{who} here. Tabs load when you open them")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(name: &str, folders: &[&str]) -> ArcPage {
        ArcPage {
            url: format!("https://{name}.test/"),
            title: name.into(),
            folders: folders.iter().map(|f| (*f).to_owned()).collect(),
        }
    }

    fn space(name: &str) -> ArcSpace {
        ArcSpace {
            name: name.into(),
            icon: "star".into(),
            colors: vec!["#ff8000".into()],
            favourites: vec![page("mail", &[])],
            pinned: vec![
                page("loose", &[]),
                page("trip", &["Trips"]),
                page("kyoto", &["Trips", "Japan"]),
                page("soup", &["Food"]),
            ],
            open: vec![page(&format!("{}-open", name.to_lowercase()), &[])],
        }
    }

    #[test]
    fn a_space_keeps_its_look() {
        let raw = json!([
            {"name": "Home", "icon": "🚀", "colors": ["#ff0000", "#0000ff"]},
            {"name": "  ", "icon": "gameController", "colors": ["red", "#12345g"]},
            {"name": "Work", "icon": "noSuchIcon", "colors": []},
        ]);
        let found = read_arc_spaces(&raw.to_string(), &[Space::new("a", "Home", "house")], Accent::Ocean);
        let icons: Vec<&str> = found.iter().map(|space| space.icon.as_str()).collect();
        assert_eq!(icons, ["🚀", "gamecontroller", "leaf"]);
        assert_eq!(found[1].name, "Space 3");
        assert_eq!(found[0].theme().unwrap().stops, ["#ff0000", "#0000ff"]);
        // Without a colour of their own, neighbours still differ.
        assert_ne!(found[1].colors, found[2].colors);
        for space in &found {
            let saved = serde_json::to_value(space.theme()).unwrap();
            assert_eq!(crate::workspace_theme::parse_workspace_theme(&saved), space.theme());
        }
        assert!(read_arc_spaces("nonsense", &[], Accent::Ocean).is_empty());
    }

    #[test]
    fn folders_are_counted_with_what_is_inside_them() {
        let home = space("Home");
        assert_eq!(home.folders(), [("Trips", 2), ("Food", 1)]);
        assert_eq!(home.loose().map(|page| page.title.as_str()).collect::<Vec<_>>(), ["loose"]);
    }

    #[test]
    fn folders_become_groups_in_their_own_space() {
        let (home, work) = (space("Home"), space("Work"));
        let out = bring([&home, &work], Folders::Groups, &HashSet::new());
        let ids: Vec<&str> = out.spaces.iter().map(|space| space.id.as_str()).collect();
        assert_eq!(out.spaces.iter().map(|space| space.name.as_str()).collect::<Vec<_>>(), ["Home", "Work"]);
        assert_ne!(ids[0], ids[1]);
        let [("tabs", pinned), ("tabs", tabs)] = &out.batches[..] else { panic!("{:?}", out.batches) };
        // Both spaces have it, and it shows in every space.
        assert_eq!(pinned, &[json!({"url": "https://mail.test/", "title": "mail", "pinned": true})]);
        let said: Vec<_> = tabs.iter().map(|tab| (tab["title"].as_str().unwrap(), tab["group"].as_str())).collect();
        let home =
            [("loose", None), ("trip", Some("Trips")), ("kyoto", Some("Trips")), ("soup", Some("Food")), ("home-open", None)];
        assert_eq!(said[..5], home);
        assert!(tabs[..5].iter().all(|tab| tab["space"] == ids[0]) && tabs[5..].iter().all(|tab| tab["space"] == ids[1]));
    }

    #[test]
    fn folders_can_be_bookmarks_instead() {
        let known = HashSet::from(["https://mail.test/".to_owned()]);
        let out = bring([&space("Home")], Folders::Bookmarks, &known);
        let [("tabs", tabs), ("bookmarks", bookmarks)] = &out.batches[..] else { panic!("{:?}", out.batches) };
        assert_eq!(tabs.iter().map(|tab| tab["title"].as_str().unwrap()).collect::<Vec<_>>(), ["loose", "home-open"]);
        assert_eq!(bookmarks[1]["folders"], json!(["Imported from Arc", "Bookmarks Bar", "Home", "Trips", "Japan"]));
    }

    #[test]
    fn no_batch_is_too_large() {
        let long = |n: usize| ArcPage { url: format!("https://a.test/{n}/{}", "b".repeat(4000)), ..ArcPage::default() };
        let many =
            ArcSpace { open: (0..45).map(long).chain((0..45).map(|n| page(&format!("p{n}"), &[]))).collect(), ..space("Home") };
        let out = bring([&many], Folders::Groups, &HashSet::new());
        assert!(out.batches.iter().all(|(_, batch)| batch.len() <= BATCH && json!(batch).to_string().len() < 60 * 1024));
        assert_eq!(out.batches.iter().map(|(_, batch)| batch.len()).sum::<usize>(), 95);
    }

    #[test]
    fn the_words_count() {
        let said: Vec<String> =
            [(0, 3), (1, 3), (2, 3), (3, 3), (2, 2), (1, 1), (13, 13)].map(|(n, of)| bring_label(n, of)).into();
        assert_eq!(
            said,
            [
                "Pick a Space",
                "Bring One Space",
                "Bring Two Spaces",
                "Bring All Three",
                "Bring Both Spaces",
                "Bring One Space",
                "Bring All 13"
            ]
        );
        let names = |n: usize| (0..n).map(|n| format!("S{n}")).collect::<Vec<_>>();
        assert_eq!(brought_text(&names(1)), "S0 is here. Tabs load when you open them");
        assert_eq!(brought_text(&names(3)), "S0, S1 and S2 are here. Tabs load when you open them");
        assert_eq!(brought_text(&names(5)), "5 spaces from Arc are here. Tabs load when you open them");
    }
}

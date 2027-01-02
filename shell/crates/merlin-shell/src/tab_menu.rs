//! A tab's right-click menu in the sidebar and on favourite tiles
//! (`tabMenu` in `state/actions.ts`); the items and choices are
//! `merlin_state::tab_menu`'s.

use gpui::{Context, SharedString};
use merlin_protocol::Call;
use merlin_protocol::vocabulary::SplitSide;
use merlin_state::favourite_folders::{FavouriteFolder, favourite_folder_key, leave_folder, ungroup_folder};
use merlin_state::geometry::Rect;
use merlin_state::private_site_prefs::{private_session, site_prefs};
use merlin_state::spaces::SPACE_ICONS;
use merlin_state::store::GroupDialog;
use merlin_state::store::OpenFolder;
use merlin_state::tab_looks::{TabLook, with_look};
use merlin_state::tab_menu::{
    Entry, GroupChoice, SpaceChoice, TabChoice, TabMenuFacts, folder_menu as folder_entries, group_choice, group_menu,
    tab_choice, tab_menu,
};
use merlin_ui::menu::{MenuItem, show_menu};
use merlin_ui::popover::Frame;

use crate::model::WindowModel;
use crate::prefs;

pub(crate) fn menu_item(entry: Entry) -> MenuItem {
    match entry {
        Entry::Action { id, title, symbol, enabled, checked, destructive } => MenuItem::Action {
            id: id.into(),
            title: title.into(),
            enabled,
            checked,
            destructive,
            symbol: symbol.map(SharedString::from),
        },
        Entry::Submenu { title, symbol, enabled, children } => MenuItem::Submenu {
            title: title.into(),
            children: children.into_iter().map(menu_item).collect(),
            enabled,
            symbol: symbol.map(SharedString::from),
        },
        Entry::Separator => MenuItem::Separator,
    }
}

impl WindowModel {
    /// The key a favourite is kept under in folders.
    pub(crate) fn favourite_key(&self, tab_id: &str) -> Option<String> {
        let tab = self.snapshot()?.tabs.iter().find(|t| t.id == tab_id)?.clone();
        let state = self.state();
        let url = state.pinned_homes.get(tab_id).map_or(tab.url.as_str(), |home| home.url.as_str()).to_owned();
        Some(favourite_folder_key(&url, state.engine_snapshot.as_ref().and_then(|s| s.data.as_deref())))
    }

    fn with_menu_facts<T>(&self, tab_id: &str, cx: &Context<Self>, read: impl FnOnce(&TabMenuFacts<'_>) -> T) -> Option<T> {
        let snapshot = self.snapshot()?.clone();
        let state = self.state();
        let (folders, _) = self.folders(cx);
        let tab = snapshot.tabs.iter().find(|t| t.id == tab_id)?;
        let key = tab.pinned.then(|| self.favourite_key(tab_id)).flatten();
        let look = state.tab_looks.get(tab_id);
        let groups = snapshot.groups.clone().unwrap_or_default();
        // The spaces it can move to: all but its own.
        let own = tab.space.as_deref().or(state.active_space.as_deref());
        let other_spaces: Vec<SpaceChoice> = prefs::get(cx)
            .spaces
            .iter()
            .filter(|s| Some(s.id.as_str()) != own)
            .map(|s| SpaceChoice {
                id: s.id.clone(),
                name: s.name.clone(),
                symbol: SPACE_ICONS.contains(&s.icon.as_str()).then(|| s.icon.clone()),
            })
            .collect();
        let facts = TabMenuFacts {
            tabs: &snapshot.tabs,
            active_id: snapshot.active_tab_id.as_deref(),
            groups: &groups,
            home: if tab.pinned { state.pinned_homes.get(tab_id) } else { None },
            in_folder: key.is_some_and(|key| folders.iter().any(|f| f.members.contains(&key))),
            look_symbol: look.and_then(|l| l.symbol.as_deref()),
            look_named: look.is_some_and(|l| l.name.as_deref().is_some_and(|n| !n.is_empty())),
            spaces: state.active_space.is_some(),
            other_spaces: &other_spaces,
        };
        Some(read(&facts))
    }

    /// Opens the tab's menu at the pointer and does what is chosen.
    pub fn tab_menu(&mut self, tab_id: String, cx: &mut Context<Self>) {
        self.close_hover_card(cx);
        let Some(Some(items)) = self.with_menu_facts(&tab_id, cx, |facts| tab_menu(facts, &tab_id)) else { return };
        let this = cx.weak_entity();
        show_menu(
            items.into_iter().map(menu_item).collect(),
            move |choice, cx| {
                let Some(choice) = choice else { return };
                let _ = this.update(cx, |model, cx| {
                    let Some(Some(choice)) = model.with_menu_facts(&tab_id, cx, |facts| tab_choice(facts, &tab_id, &choice))
                    else {
                        return;
                    };
                    model.apply_tab_choice(tab_id.clone(), choice, cx);
                });
            },
            cx,
        );
    }

    /// The window's favourite folders, and the private session they are
    /// kept for, if any: a private window's start empty and are its own.
    pub(crate) fn folders(&self, cx: &gpui::App) -> (Vec<FavouriteFolder>, Option<String>) {
        let session = private_session(self.state().engine_snapshot.as_deref());
        (site_prefs(&prefs::get(cx), session.as_deref()).favourite_folders, session)
    }

    /// Opens a favourite folder in a pop-over under its tile at `anchor`.
    pub fn open_favourite_folder(&mut self, folder_id: String, anchor: Frame, cx: &mut Context<Self>) {
        self.close_hover_card(cx);
        self.folder_at.set(anchor);
        let anchor = Rect::new(f64::from(anchor.x), f64::from(anchor.y), f64::from(anchor.width), f64::from(anchor.height));
        self.update_state(cx, |state| {
            state.open_folder = Some(OpenFolder { folder_id, anchor });
            state.popover = None;
        });
    }

    pub fn close_favourite_folder(&mut self, cx: &mut Context<Self>) {
        if self.state().open_folder.is_some() {
            self.update_state(cx, |state| state.open_folder = None);
        }
    }

    /// A folder tile's own menu: rename it, or put its favourites back as
    /// tiles of their own.
    pub fn folder_menu(&mut self, folder_id: String, cx: &mut Context<Self>) {
        let items = folder_entries().into_iter().map(menu_item).collect();
        let this = cx.weak_entity();
        show_menu(
            items,
            move |choice, cx| {
                let _ = this.update(cx, |model, cx| match choice.as_deref() {
                    Some("rename") => model.name_group(GroupDialog::RenameFolder { folder_id: folder_id.clone() }, cx),
                    Some("ungroup") => {
                        model.close_favourite_folder(cx);
                        let (folders, session) = model.folders(cx);
                        prefs::set_favourite_folders(cx, ungroup_folder(&folders, &folder_id), session.as_deref());
                    }
                    _ => {}
                });
            },
            cx,
        );
    }

    /// Opens a tab group's menu at the pointer and does what is chosen.
    pub fn group_menu(&mut self, group_id: String, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot() else { return };
        let Some(group) = snapshot.groups.as_ref().and_then(|g| g.iter().find(|g| g.id == group_id)) else { return };
        let items = group_menu(&snapshot.tabs, group);
        let this = cx.weak_entity();
        show_menu(
            items.into_iter().map(menu_item).collect(),
            move |choice, cx| {
                let Some(choice) = choice else { return };
                let _ = this.update(cx, |model, cx| {
                    let Some(group) =
                        model.snapshot().and_then(|s| s.groups.as_ref()?.iter().find(|g| g.id == group_id).cloned())
                    else {
                        return;
                    };
                    let group_id = group.id.clone();
                    match group_choice(&group, &choice) {
                        Some(GroupChoice::Colour(color)) => {
                            model.run(Call::GroupsUpdate { group_id, title: None, color: Some(color), collapsed: None }, cx);
                        }
                        Some(GroupChoice::Collapse(collapsed)) => {
                            model.run(Call::GroupsUpdate { group_id, title: None, color: None, collapsed: Some(collapsed) }, cx);
                        }
                        Some(GroupChoice::Ungroup) => {
                            model.run(Call::GroupsUngroup { group_id }, cx);
                        }
                        Some(GroupChoice::Close) => {
                            model.run(Call::GroupsClose { group_id }, cx);
                        }
                        Some(GroupChoice::Rename) => model.name_group(GroupDialog::Rename { group_id }, cx),
                        None => {}
                    }
                });
            },
            cx,
        );
    }

    fn apply_tab_choice(&mut self, tab_id: String, choice: TabChoice, cx: &mut Context<Self>) {
        match choice {
            TabChoice::Pin(pinned) => {
                self.run(Call::TabsPin { tab_id, pinned }, cx);
            }
            TabChoice::LeaveFolder => {
                if let Some(key) = self.favourite_key(&tab_id) {
                    let (folders, session) = self.folders(cx);
                    prefs::set_favourite_folders(cx, leave_folder(&folders, &key), session.as_deref());
                }
            }
            TabChoice::UsePageTitle => self.set_tab_look(&tab_id, TabLook { name: Some(String::new()), symbol: None }, cx),
            TabChoice::Icon(symbol) => self.set_tab_look(&tab_id, TabLook { name: None, symbol: Some(symbol) }, cx),
            TabChoice::Duplicate(url) => {
                self.run(Call::TabsCreate { url: Some(url), opener: None, peek: None, background: None }, cx);
            }
            TabChoice::Bookmark => {
                self.run(Call::TabsBookmark { tab_id, bookmarked: None }, cx);
            }
            TabChoice::BackToPinnedPage => {
                self.return_to_pinned_page(tab_id, cx);
            }
            TabChoice::Reload => {
                self.reload_tab(tab_id, cx);
            }
            TabChoice::Sleep => {
                if crate::webkit::sleep_from_menu(&tab_id, cx) {
                    return;
                }
                self.run(Call::TabsSleep { tab_id }, cx);
            }
            TabChoice::KeepAwake(awake) => {
                self.run(Call::TabsKeepAwake { tab_id, awake }, cx);
            }
            TabChoice::Mute(muted) => {
                self.mute_tab(tab_id, muted, cx);
            }
            TabChoice::CopyLink => {
                if let Some(url) = self.snapshot().and_then(|s| s.tabs.iter().find(|t| t.id == tab_id).map(|t| t.url.clone())) {
                    self.copy_link(url, None, cx);
                }
            }
            TabChoice::CloseBelow(ids) | TabChoice::CloseOthers(ids) => {
                for id in ids {
                    if !self.close_tab(id, cx) {
                        break;
                    }
                }
            }
            TabChoice::Split => {
                self.run(Call::TabsSplit { tab_id, side: SplitSide::Right, beside: None }, cx);
            }
            TabChoice::Unsplit => {
                self.run(Call::TabsUnsplit { tab_id }, cx);
            }
            TabChoice::NewWindow => {
                self.run(Call::TabsDetach { tab_id }, cx);
            }
            TabChoice::Ungroup => {
                self.run(Call::TabsUngroup { tab_id }, cx);
            }
            TabChoice::MoveBefore(before_id) => {
                self.run(Call::TabsMove { tab_id, before_id }, cx);
            }
            TabChoice::Close => {
                self.close_tab(tab_id, cx);
            }
            TabChoice::Group(group_id) => {
                self.run(Call::TabsGroup { tab_id, group_id: Some(group_id), title: None }, cx);
            }
            TabChoice::Rename => self.name_group(GroupDialog::RenameTab { tab_id }, cx),
            TabChoice::NewGroup => self.name_group(GroupDialog::New { tab_id }, cx),
            TabChoice::Space(space_id) => {
                self.with_spaces(cx, |manager, facts| manager.move_tab(facts, &tab_id, &space_id));
            }
            // WebKit's site moves arrive with the WebKit pages.
            TabChoice::OpenInWebKit(_) => log::info!("{choice:?} for tab {tab_id} is not in the GPUI shell yet"),
        }
    }

    /// The name or symbol the person gives a tab.
    pub(crate) fn set_tab_look(&mut self, tab_id: &str, change: TabLook, cx: &mut Context<Self>) {
        let open: Vec<String> =
            self.state().engine_snapshot.as_ref().map(|s| s.tabs.iter().map(|t| t.id.clone()).collect()).unwrap_or_default();
        let open: Vec<&str> = open.iter().map(String::as_str).collect();
        let looks = with_look(&self.state().tab_looks, tab_id, change, &open);
        let prefs = prefs::get(cx);
        self.update_state(cx, |state| state.tab_looks = looks);
        self.refresh_overlay(&prefs, cx);
    }
}

//! Bookmarks in the sidebar, under the favourites (`bookmarks/SidebarBookmarks.tsx`):
//! the Bookmarks Bar folder, where the star saves, then Other Bookmarks as
//! a folder. Its heading folds it away; the Library has the rest. Hidden
//! when there are none.

use std::rc::Rc;

use gpui::{AnyElement, App, Context, ElementId, Entity, SharedString, Window, div, prelude::*};
use merlin_protocol::validate::Answer;
use merlin_protocol::{BookmarkItem, Call, Request};
use merlin_state::Panel;
use merlin_state::bookmarks::{
    BookmarkChoice, SIDEBAR_ROWS, bar_folders, bookmark_choice, bookmark_label, bookmark_menu, bookmark_title, page_icon_key,
    page_icon_loads,
};
use merlin_state::prefs::SimpleKey;
use merlin_theme::Role;
use merlin_theme::motion::{curve, duration};
use merlin_theme::tokens::geometry;
use merlin_ui::button::{IconButton, IconButtonSize};
use merlin_ui::favicon::PageIcon;
use merlin_ui::fold::fold;
use merlin_ui::icon::{IconSize, IconWeight, icon, turned_icon};
use merlin_ui::menu::{MenuItem, context_menu, show_menu};
use merlin_ui::motion::{use_hover_fade, use_tween};
use merlin_ui::press::Interaction;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, pt, text, theme};
use merlin_ui::tooltip::TooltipSpec;

use crate::model::WindowModel;
use crate::prefs;
use crate::rail::Rail;
use crate::sidebar::sidebar_icon;
use crate::tab_menu::menu_item;

/// Only ask history about icons near the scroll viewport. The full row
/// stays in layout and accessibility, including items scrolled out of view.
pub(crate) fn page_icon(model: &Entity<WindowModel>, url: &str, cx: &mut App) -> AnyElement {
    page_icon_slot(model, url, cx).into_any_element()
}

pub(crate) fn page_icon_slot(model: &Entity<WindowModel>, url: &str, cx: &mut App) -> PageIcon {
    let key = page_icon_key(url);
    let state = model.read(cx).state();
    let cached = state.favicons.get(&key);
    let mut icon = PageIcon::new(cached);
    if cached.is_none() && page_icon_loads(url) {
        let model = model.downgrade();
        let url = url.to_owned();
        icon = icon.on_visible(move |cx| {
            let (model, url) = (model.clone(), url.clone());
            cx.defer(move |cx| {
                let _ = model.update(cx, |model, cx| model.load_page_icon(&url, cx));
            });
        });
    }
    icon
}

#[derive(Clone, PartialEq)]
pub(crate) enum BookmarkVersion {
    Model(u64),
    Legacy(String),
}

impl WindowModel {
    /// An edit on a different page or in another window also changes the
    /// version. Older engines only report stars on open tabs.
    pub fn bar_bookmarks_due(&mut self, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot() else { return };
        let marks = match snapshot.bookmark_revision {
            Some(revision) => BookmarkVersion::Model(revision),
            None => BookmarkVersion::Legacy(
                snapshot.tabs.iter().map(|t| if t.bookmarked == Some(true) { '1' } else { '0' }).collect(),
            ),
        };
        if self.bar_marks.as_ref() != Some(&marks) {
            self.bar_marks = Some(marks);
            self.reload_bar_bookmarks(cx);
        }
    }

    pub fn check_bar_on_hover(&mut self, cx: &mut Context<Self>) {
        if self.bar_bookmarks.is_none() || matches!(self.bar_marks, Some(BookmarkVersion::Legacy(_))) {
            self.reload_bar_bookmarks(cx);
        }
    }

    /// Reads the Bookmarks Bar folder and the first other folder with anything in it.
    pub fn reload_bar_bookmarks(&mut self, cx: &mut Context<Self>) {
        let engine = self.engine().clone();
        let version = self.bar_marks.clone();
        let root = engine.request(&Request::BookmarksFolder { folder_id: None }, cx);
        cx.spawn(async move |this, cx| {
            let Ok(Answer::Bookmarks(root)) = root.await else { return };
            let (bar, other) = bar_folders(&root.items);
            let mut items = Vec::new();
            if let Some(bar) = bar {
                let Ok(answer) = this.update(cx, |_, cx| engine.request(&Request::BookmarksFolder { folder_id: Some(bar) }, cx))
                else {
                    return;
                };
                let Ok(Answer::Bookmarks(view)) = answer.await else { return };
                items = view.items;
            }
            items.extend(other);
            let _ = this.update(cx, |model, cx| {
                if model.bar_marks != version {
                    return;
                }
                if model.bar_bookmarks.as_deref() != Some(items.as_slice()) {
                    model.bar_bookmarks = Some(items.into());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Asks the history for a page's icon once; remembered even when there
    /// is none, so the row isn't asked again.
    fn load_page_icon(&mut self, url: &str, cx: &mut Context<Self>) {
        let key = page_icon_key(url);
        // Each reply redraws the view. Remaining visible slots get a
        // turn on the next frame, without a queue of obsolete scroll work.
        const MAX_IN_FLIGHT: usize = 16;
        if self.favicon_loads.len() >= MAX_IN_FLIGHT
            || self.state().favicons.contains_key(&key)
            || !self.favicon_loads.insert(key.clone())
        {
            return;
        }
        let answer = self.engine().request(&Request::FaviconsPage { url: url.to_owned() }, cx);
        cx.spawn(async move |this, cx| {
            let icon = match answer.await {
                Ok(Answer::PageIcon(icon)) => icon,
                _ => None,
            };
            let _ = this.update(cx, |model, cx| {
                model.favicon_loads.remove(&key);
                model.remember_favicon(&key, icon.as_deref().unwrap_or_default(), cx);
            });
        })
        .detach();
    }

    /// Opens a bookmark in the tab showing (⌘: a new one).
    pub fn open_bookmark(&mut self, url: String, new_tab: bool, cx: &mut Context<Self>) {
        match self.active_tab().map(|t| t.id.clone()) {
            Some(tab_id) if !new_tab => {
                if self.webkit_takes(Some(&url), false, cx) {
                    return;
                }
                self.run(Call::NavigationOpen { tab_id, text: url }, cx);
            }
            _ => {
                self.new_tab(Some(url), cx);
            }
        }
    }

    /// A bookmark's menu: open it, here or in a new tab, copy its address, or delete it.
    pub fn bookmark_menu(&mut self, item: BookmarkItem, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        show_menu(
            bookmark_menu(&item).into_iter().map(menu_item).collect(),
            move |choice, cx| {
                let Some(choice) = choice.and_then(|id| bookmark_choice(&item, &id)) else { return };
                let url = item.url.clone().unwrap_or_default();
                let _ = this.update(cx, |model, cx| match choice {
                    BookmarkChoice::Open => model.open_bookmark(url, false, cx),
                    BookmarkChoice::OpenInNewTab => model.open_bookmark(url, true, cx),
                    BookmarkChoice::CopyAddress => model.copy_link(url, None, cx),
                    BookmarkChoice::Remove => {
                        let removed = model.engine().request(&Request::BookmarksRemove { id: item.id.clone() }, cx);
                        cx.spawn(async move |this, cx| {
                            let result = removed.await;
                            let _ = this.update(cx, |model, cx| match result {
                                Ok(_) => model.reload_bar_bookmarks(cx),
                                Err(error) => model.fail(error.0, cx),
                            });
                        })
                        .detach();
                    }
                });
            },
            cx,
        );
    }

    /// A folder as a menu two levels deep; choosing a bookmark opens it.
    pub fn bookmark_folder_menu(&mut self, folder_id: String, cx: &mut Context<Self>) {
        let engine = self.engine().clone();
        cx.spawn(async move |this, cx| {
            let mut urls = Vec::new();
            let Some(items) = folder_level(&this, &engine, folder_id, 0, &mut urls, cx).await else { return };
            let _ = this.update(cx, |_, cx| {
                let this = cx.weak_entity();
                show_menu(
                    items,
                    move |choice, cx| {
                        let Some(url) = choice.and_then(|id| urls.iter().find(|(i, _)| *i == id).map(|(_, url)| url.clone()))
                        else {
                            return;
                        };
                        let _ = this.update(cx, |model, cx| model.open_bookmark(url, false, cx));
                    },
                    cx,
                );
            });
        })
        .detach();
    }
}

/// One level of a folder's menu: its bookmarks, and its folders as submenus
/// down to the second level, greyed out below that.
fn folder_level<'a>(
    this: &'a gpui::WeakEntity<WindowModel>,
    engine: &'a Rc<crate::engine::Engine>,
    folder_id: String,
    depth: usize,
    urls: &'a mut Vec<(String, String)>,
    cx: &'a mut gpui::AsyncApp,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Option<Vec<MenuItem>>> + 'a>> {
    Box::pin(async move {
        let answer =
            this.update(cx, |_, cx| engine.request(&Request::BookmarksFolder { folder_id: Some(folder_id) }, cx)).ok()?;
        let Ok(Answer::Bookmarks(view)) = answer.await else { return None };
        if view.items.is_empty() {
            return Some(vec![MenuItem::Action {
                id: "empty".into(),
                title: "Empty".into(),
                enabled: false,
                checked: false,
                destructive: false,
                symbol: None,
            }]);
        }
        let mut items = Vec::new();
        for item in view.items {
            let title = SharedString::from(bookmark_title(&item));
            if item.folder && depth < 2 {
                let children = Box::pin(folder_level(this, engine, item.id.clone(), depth + 1, urls, cx)).await?;
                items.push(MenuItem::Submenu { title, children, enabled: true, symbol: Some("folder".into()) });
            } else if item.folder {
                items.push(MenuItem::Action {
                    id: format!("folder:{}", item.id).into(),
                    title,
                    enabled: false,
                    checked: false,
                    destructive: false,
                    symbol: None,
                });
            } else {
                urls.push((item.id.clone(), item.url.clone().unwrap_or_default()));
                items.push(MenuItem::Action {
                    id: item.id.into(),
                    title,
                    enabled: true,
                    checked: false,
                    destructive: false,
                    symbol: None,
                });
            }
        }
        Some(items)
    })
}

/// The section, when Settings shows bookmarks in the sidebar and there are any.
pub fn sidebar_bookmarks(model: &Entity<WindowModel>, rail: Rail, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let prefs = prefs::get(cx);
    if !(prefs.show_bookmarks && prefs.sidebar_bookmarks) {
        return None;
    }
    model.update(cx, |model, cx| model.bar_bookmarks_due(cx));
    let items = model.read(cx).bar_bookmarks.clone().filter(|items| !items.is_empty())?;
    let theme = theme(cx);
    let folded = prefs.sidebar_bookmarks_folded;
    let more = items.len().saturating_sub(SIDEBAR_ROWS);
    let library = model.clone();
    // It rolls up under its heading, whose arrow turns with it.
    let turn = if folded { 0.0 } else { 0.25 };
    let turn = use_tween("bookmarks-arrow", turn, duration::SLOW, curve::GLIDE, theme.reduce_motion, window, cx) as f32;
    // Folded, the rows go on without their heading, which has no icon.
    let heading = div()
        .h(pt(rail.between(geometry::CONTROL_COMPACT + Space::Xs.value(), 0.0)))
        .opacity(1.0 - rail.fold)
        .overflow_hidden()
        .flex()
        .flex_row()
        .items_center()
        .pr(pt((geometry::CONTROL - geometry::ICON_BUTTON) / 2.0))
        .gap(pt(Space::Hair.value()))
        .pb(pt(Space::Xs.value()))
        .child(
            div()
                .id("bookmarks-fold")
                .role(gpui::Role::Button)
                .aria_label(SharedString::from(if folded { "Show bookmarks" } else { "Hide bookmarks" }))
                .aria_expanded(!folded)
                .flex_1()
                .h(pt(geometry::CONTROL_COMPACT))
                .pl(pt(geometry::TAB_ROW_INSET))
                .radius(Radius::Row)
                .hover(|style| style.bg(merlin_ui::style::color(theme.colors.get(Role::TabHover))))
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(Space::Xs.value()))
                .child(text("Bookmarks", TextVariant::Group, None, &theme))
                .child(turned_icon(
                    "chevron.right",
                    Role::IconSecondary,
                    IconSize::Chevron,
                    IconWeight::Medium,
                    turn,
                    &theme,
                    window,
                    cx,
                ))
                .on_click(move |_, _, cx| {
                    prefs::set(cx, SimpleKey::sidebar_bookmarks_folded, |prefs| {
                        prefs.sidebar_bookmarks_folded = !prefs.sidebar_bookmarks_folded;
                    });
                }),
        )
        .child(
            IconButton::new("bookmarks-all", "All bookmarks", "books.vertical")
                .size(IconButtonSize::Small)
                .tip(Some(TooltipSpec::new("All bookmarks").keys(["⌥", "⌘", "B"])))
                .on_click(move |_, _, cx| library.update(cx, |model, cx| model.open_panel(Panel::Bookmarks, cx))),
        );
    let reload = model.clone();
    let rows = fold("bookmarks-rows", !folded, theme.reduce_motion, window, cx, |window, cx| {
        let library = model.clone();
        div()
            .flex()
            .flex_col()
            .gap(pt(geometry::HAIRLINE))
            .children(items.iter().take(SIDEBAR_ROWS).map(|item| bookmark_row(model, item, rail, window, cx)))
            .children((more > 0).then(|| {
                let (row, interaction) =
                    row_shell("bookmarks-more", format!("{more} more bookmarks, in the Library"), rail, window, cx);
                let row = row
                    .child(sidebar_icon(icon(
                        "ellipsis",
                        Role::IconSecondary,
                        IconSize::Small,
                        IconWeight::Medium,
                        &theme,
                        window,
                        cx,
                    )))
                    .child(
                        text(format!("{more} more"), TextVariant::Body, Some(Role::TextSecondary), &theme)
                            .whitespace_nowrap()
                            .opacity(rail.names),
                    )
                    .on_click(move |_, _, cx| library.update(cx, |model, cx| model.open_panel(Panel::Bookmarks, cx)));
                interaction.wire(row, true).into_any_element()
            }))
            .into_any_element()
    });
    Some(
        div()
            .id("sidebar-bookmarks")
            .flex_none()
            // Bookmarks added elsewhere appear when the pointer comes to the section.
            .on_hover(move |over, _, cx| {
                if *over {
                    reload.update(cx, |model, cx| model.check_bar_on_hover(cx));
                }
            })
            .when(rail.fold < 1.0, |section| section.child(heading))
            .children(rows)
            .into_any_element(),
    )
}

/// A row's frame: its hover wash, its press, its label.
fn row_shell(
    id: impl Into<SharedString>,
    label: String,
    rail: Rail,
    window: &mut Window,
    cx: &mut App,
) -> (gpui::Stateful<gpui::Div>, Interaction) {
    let theme = theme(cx);
    let id = ElementId::from(id.into());
    let interaction = Interaction::of(&id, window, cx);
    let (hovered, pressed) = (interaction.hovered(cx), interaction.pressed(cx));
    let wash = use_hover_fade((id.clone(), "wash"), hovered, theme.reduce_motion, window, cx);
    let row = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(label))
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(geometry::TAB_ROW_TITLE_GAP))
        .min_h(pt(geometry::TAB_ROW))
        .pl(pt(rail.lead()))
        .pr(pt(rail.names * Space::Sm.value()))
        .overflow_hidden()
        .radius(Radius::Row)
        .child(div().absolute().inset_0().radius(Radius::Row).fill(Role::TabHover, &theme).opacity(wash as f32))
        .when(pressed, |row| row.child(div().absolute().inset_0().radius(Radius::Row).fill(Role::TabPressed, &theme)));
    (row, interaction)
}

/// A bookmark: it opens here (⌘: in a new tab); a folder opens as a menu.
fn bookmark_row(model: &Entity<WindowModel>, item: &BookmarkItem, rail: Rail, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let title = bookmark_title(item);
    let face = if item.folder {
        icon("folder", Role::IconSecondary, IconSize::Small, IconWeight::Medium, &theme, window, cx).into_any_element()
    } else {
        page_icon(model, item.url.as_deref().unwrap_or_default(), cx)
    };
    let (press, menu) = (model.clone(), model.clone());
    let (pressed_item, menu_item_) = (item.clone(), item.clone());
    let (row, interaction) = row_shell(format!("bookmark-{}", item.id), bookmark_label(item), rail, window, cx);
    let row = row
        .child(sidebar_icon(face))
        .child(text(title, TextVariant::Body, Some(Role::TabText), &theme).flex_1().min_w_0().truncate().opacity(rail.names))
        .when(rail.named() && item.folder && item.count.is_some_and(|c| c > 0.0), |row| {
            row.child(
                text(
                    format!("{}", item.count.unwrap_or_default() as u64),
                    TextVariant::Caption,
                    Some(Role::TextTertiary),
                    &theme,
                )
                .opacity(rail.names),
            )
        })
        .on_click(move |event, _, cx| {
            let new_tab = event.modifiers().platform;
            press.update(cx, |model, cx| {
                if pressed_item.folder {
                    model.bookmark_folder_menu(pressed_item.id.clone(), cx);
                } else if let Some(url) = pressed_item.url.clone() {
                    model.open_bookmark(url, new_tab, cx);
                }
            });
        });
    context_menu(interaction.wire(row, true), move |_, cx| {
        menu.update(cx, |model, cx| model.bookmark_menu(menu_item_.clone(), cx))
    })
    .into_any_element()
}

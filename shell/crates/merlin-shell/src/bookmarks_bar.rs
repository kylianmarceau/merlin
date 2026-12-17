//! The bookmarks bar over the page (`bookmarks/BookmarksBar.tsx`,
//! Settings › Appearance › Bookmarks): Chromium's Bookmarks Bar folder,
//! where the star saves, then Other Bookmarks. A bookmark opens in the
//! current tab (⌘: a new one); a folder opens as a menu. It reads the
//! folders again when the pointer comes to it, so bookmarks added
//! elsewhere appear.

use gpui::{AnyElement, App, ElementId, Entity, SharedString, Window, div, prelude::*};
use merlin_protocol::BookmarkItem;
use merlin_state::bookmarks::{bookmark_title, page_icon_key};
use merlin_state::prefs::{BarSize, BookmarksBarWhen, ShellPrefs};
use merlin_theme::Role;
use merlin_theme::tokens::{geometry, space};
use merlin_ui::favicon::PageIcon;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::menu::context_menu;
use merlin_ui::motion::use_hover_fade;
use merlin_ui::press::Interaction;
use merlin_ui::style::{Radius, TextVariant, Tokens, Weight, pt, text, theme};

use crate::model::WindowModel;

/// Whether the bar shows: always, or on the start page, when bookmarks
/// show at all; never in full screen.
pub fn shows(prefs: &ShellPrefs, on_start: bool, fullscreen: bool) -> bool {
    let when = if prefs.show_bookmarks { prefs.bookmarks_bar } else { BookmarksBarWhen::Never };
    !fullscreen && (when == BookmarksBarWhen::Always || (when == BookmarksBarWhen::NewTab && on_start))
}

pub fn bookmarks_bar(model: &Entity<WindowModel>, large: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    model.update(cx, |model, cx| model.bar_bookmarks_due(cx));
    let items = model.read(cx).bar_bookmarks.clone();
    let reload = model.clone();
    let empty = items.as_ref().is_some_and(|items| items.is_empty()).then(|| {
        text(
            "Press the bookmark in the address field, or ⌘D, and the page appears here",
            TextVariant::Label,
            Some(Role::TextTertiary),
            &theme,
        )
        .weight(Weight::Regular)
    });
    let row: Vec<AnyElement> = items.unwrap_or_default().iter().map(|item| bar_item(model, item, large, window, cx)).collect();
    div()
        .id("bookmarks-bar")
        .role(gpui::Role::Toolbar)
        .aria_label("Bookmarks")
        .h(pt(if large { geometry::BOOKMARKS_BAR_LARGE } else { geometry::BOOKMARKS_BAR }))
        .flex_none()
        .border_b(pt(geometry::HAIRLINE))
        .border_color(merlin_ui::style::color(theme.colors.get(Role::ToolbarDivider)))
        .fill(Role::ToolbarBackground, &theme)
        .on_hover(move |over, _, cx| {
            if *over {
                reload.update(cx, |model, cx| model.reload_bar_bookmarks(cx));
            }
        })
        .child(
            div()
                .id("bookmarks-bar-lane")
                .size_full()
                .overflow_x_scroll()
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(space::HAIR))
                .px(pt(space::SM))
                .children(empty)
                .children(row),
        )
        .into_any_element()
}

fn bar_item(model: &Entity<WindowModel>, item: &BookmarkItem, large: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let title = bookmark_title(item);
    let id = ElementId::Name(format!("bar-bookmark-{}", item.id).into());
    let interaction = Interaction::of(&id, window, cx);
    let (hovered, pressed) = (interaction.hovered(cx), interaction.pressed(cx));
    let wash = use_hover_fade((id.clone(), "wash"), hovered, theme.reduce_motion, window, cx);
    let face = if item.folder {
        icon("folder", Role::IconSecondary, IconSize::Small, IconWeight::Medium, &theme, window, cx).into_any_element()
    } else {
        let url = item.url.clone().unwrap_or_default();
        let key = page_icon_key(&url);
        let (icon_url, tone, known) = {
            let state = model.read(cx).state();
            (state.favicons.get(&key).cloned(), state.icon_tones.get(&key).copied(), state.favicons.contains_key(&key))
        };
        if !known {
            model.update(cx, |model, cx| model.load_page_icon(&url, cx));
        }
        PageIcon::new(icon_url, tone).into_any_element()
    };
    let (press, menu) = (model.clone(), model.clone());
    let (pressed_item, menu_item) = (item.clone(), item.clone());
    let label = if item.folder { format!("{title} folder") } else { title.clone() };
    let row = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(label))
        .relative()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(pt(space::XS + space::HAIR))
        .h(pt(if large { geometry::CONTROL } else { geometry::CONTROL_COMPACT - space::HAIR }))
        .px(pt(space::SM))
        .max_w(pt(geometry::PAGE_LINK_MAX))
        .radius(Radius::Sm)
        .child(div().absolute().inset_0().radius(Radius::Sm).fill(Role::FillHover, &theme).opacity(wash as f32))
        .when(pressed, |row| row.child(div().absolute().inset_0().radius(Radius::Sm).fill(Role::FillPressed, &theme)))
        .child(face)
        .child(
            div().min_w_0().child(
                text(title, if large { TextVariant::Body } else { TextVariant::Label }, None, &theme)
                    .weight(Weight::Regular)
                    .truncate(),
            ),
        )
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
        menu.update(cx, |model, cx| model.bookmark_menu(menu_item.clone(), cx))
    })
    .into_any_element()
}

/// The bar's height for the size setting.
pub fn large(prefs: &ShellPrefs) -> bool {
    prefs.bookmarks_bar_size == BarSize::Large
}

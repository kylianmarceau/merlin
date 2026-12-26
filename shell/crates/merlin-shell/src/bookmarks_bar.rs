//! The bookmarks bar over the page (`bookmarks/BookmarksBar.tsx`,
//! Settings › Appearance › Bookmarks): Chromium's Bookmarks Bar folder,
//! where the star saves, then Other Bookmarks. A bookmark opens in the
//! current tab (⌘: a new one); a folder opens as a menu. The sidebar
//! and the bar share the read for each bookmark model revision.

use std::rc::{Rc, Weak};

use gpui::{AnyElement, App, ElementId, Entity, SharedString, Window, div, prelude::*};
use merlin_protocol::BookmarkItem;
use merlin_state::bookmarks::{bar_range, bookmark_title};
use merlin_state::prefs::{BarSize, BookmarksBarWhen, ShellPrefs};
use merlin_theme::Role;
use merlin_theme::tokens::{geometry, space};
use merlin_ui::blend_picture::blend_page;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::menu::context_menu;
use merlin_ui::motion::use_hover_fade;
use merlin_ui::press::Interaction;
use merlin_ui::style::{Radius, TextVariant, Tokens, Weight, pt, text, text_width, theme};

use crate::model::WindowModel;
use crate::sidebar_bookmarks::page_icon;

/// Whether the bar shows: always, or on the start page, when bookmarks
/// show at all; never in full screen.
pub fn shows(prefs: &ShellPrefs, on_start: bool, fullscreen: bool) -> bool {
    let when = if prefs.show_bookmarks { prefs.bookmarks_bar } else { BookmarksBarWhen::Never };
    !fullscreen && (when == BookmarksBarWhen::Always || (when == BookmarksBarWhen::NewTab && on_start))
}

/// Cache the widths we have actually reached, without holding the old
/// bookmark model alive. An unseen suffix has a conservative width until
/// scrolled into view. Widths before the viewport stay fixed.
struct BarLayout {
    items: Weak<[BookmarkItem]>,
    large: bool,
    offsets: Vec<f32>,
}

impl BarLayout {
    fn new(items: &Rc<[BookmarkItem]>, large: bool) -> Self {
        Self { items: Rc::downgrade(items), large, offsets: vec![0.0] }
    }

    fn measure(&mut self, items: &Rc<[BookmarkItem]>, large: bool, until: f32, window: &Window) {
        if self.large != large || !self.items.ptr_eq(&Rc::downgrade(items)) {
            *self = Self::new(items, large);
        }
        let variant = if large { TextVariant::Body } else { TextVariant::Label };
        let mut x = *self.offsets.last().unwrap();
        for item in &items[self.offsets.len() - 1..] {
            if x >= until {
                break;
            }
            let face = if item.folder { IconSize::Small.points() } else { geometry::FAVICON };
            let label = text_width(&bookmark_title(item).into(), variant, window).ceil();
            let width = label + face + space::XS + space::HAIR + space::SM * 2.0;
            x += width.min(geometry::PAGE_LINK_MAX) + space::HAIR;
            self.offsets.push(x);
        }
    }
}

/// `page` is the new tab page the bar is part of.
pub fn bookmarks_bar(
    model: &Entity<WindowModel>,
    large: bool,
    page: Option<crate::chrome::PageColours>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    model.update(cx, |model, cx| model.bar_bookmarks_due(cx));
    let items = model.read(cx).bar_bookmarks.clone();
    let reload = model.clone();
    let empty = items.as_ref().is_some_and(|items| items.is_empty()).then(|| {
        text("Press ⌘D to add a bookmark here", TextVariant::Label, Some(Role::TextTertiary), &theme)
            .weight(Weight::Regular)
            .min_w_0()
            .truncate()
    });
    let items = items.unwrap_or_default();
    let scroll = window.use_keyed_state("bookmark-scroll", cx, |_, _| gpui::ScrollHandle::new()).read(cx).clone();
    let mut row = Vec::new();
    if items.len() <= 32 {
        row.extend(items.iter().map(|item| bar_item(model, item, large, None, window, cx)));
    } else {
        let viewport = f32::from(scroll.bounds().size.width);
        let viewport = if viewport > 0.0 { viewport } else { f32::from(window.viewport_size().width) };
        let offset = -f32::from(scroll.offset().x);
        let layout = window.use_keyed_state("bookmark-layout", cx, |_, _| BarLayout::new(&items, large));
        layout.update(cx, |layout, cx| {
            layout.measure(&items, large, offset + 2.0 * viewport, window);
            let x = &layout.offsets;
            let visible = bar_range(x, offset, viewport);
            let spacer = |width| div().flex_none().w(pt(width)).into_any_element();
            if visible.start > 0 {
                row.push(spacer(x[visible.start] - space::HAIR));
            }
            for i in visible.clone() {
                let width = x[i + 1] - x[i] - space::HAIR;
                row.push(bar_item(model, &items[i], large, Some(width), window, cx));
            }
            if visible.end < items.len() {
                let unmeasured = items.len() + 1 - x.len();
                let end = x.last().unwrap() + unmeasured as f32 * (geometry::PAGE_LINK_MAX + space::HAIR);
                row.push(spacer(end - x[visible.end] - space::HAIR));
            }
        });
    }
    // One sheet with the page under it, without a line between them.
    let rule = theme.colors.get(Role::ToolbarDivider).a * page.map_or(1.0, |page| 1.0 - page.shown);
    div()
        .id("bookmarks-bar")
        .min_w_0()
        .role(gpui::Role::Toolbar)
        .aria_label("Bookmarks")
        .h(pt(height(large)))
        .flex_none()
        .border_b(pt(geometry::HAIRLINE))
        .relative()
        .border_color(merlin_ui::style::color(theme.colors.get(Role::ToolbarDivider).with_alpha(rule)))
        .fill(Role::ToolbarBackground, &theme)
        .children(page.map(|page| {
            let picture = blend_page(&page.blend, page.mode, gpui::Corners::default(), cx);
            // Over the rule too.
            div().absolute().top_0().left_0().right_0().bottom(pt(-geometry::HAIRLINE)).opacity(page.shown).child(picture)
        }))
        .on_hover(move |over, _, cx| {
            if *over {
                reload.update(cx, |model, cx| model.check_bar_on_hover(cx));
            }
        })
        .child(
            div()
                .id("bookmarks-bar-lane")
                .size_full()
                .overflow_x_scroll()
                .track_scroll(&scroll)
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

fn bar_item(
    model: &Entity<WindowModel>,
    item: &BookmarkItem,
    large: bool,
    width: Option<f32>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let title = bookmark_title(item);
    let id = ElementId::Name(format!("bar-bookmark-{}", item.id).into());
    let interaction = Interaction::of(&id, window, cx);
    let (hovered, pressed) = (interaction.hovered(cx), interaction.pressed(cx));
    let wash = use_hover_fade((id.clone(), "wash"), hovered, theme.reduce_motion, window, cx);
    let face = if item.folder {
        icon("folder", Role::IconSecondary, IconSize::Small, IconWeight::Medium, &theme, window, cx).into_any_element()
    } else {
        page_icon(model, item.url.as_deref().unwrap_or_default(), cx)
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
        .when_some(width, |row, width| row.w(pt(width)))
        .radius(Radius::Sm)
        .child(div().absolute().inset_0().radius(Radius::Sm).fill(Role::FillHover, &theme).opacity(wash as f32))
        .when(pressed, |row| row.child(div().absolute().inset_0().radius(Radius::Sm).fill(Role::FillPressed, &theme)))
        .child(face)
        .child(
            text(title, if large { TextVariant::Body } else { TextVariant::Label }, None, &theme)
                .weight(Weight::Regular)
                .min_w_0()
                .truncate(),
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

/// Space reserved by the bar, including its bottom rule.
pub fn height(large: bool) -> f32 {
    if large { geometry::BOOKMARKS_BAR_LARGE } else { geometry::BOOKMARKS_BAR }
}

/// Whether to use the taller row and larger text.
pub fn large(prefs: &ShellPrefs) -> bool {
    prefs.bookmarks_bar_size == BarSize::Large
}

//! Pinned tabs as favourite tiles above the tab list
//! (`tabs/FavouriteGrid.tsx`, `FavouriteTile` and `FolderTile` in
//! `tabs/TabRow.tsx`). They share the sidebar's width, up to four
//! across. A tile lights almost to white under the pointer, deeper while
//! pressed, and the chosen one takes its site's colour with a ring of it.
//! Dragging tiles, and opening folders, come with the sidebar's drags.

use std::sync::Arc;

use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, Window, div, prelude::FluentBuilder,
};
use merlin_protocol::Tab;
use merlin_state::favourite_folders::{GridItem, favourite_folder_key, grid_items};
use merlin_state::favourite_grid::{GridZone, columns_for, tile_width};
use merlin_state::pinned::away_from_home;
use merlin_state::prefs::TabGlow;
use merlin_state::store::CardSide;
use merlin_state::unread::{Unread, unread_in, unread_label};
use merlin_theme::chrome::{pinned_tile_ring, pinned_tile_tint};
use merlin_theme::tokens::geometry;
use merlin_theme::{Mode, Role, Theme};
use merlin_ui::button::frame_probe;
use merlin_ui::favicon::Favicon;
use merlin_ui::menu::context_menu;
use merlin_ui::popover::Frame;
use merlin_ui::press::Interaction;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, color, pt, text, theme};
use merlin_ui::surface::{Elevation, Panel};

use crate::hover_card::with_hover_card;
use crate::model::WindowModel;

/// The gap between favourite tiles.
pub const TILE_GAP: f32 = Space::Xs.value() + Space::Hair.value();

/// The tiles, or `None` with no pinned tabs.
pub fn favourite_grid(model: &Entity<WindowModel>, width: f32, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let prefs = crate::prefs::get(cx);
    let state = model.read(cx);
    let snapshot = state.snapshot()?.clone();
    let pinned: Vec<Arc<Tab>> = snapshot.tabs.iter().filter(|t| t.pinned).cloned().collect();
    // A row dragged up over the favourites shows as the tile it would be, in the slot it would take.
    let incoming = state
        .state()
        .pin_drop
        .clone()
        .and_then(|(id, at)| Some((snapshot.tabs.iter().find(|t| t.id == id && !t.pinned)?.clone(), at)));
    if pinned.is_empty() && incoming.is_none() {
        return None;
    }
    let homes = state.state().pinned_homes.clone();
    let data = state.state().engine_snapshot.as_ref().and_then(|s| s.data.clone());
    let (folders, _) = state.folders(cx);
    let items = grid_items(
        &pinned,
        |t| favourite_folder_key(homes.get(&t.id).map_or(t.url.as_str(), |h| h.url.as_str()), data.as_deref()),
        &folders,
    );
    let mut items = items;
    if let Some((tab, at)) = incoming {
        items.insert(at.min(items.len()), GridItem::Tab { id: tab.id.clone(), tab });
    }
    let columns = columns_for(items.len(), prefs.adaptive_favorites.then_some(f64::from(width)));
    let tile = tile_width(f64::from(width), columns, f64::from(TILE_GAP)) as f32;
    let active = snapshot.active_tab_id.clone();
    let tiles: Vec<AnyElement> = items
        .into_iter()
        .map(|item| match item {
            GridItem::Tab { tab, .. } => {
                let away = away_from_home(&tab, homes.get(&tab.id));
                favourite_tile(
                    model,
                    &tab,
                    active.as_deref() == Some(tab.id.as_str()),
                    away,
                    tile,
                    prefs.selected_tab_glow,
                    window,
                    cx,
                )
            }
            GridItem::Folder { id, tabs, .. } => {
                let chosen = tabs.iter().find(|t| active.as_deref() == Some(t.id.as_str())).cloned();
                folder_tile(model, &id, &tabs, chosen.as_ref(), tile, window, cx)
            }
        })
        .collect();
    Some(
        div()
            .relative()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(pt(TILE_GAP))
            .children(tiles)
            .child(zone_probe(model, |frame| frame))
            .into_any_element(),
    )
}

/// Reports where the favourite tiles are, so a row dragged up over them is
/// pinned into the slot under it; `place` turns the frame measured into the
/// zone (with no tiles, the band just above the list). It is measured
/// when no tab is being dragged, so it stays put through a drag.
pub fn zone_probe(model: &Entity<WindowModel>, place: fn(Frame) -> Frame) -> impl IntoElement {
    let model = model.clone();
    frame_probe(std::rc::Rc::new(move |frame: Frame, _: &mut Window, cx: &mut App| {
        let frame = place(frame);
        let adaptive = crate::prefs::get(cx).adaptive_favorites;
        let zone = GridZone {
            x: frame.x.into(),
            y: frame.y.into(),
            width: frame.width.into(),
            height: frame.height.into(),
            gap: TILE_GAP.into(),
            tile_height: geometry::FAVOURITE.into(),
            adaptive,
        };
        // Held while a tab is dragged: the tile it would become pushes the list down.
        let state = model.read(cx).state();
        if state.tab_drag.is_none() && state.favourite_zone != Some(zone) {
            model.update(cx, |model, cx| model.update_state(cx, |state| state.favourite_zone = Some(zone)));
        }
    }))
}

/// The tile's fill at rest, lit or pressed; none for the chosen tile, whose card shows.
fn tile_fill(chosen: bool, hovered: bool, pressed: bool) -> Role {
    if chosen {
        Role::FillTransparent
    } else if pressed {
        Role::TilePinnedPressed
    } else if hovered {
        Role::TilePinnedHover
    } else {
        Role::TilePinned
    }
}

/// The chosen tile's tint and ring in its site's colour.
fn site_marks(site: Option<&str>, theme: &Theme) -> Vec<AnyElement> {
    let dark = theme.mode == Mode::Dark;
    let cover = || div().absolute().inset_0().radius(Radius::Tile);
    let tint = pinned_tile_tint(site, dark).map(|tint| cover().bg(color(tint)).into_any_element());
    let ring = pinned_tile_ring(site, dark)
        .map(|ring| cover().border(pt(geometry::TILE_RING)).border_color(color(ring)).into_any_element());
    tint.into_iter().chain(ring).collect()
}

fn glow(glow: TabGlow) -> Elevation {
    match glow {
        TabGlow::Full => Elevation::TabGlow,
        TabGlow::Soft => Elevation::Tab,
        TabGlow::Off => Elevation::None,
    }
}

/// A favourite's unread count, red as a dock badge, at its icon's corner;
/// a dot when the title says only that something is unread.
fn unread_badge(unread: Unread, at: f32, theme: &Theme) -> AnyElement {
    let dot = unread == Unread::Dot;
    let size = if dot { geometry::DOT } else { geometry::UNREAD_BADGE };
    div()
        .absolute()
        .top(pt(-size / 2.0))
        .left(pt(at - size / 2.0))
        .min_w(pt(size))
        .h(pt(size))
        .radius(Radius::Pill)
        .when(!dot, |badge| badge.px(pt(Space::Xs.value() - Space::Hair.value())))
        .flex()
        .items_center()
        .justify_center()
        .fill(Role::UnreadBadge, theme)
        .when_some(if let Unread::Count(n) = unread { Some(n) } else { None }, |badge, n| {
            badge.child(text(unread_label(n), TextVariant::Micro, Some(Role::TextOnUnread), theme).weight(Weight::Semibold))
        })
        .into_any_element()
}

#[allow(clippy::too_many_arguments, reason = "a tile's facts, each read once")]
fn favourite_tile(
    model: &Entity<WindowModel>,
    tab: &Arc<Tab>,
    active: bool,
    away: bool,
    width: f32,
    selected_glow: TabGlow,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let id = ElementId::from(SharedString::from(format!("favourite-{}", tab.id)));
    let interaction = Interaction::of(&id, window, cx);
    let (hovered, pressed) = (interaction.hovered(cx), interaction.pressed(cx));
    let (url, tone) = {
        let state = model.read(cx).state();
        let key = tab.favicon.as_deref().unwrap_or_default();
        (state.favicons.get(key).cloned(), state.icon_tones.get(key).copied())
    };
    let unread = unread_in(Some(&tab.title));
    let (press, tab_id) = (model.clone(), tab.id.clone());
    let tile = div()
        .id(id)
        .relative()
        .w(pt(width))
        .h(pt(geometry::FAVOURITE))
        .radius(Radius::Tile)
        .flex()
        .items_center()
        .justify_center()
        .fill(tile_fill(active, hovered, pressed), &theme)
        .when(active, |tile| {
            tile.child(
                Panel::new()
                    .fill(Role::TilePinnedActive)
                    .radius(Radius::Tile)
                    .elevation(glow(selected_glow))
                    .border(Some(Role::TabActiveBorder))
                    .absolute()
                    .inset_0(),
            )
            .children(site_marks(tab.color.as_deref(), &theme))
        })
        .child(
            div()
                .relative()
                .child(Favicon::new(tab.clone(), url, tone).large(true).busy(tab.loading && !active).badges(true))
                .children(unread.map(|unread| unread_badge(unread, geometry::ICON_LARGE, &theme))),
        )
        // A tile that has left its pinned page says so with a dot under the icon.
        .when(away, |tile| {
            tile.child(
                div()
                    .absolute()
                    .bottom(pt(Space::Xs.value()))
                    .size(pt(Space::Xs.value()))
                    .radius(Radius::Pill)
                    .fill(Role::IconSecondary, &theme),
            )
        })
        // Pressing a tile that has wandered off its pinned page twice takes it back, as in Arc.
        .on_click(move |_, _, cx| {
            press.update(cx, |model, cx| {
                if active && away {
                    model.return_to_pinned_page(tab_id.clone(), cx);
                } else {
                    model.activate_tab(tab_id.clone(), cx);
                }
            });
        });
    let (menu_model, menu_tab) = (model.clone(), tab.id.clone());
    let tile = context_menu(interaction.wire(tile, true), move |_, cx| {
        menu_model.update(cx, |model, cx| model.tab_menu(menu_tab.clone(), cx));
    });
    with_hover_card(tile.into_any_element(), model, &tab.id, CardSide::Below, 0.0, window, cx).into_any_element()
}

#[allow(clippy::too_many_arguments, reason = "a tile's facts, each read once")]
fn folder_tile(
    model: &Entity<WindowModel>,
    id: &str,
    tabs: &[Arc<Tab>],
    chosen: Option<&Arc<Tab>>,
    width: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let element_id = ElementId::from(SharedString::from(format!("folder-{id}")));
    let interaction = Interaction::of(&element_id, window, cx);
    let (hovered, pressed) = (interaction.hovered(cx), interaction.pressed(cx));
    let grid = geometry::FAVICON * 2.0 + Space::Hair.value();
    let counts: Vec<Option<Unread>> = tabs.iter().map(|t| unread_in(Some(&t.title))).collect();
    let total: u32 = counts.iter().map(|u| if let Some(Unread::Count(n)) = u { *n } else { 0 }).sum();
    let unread = if total > 0 { Some(Unread::Count(total)) } else { counts.contains(&Some(Unread::Dot)).then_some(Unread::Dot) };
    let icons: Vec<AnyElement> = tabs
        .iter()
        .take(4)
        .map(|tab| {
            let state = model.read(cx).state();
            let key = tab.favicon.as_deref().unwrap_or_default();
            Favicon::new(tab.clone(), state.favicons.get(key).cloned(), state.icon_tones.get(key).copied()).into_any_element()
        })
        .collect();
    let tile = div()
        .id(element_id)
        .relative()
        .w(pt(width))
        .h(pt(geometry::FAVOURITE))
        .radius(Radius::Tile)
        .flex()
        .items_center()
        .justify_center()
        .fill(tile_fill(chosen.is_some(), hovered, pressed), &theme)
        .when_some(chosen, |tile, chosen| {
            tile.child(
                Panel::new()
                    .fill(Role::TilePinnedActive)
                    .radius(Radius::Tile)
                    .elevation(Elevation::Tab)
                    .border(Some(Role::TabActiveBorder))
                    .absolute()
                    .inset_0(),
            )
            .children(site_marks(chosen.color.as_deref(), &theme))
        })
        .child(
            div()
                .relative()
                .child(div().w(pt(grid)).flex().flex_row().flex_wrap().gap(pt(Space::Hair.value())).children(icons))
                .children(unread.map(|unread| unread_badge(unread, grid, &theme))),
        );
    let (menu_model, folder) = (model.clone(), id.to_owned());
    context_menu(interaction.wire(tile, true), move |_, cx| {
        menu_model.update(cx, |model, cx| {
            model.close_hover_card(cx);
            model.folder_menu(folder.clone(), cx);
        });
    })
    .into_any_element()
}

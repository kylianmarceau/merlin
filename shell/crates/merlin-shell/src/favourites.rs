//! Pinned tabs as favourite tiles above the tab list
//! (`tabs/FavouriteGrid.tsx`, `FavouriteTile` and `FolderTile` in
//! `tabs/TabRow.tsx`). They share the sidebar's width, up to four
//! across. Each tile has its own translucent face. The current one
//! takes its site's colour, or the theme accent when there is none.
//! A tile is dragged to move it, or onto another to make a folder
//! (`tile_drag`); a folder opens in a pop-over under its tile.

use std::collections::HashSet;
use std::sync::Arc;

use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, linear_color_stop, linear_gradient, prelude::FluentBuilder,
};
use merlin_protocol::Tab;
use merlin_state::favourite_folders::{GridItem, favourite_folder_key, folder_title, grid_items};
use merlin_state::favourite_grid::{GridShape, GridZone, grid_height, tile_width};
use merlin_state::format::tab_title;
use merlin_state::pinned::away_from_home;
use merlin_state::prefs::TabGlow;
use merlin_state::store::CardSide;
use merlin_state::unread::{Unread, unread_in, unread_label};
use merlin_theme::chrome::{glass_pin_tint, pinned_tile_ring, pinned_tile_tint};
use merlin_theme::motion::spring;
use merlin_theme::tokens::{geometry, radius, shadow};
use merlin_theme::{Rgba, Role, Theme};
use merlin_ui::button::frame_probe;
use merlin_ui::favicon::Favicon;
use merlin_ui::menu::context_menu;
use merlin_ui::motion::{use_arrival, use_spring};
use merlin_ui::popover::{Frame, Placement, Popover};
use merlin_ui::press::Interaction;
use merlin_ui::rows::row_state;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, color, pt, text, theme};
use merlin_ui::surface::{Elevation, Level, Panel, control_plate, inset_control_plate, layer, shadow_of};

use crate::hover_card::with_hover_card;
use crate::model::WindowModel;

/// The gap between favourite tiles.
pub const TILE_GAP: f32 = Space::Xs.value() + Space::Hair.value();

/// The tiles, or `None` with no pinned tabs.
pub fn favourite_grid(
    model: &Entity<WindowModel>,
    width: f32,
    scroll: &gpui::ScrollHandle,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let prefs = crate::prefs::get(cx);
    // Tiles there when the grid first showed don't pop; a tab pinned since
    // does, the first one too: the grid keeps what it has shown while empty.
    let known = window.use_keyed_state("favourite-grid-known", cx, |_, _| None::<HashSet<String>>);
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
        known.update(cx, |seen, _| {
            seen.get_or_insert_with(HashSet::new);
        });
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
    let ids: Vec<String> = items.iter().map(|i| i.id().to_owned()).collect();
    let (mut order, moving, merge) = {
        let model = model.read(cx);
        (model.tile_order(&ids), model.tile_drags.moving.clone(), model.tile_drags.merge.clone())
    };
    if let Some((_, at)) = &incoming {
        order.insert((*at).min(order.len()), INCOMING.to_owned());
    }
    let count = order.len().max(1);
    let shape = GridShape::new(count, width.into(), geometry::FAVOURITE.into(), TILE_GAP.into(), prefs.adaptive_favorites);
    let tile = shape.tile.0 as f32;
    let slots: Arc<[String]> = items
        .iter()
        .map(|item| match item {
            GridItem::Tab { tab, .. } => tab.id.clone(),
            GridItem::Folder { tabs, .. } => tabs[0].id.clone(),
        })
        .collect();
    model.update(cx, |model, _| model.tile_grid(items.clone(), shape));
    let active = snapshot.active_tab_id.clone();
    // Width changes take effect in one frame. Keep tile origins in sync
    // with the new widths when the sidebar or the column count changes.
    let previous = window.use_keyed_state("favourite-grid-shape", cx, |_, _| shape);
    let resized = previous.update(cx, |last, _| std::mem::replace(last, shape) != shape);
    let reduce = theme(cx).reduce_motion || resized;
    let fresh = {
        let seen = known.read(cx);
        let fresh: HashSet<String> =
            order.iter().filter(|id| seen.as_ref().is_some_and(|seen| !seen.contains(id.as_str()))).cloned().collect();
        fresh
    };
    known.update(cx, |seen, _| seen.get_or_insert_with(HashSet::new).extend(order.iter().cloned()));
    let mut cells: Vec<AnyElement> = Vec::new();
    for (index, id) in order.iter().enumerate() {
        if id == INCOMING {
            let Some((tab, _)) = &incoming else { continue };
            let content = incoming_tile(model, tab, cx);
            let marks = Marks { fresh: fresh.contains(id), ..Marks::default() };
            cells.push(cell(id, index, None, marks, shape, content, reduce, window, cx));
            continue;
        }
        let Some(item) = items.iter().find(|i| i.id() == id) else { continue };
        let ring = merge.as_deref() == Some(id.as_str());
        let (content, selected) = match item {
            GridItem::Tab { tab, .. } => {
                let away = away_from_home(tab, homes.get(&tab.id));
                let chosen = active.as_deref() == Some(tab.id.as_str());
                (favourite_tile(model, tab, chosen, away, tile, PinLayout::Sidebar, window, cx), chosen)
            }
            // The folder's own ID, not its slot's, which its menu and pop-over go by.
            GridItem::Folder { folder, tabs, .. } => {
                let chosen = tabs.iter().find(|t| active.as_deref() == Some(t.id.as_str())).cloned();
                (folder_tile(model, folder, tabs, chosen.as_ref(), tile, window, cx), chosen.is_some())
            }
        };
        // Scroll to the destination slot, independent of the tile's
        // spring and of any pointer drag underway.
        if selected && moving.is_none() && incoming.is_none() {
            let (_, y) = shape.origin(index);
            cells.push(
                div()
                    .absolute()
                    .top(pt(y as f32))
                    .w_full()
                    .h(pt(geometry::FAVOURITE))
                    .child(crate::sidebar::reveal_selection("sidebar-active-tile", id, scroll, window, cx))
                    .into_any_element(),
            );
        }
        let dragged = moving.as_ref().filter(|m| m.id == *id);
        let slot = dragged.map_or(index, |m| m.from);
        let offset = dragged.map(|m| (m.dx, m.dy));
        let solid = dragged.is_some() && merge.is_some();
        let marks = Marks { lifted: dragged.is_some(), solid, ring, fresh: fresh.contains(id) };
        cells.push(cell(id, slot, offset, marks, shape, content, reduce, window, cx));
    }
    let height = grid_height(count, shape.tile.1, shape.gap, shape.columns) as f32;
    Some(
        div()
            .relative()
            .flex_none()
            .h(pt(height))
            .children(cells)
            .child(crate::tile_drag::tile_follow(model, window, cx))
            .child(grid_probe(model, slots, |frame| frame))
            .into_any_element(),
    )
}

/// The slot a row dragged in from the list would take.
const INCOMING: &str = "incoming";

/// How a slot's tile is drawn.
#[derive(Clone, Copy, Default)]
struct Marks {
    /// Dragged: it casts a shadow, solid while it rests on another tile.
    lifted: bool,
    solid: bool,
    /// Another tile rests on this one.
    ring: bool,
    /// New since the grid first showed: it pops in.
    fresh: bool,
}

/// One slot of the grid. Its tile springs to the slot when the tiles
/// reflow, and follows the pointer, lifted, while it is dragged.
#[allow(clippy::too_many_arguments, reason = "a slot's facts, each read once")]
fn cell(
    id: &str,
    index: usize,
    offset: Option<(f32, f32)>,
    marks: Marks,
    shape: GridShape,
    content: AnyElement,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let (x, y) = shape.origin(index);
    let (dx, dy) = offset.unwrap_or_default();
    let key = ElementId::from(SharedString::from(format!("tile-cell-{id}")));
    // A lifted tile follows the pointer at once; the others spring.
    let follow = reduce || offset.is_some();
    let x = use_spring((key.clone(), "x"), spring::SNAPPY, x + f64::from(dx), follow, window, cx) as f32;
    let y = use_spring((key.clone(), "y"), spring::SNAPPY, y + f64::from(dy), follow, window, cx) as f32;
    let arrival = use_arrival((key, "arrival"), marks.fresh, reduce, window, cx) as f32;
    let Marks { lifted, solid, ring, .. } = marks;
    let cell = div()
        .absolute()
        .left(pt(x))
        .top(pt(y))
        .w(pt(shape.tile.0 as f32))
        .h(pt(shape.tile.1 as f32))
        .when(arrival != 1.0, |cell| cell.scale(arrival))
        // A lifted tile casts a shadow; like a row, it holds its size rather than scaling.
        .when(lifted, |cell| {
            cell.child(
                Panel::new()
                    .fill(if solid { Role::SurfacePopoverSolid } else { Role::TilePinnedHover })
                    .radius(Radius::Tile)
                    .elevation(Elevation::Menu)
                    .absolute()
                    .inset_0(),
            )
        })
        .child(content)
        // A dragged tile rests on this one: letting go makes a folder of the two.
        .when(ring, |cell| {
            let ring = geometry::TILE_RING;
            cell.child(
                div()
                    .absolute()
                    .inset_0()
                    .radius(Radius::Tile)
                    .border(pt(ring))
                    .border_color(color(theme.colors.get(Role::Accent))),
            )
        });
    if lifted { gpui::deferred(cell).with_priority(1).into_any_element() } else { cell.into_any_element() }
}

/// Where a tab dragged in from the list will be pinned: an outlined tile
/// with its icon.
fn incoming_tile(model: &Entity<WindowModel>, tab: &Arc<Tab>, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let (url, tone) = {
        let state = model.read(cx).state();
        let key = tab.favicon.as_deref().unwrap_or_default();
        (state.favicons.get(key).cloned(), state.icon_tones.get(key).copied())
    };
    div()
        .size_full()
        .radius(Radius::Tile)
        .border_dashed()
        .border(pt(geometry::DROP_ZONE_DASH))
        .border_color(color(theme.colors.get(Role::DropZoneDash)))
        .fill(Role::TilePinned, &theme)
        .flex()
        .items_center()
        .justify_center()
        .child(Favicon::new(tab.clone(), url, tone))
        .into_any_element()
}

/// Reports where the favourite tiles are, so a row dragged up over them is
/// pinned into the slot under it; `place` turns the frame measured into the
/// zone (with no tiles, the band just above the list). It is measured
/// when no tab is being dragged, so it stays put through a drag.
pub fn zone_probe(model: &Entity<WindowModel>, place: impl Fn(Frame) -> Frame + 'static) -> impl IntoElement {
    grid_probe(model, Arc::default(), place)
}

fn grid_probe(model: &Entity<WindowModel>, slots: Arc<[String]>, place: impl Fn(Frame) -> Frame + 'static) -> impl IntoElement {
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
            slots: slots.clone(),
        };
        // Held while a tab is dragged: the tile it would become pushes the list down.
        let state = model.read(cx).state();
        if state.tab_drag.is_none() && state.favourite_zone.as_ref() != Some(&zone) {
            model.update(cx, |model, cx| model.update_state(cx, |state| state.favourite_zone = Some(zone)));
        }
    }))
}

/// Both layouts share the same tint, rim and glow. The compact inset
/// in the top strip leaves the full cell available for clicks and drags.
pub(super) enum PinLayout {
    Sidebar,
    Strip,
    /// Inside an open folder the popover supplies the glass.
    Folder,
}

impl PinLayout {
    pub(super) fn face(
        self,
        chosen: Option<&Tab>,
        hovered: bool,
        pressed: bool,
        glow: TabGlow,
        theme: &Theme,
    ) -> impl IntoElement {
        let (corner, ring) = match self {
            Self::Sidebar | Self::Folder => (radius::TILE, geometry::FAVOURITE_RING),
            Self::Strip => (radius::TAB - geometry::STRIP_PIN_INSET, geometry::STRIP_PIN_RING),
        };
        let fill = if pressed {
            Role::TilePinnedPressed
        } else if chosen.is_some() {
            Role::TilePinnedActive
        } else if hovered {
            Role::TilePinnedHover
        } else {
            Role::TilePinned
        };
        let frame = || div().absolute().inset_0().rounded(pt(corner));
        if theme.glass.on {
            // Groups are scoped to a native window. A strip has its own shared dock
            // and adds a separate inset plate only to the pin being interacted with.
            const GRID: u64 = u64::from_be_bytes(*b"merlpins");
            let state = row_state(hovered, pressed, chosen.is_some());
            let plate = match self {
                Self::Sidebar => frame().child(control_plate(corner, state, Some(GRID), theme)),
                Self::Strip => frame().child(inset_control_plate(corner, state, theme)),
                Self::Folder => frame().fill(fill, theme),
            };
            let Some(tab) = chosen else { return plate };
            let site = tab.color.as_deref();
            let dark = theme.dark();
            let accent = theme.colors.accent;
            let source = site.and_then(Rgba::parse_opaque_hex).unwrap_or(accent);
            let tint = glass_pin_tint(source, dark);
            let rim = pinned_tile_ring(site, dark).unwrap_or(accent);
            let sheen = Rgba::WHITE.with_alpha(if dark { 0.12 } else { 0.4 });
            let halo = match glow {
                TabGlow::Full => shadow::FAVOURITE_GLOW,
                TabGlow::Soft => shadow::TAB,
                TabGlow::Off => shadow::NONE,
            };
            return plate
                .shadow(shadow_of(halo, rim, false))
                .shadow_outside_only()
                .child(frame().bg(color(tint)))
                .child(frame().bg(linear_gradient(
                    180.0,
                    linear_color_stop(color(sheen), 0.0),
                    linear_color_stop(color(sheen.with_alpha(0.0)), 0.6),
                )))
                .child(frame().border(pt(geometry::STRIP_PIN_RING)).border_color(color(rim)));
        }
        let idle = theme.colors.border_strong;
        let mut rim = if hovered || pressed { idle.with_alpha(idle.a * 1.65) } else { idle };
        let mut width = geometry::FAVOURITE_RIM;
        let mut shadows = shadow_of(shadow::FAVOURITE, theme.colors.shadow_color, false);
        shadows.extend(shadow_of(shadow::FAVOURITE_GLINT, Rgba::WHITE, false).into_iter().map(|shadow| shadow.inset()));
        let wash = chosen.map(|tab| {
            let site = tab.color.as_deref();
            let dark = theme.dark();
            let accent = theme.colors.accent;
            let tint = pinned_tile_tint(site, dark).unwrap_or(accent.with_alpha(if dark { 0.3 } else { 0.2 }));
            rim = pinned_tile_ring(site, dark).unwrap_or(accent);
            width = ring;
            let halo = match glow {
                TabGlow::Full => shadow::FAVOURITE_GLOW,
                TabGlow::Soft => shadow::TAB,
                TabGlow::Off => shadow::NONE,
            };
            shadows.extend(shadow_of(halo, rim, false));
            frame().bg(linear_gradient(
                180.0,
                linear_color_stop(color(tint.with_alpha(tint.a * 0.3)), 0.0),
                linear_color_stop(color(tint), 1.0),
            ))
        });
        frame()
            .fill(fill, theme)
            .shadow(shadows)
            .shadow_outside_only()
            .children(wash)
            .child(frame().border(pt(width)).border_color(color(rim)))
    }
}

/// A count at the tile's corner leaves the centred icon unobstructed.
fn unread_badge(unread: Unread, theme: &Theme) -> AnyElement {
    let dot = unread == Unread::Dot;
    let size = if dot { geometry::DOT } else { geometry::UNREAD_BADGE };
    div()
        .absolute()
        .top(pt(geometry::UNREAD_BADGE_INSET))
        .right(pt(Space::Xs.value()))
        .whitespace_nowrap()
        .min_w(pt(size))
        .h(pt(size))
        .radius(Radius::Pill)
        .when(!dot, |badge| badge.px(pt(geometry::UNREAD_BADGE_INSET)))
        .flex()
        .items_center()
        .justify_center()
        .fill(Role::UnreadBadge, theme)
        .when_some(if let Unread::Count(n) = unread { Some(n) } else { None }, |badge, n| {
            badge.child(
                text(unread_label(n), TextVariant::Micro, Some(Role::TextOnUnread), theme)
                    .weight(Weight::Semibold)
                    .text_size(pt(geometry::UNREAD_BADGE_TYPE))
                    .line_height(pt(geometry::UNREAD_BADGE)),
            )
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
    layout: PinLayout,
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
    let (lift, lift_id) = (model.clone(), tab.id.clone());
    let tile = div()
        .id(id)
        .relative()
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(tab_title(tab, "New Tab")))
        .aria_selected(active)
        .w(pt(width))
        .h(pt(geometry::FAVOURITE))
        .radius(Radius::Tile)
        .flex()
        .items_center()
        .justify_center()
        .child(layout.face(active.then_some(tab.as_ref()), hovered, pressed, crate::prefs::get(cx).selected_tab_glow, &theme))
        .child(Favicon::new(tab.clone(), url, tone).busy(tab.loading && !active).badges(true))
        .children(unread.map(|unread| unread_badge(unread, &theme)))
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
                if model.take_tile_click() {
                    return;
                }
                model.close_hover_card(cx);
                model.close_favourite_folder(cx);
                if active && away {
                    model.return_to_pinned_page(tab_id.clone(), cx);
                } else {
                    model.activate_tab(tab_id.clone(), cx);
                }
            });
        });
    let (menu_model, menu_tab) = (model.clone(), tab.id.clone());
    let tile = interaction
        .wire(tile, true)
        // Held and moved, the tile is dragged instead (`tile_drag`). After
        // `wire`, whose press goes no further, so this one comes first.
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            let (x, y) = (f32::from(event.position.x), f32::from(event.position.y));
            lift.update(cx, |model, cx| {
                model.press_tile(lift_id.clone(), x, y);
                // Drawn again so the grid follows the pointer from here.
                cx.notify();
            });
        });
    let tile = context_menu(tile, move |_, cx| {
        menu_model.update(cx, |model, cx| model.tab_menu(menu_tab.clone(), cx));
    });
    with_hover_card(tile.into_any_element(), model, &tab.id, CardSide::Below, 0.0, window, cx).into_any_element()
}

#[allow(clippy::too_many_arguments, reason = "a tile's facts, each read once")]
fn folder_tile(
    model: &Entity<WindowModel>,
    folder: &merlin_state::favourite_folders::FavouriteFolder,
    tabs: &[Arc<Tab>],
    chosen: Option<&Arc<Tab>>,
    width: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let id = &folder.id;
    let name = folder_title(folder, tabs.len());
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
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(format!("{} folder", name)))
        .aria_selected(chosen.is_some())
        .relative()
        .w(pt(width))
        .h(pt(geometry::FAVOURITE))
        .radius(Radius::Tile)
        .flex()
        .items_center()
        .justify_center()
        .child(PinLayout::Sidebar.face(
            chosen.map(Arc::as_ref),
            hovered,
            pressed,
            crate::prefs::get(cx).selected_tab_glow,
            &theme,
        ))
        .child(div().w(pt(grid)).flex().flex_row().flex_wrap().gap(pt(Space::Hair.value())).children(icons))
        .children(unread.map(|unread| unread_badge(unread, &theme)));
    // Where the tile is, for the pop-over to open under.
    let frame = window.use_keyed_state(SharedString::from(format!("folder-frame-{id}")), cx, |_, _| Frame::default());
    let (seen, opened) = (frame.clone(), frame);
    let (open_model, open_id) = (model.clone(), id.to_owned());
    let tile = tile
        .child(frame_probe(std::rc::Rc::new(move |at: Frame, _: &mut Window, cx: &mut App| {
            seen.update(cx, |frame, _| *frame = at);
        })))
        .on_click(move |_, _, cx| {
            let anchor = *opened.read(cx);
            open_model.update(cx, |model, cx| model.open_favourite_folder(open_id.clone(), anchor, cx));
        });
    let (menu_model, folder) = (model.clone(), id.to_owned());
    context_menu(interaction.wire(tile, true), move |_, cx| {
        menu_model.update(cx, |model, cx| {
            model.close_hover_card(cx);
            model.folder_menu(folder.clone(), cx);
        });
    })
    .into_any_element()
}

/// The most tiles across an open folder.
const FOLDER_COLUMNS: usize = 3;

/// A favourite folder opened under its tile (`tabs/FolderPopover.tsx`), as
/// in Ardia: its name, then its tiles, which work as they do in the grid
/// (press, hover card, menu with Remove from Folder). Choosing one of its
/// tabs closes it; so does ungrouping it, or its going down to one tab.
pub fn folder_popover(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> AnyElement {
    let (open, bounds, item, active) = {
        let model = model.read(cx);
        let state = model.state();
        let open = state.open_folder.clone();
        let bounds = (state.window_size.0 as f32, state.window_size.1 as f32);
        let active = model.snapshot().and_then(|s| s.active_tab_id.clone());
        let item = open.as_ref().and_then(|open| {
            let snapshot = model.snapshot()?;
            let pinned: Vec<Arc<Tab>> = snapshot.tabs.iter().filter(|t| t.pinned).cloned().collect();
            let data = state.engine_snapshot.as_ref().and_then(|s| s.data.clone());
            let (folders, _) = model.folders(cx);
            let homes = &state.pinned_homes;
            grid_items(
                &pinned,
                |t| favourite_folder_key(homes.get(&t.id).map_or(t.url.as_str(), |h| h.url.as_str()), data.as_deref()),
                &folders,
            )
            .into_iter()
            .find_map(|item| match item {
                GridItem::Folder { folder, tabs, .. } if folder.id == open.folder_id => Some((folder, tabs)),
                _ => None,
            })
        });
        (open, bounds, item, active)
    };
    // The tab that was showing when it opened: choosing another closes it.
    let first = window.use_keyed_state("folder-popover-first", cx, |_, _| (None::<String>, None::<String>));
    let opened_on = open.as_ref().map(|o| o.folder_id.clone());
    let first_active = first.update(cx, |first, _| {
        if first.0 != opened_on {
            *first = (opened_on.clone(), active.clone());
        }
        first.1.clone()
    });
    if open.is_some() && (item.is_none() || active != first_active) {
        let model = model.clone();
        cx.defer(move |cx| model.update(cx, |model, cx| model.close_favourite_folder(cx)));
    }
    let kept = merlin_ui::motion::use_latest("folder-popover-kept", item.clone(), window, cx);
    let anchor = open.as_ref().map(|o| Frame {
        x: o.anchor.x as f32,
        y: o.anchor.y as f32,
        width: o.anchor.width as f32,
        height: o.anchor.height as f32,
    });
    let closing = model.clone();
    let mut popover =
        Popover::new("folder-popover", "Folder", open.is_some() && item.is_some(), anchor, bounds, move |_, _, cx| {
            closing.update(cx, |model, cx| model.close_favourite_folder(cx));
        })
        .placement(Placement::BelowStart)
        .width(geometry::POPOVER);
    if let Some((folder, tabs)) = kept {
        let theme = theme(cx);
        let columns = FOLDER_COLUMNS.min(tabs.len().max(1));
        let inner = f64::from(geometry::POPOVER - Space::Md.value() * 2.0);
        let tile = tile_width(inner, columns, f64::from(TILE_GAP)) as f32;
        let homes = model.read(cx).state().pinned_homes.clone();
        let tiles: Vec<AnyElement> = tabs
            .iter()
            .map(|tab| {
                let away = away_from_home(tab, homes.get(&tab.id));
                let chosen = active.as_deref() == Some(tab.id.as_str());
                favourite_tile(model, tab, chosen, away, tile, PinLayout::Folder, window, cx)
            })
            .collect();
        popover = popover.child(
            div()
                .px(pt(Space::Md.value()))
                .pb(pt(Space::Sm.value()))
                .flex()
                .flex_col()
                .gap(pt(Space::Sm.value()))
                .child(
                    text(folder_title(&folder, tabs.len()), TextVariant::Label, Some(Role::TextSecondary), &theme)
                        .weight(Weight::Semibold)
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap(),
                )
                .child(div().flex().flex_row().flex_wrap().gap(pt(TILE_GAP)).children(tiles)),
        );
    }
    layer(Level::Popover, popover).into_any_element()
}

//! The sidebar's tab list (`tabs/TabRow.tsx`, `tabs/Sidebar.tsx`). The
//! active tab is lifted off the shell as a card; the others wash on hover,
//! in at once and out slowly, as in Dia. A tab is chosen as the button goes
//! down, so switching feels immediate.

use std::sync::Arc;

use gpui::{
    AnyElement, App, ElementId, Entity, IntoElement, MouseButton, ParentElement, SharedString, Styled, Window, div, prelude::*,
};
use merlin_protocol::vocabulary::GroupColor;
use merlin_protocol::{Tab, TabGroup};
use merlin_state::format::tab_title;
use merlin_state::prefs::TabGlow;
use merlin_state::splits::tab_units;
use merlin_state::store::CardSide;
use merlin_state::tab_groups::{group_open, group_title, tab_blocks};
use merlin_state::visible_rows::{Slot, visible_rows};
use merlin_theme::Role;
use merlin_theme::tokens::{geometry, opacity};
use merlin_ui::button::{IconButton, IconButtonSize};
use merlin_ui::favicon::Favicon;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::menu::context_menu;
use merlin_ui::motion::use_eased;
use merlin_ui::popover::Frame;
use merlin_ui::press::Interaction;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, pt, text, theme};
use merlin_ui::surface::{Elevation, Panel};
use merlin_ui::tooltip::TooltipSpec;

use crate::hover_card::with_hover_card;
use crate::model::WindowModel;
use crate::row_drag::RowPlace;

fn glow(glow: TabGlow) -> Elevation {
    match glow {
        TabGlow::Full => Elevation::TabGlow,
        TabGlow::Soft => Elevation::Tab,
        TabGlow::Off => Elevation::None,
    }
}

/// A tab in the sidebar list, at `place` while rows are dragged.
pub fn tab_row(
    model: &Entity<WindowModel>,
    tab: &Arc<Tab>,
    active: bool,
    place: &RowPlace,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let prefs = crate::prefs::get(cx);
    let id = ElementId::from(SharedString::from(format!("tab-{}", tab.id)));
    let interaction = Interaction::of(&id, window, cx);
    let (hovered, pressed) = (interaction.hovered(cx), interaction.pressed(cx));
    let reduce = theme.reduce_motion;
    let wash = use_eased((id.clone(), "wash"), !active && (hovered || place.lifted), reduce, window, cx);
    let title = tab_title(tab, "New Tab");
    let (url, tone) = {
        let state = model.read(cx).state();
        let key = tab.favicon.as_deref().unwrap_or_default();
        (state.favicons.get(key).cloned(), state.icon_tones.get(key).copied())
    };
    let muted = tab.muted == Some(true);
    let sound = (tab.audible && !muted) || (muted && hovered);
    let cover = || div().absolute().inset_0().radius(Radius::Row);

    let (pick, tab_id) = (model.clone(), tab.id.clone());
    let main = div()
        .flex_1()
        .min_w_0()
        .self_stretch()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(geometry::TAB_ROW_TITLE_GAP))
        .pl(pt(geometry::TAB_ROW_INSET))
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            pick.update(cx, |model, cx| {
                // Held and moved, the row is dragged instead (`row_drag`).
                model.press_row(tab_id.clone(), f32::from(event.position.x), f32::from(event.position.y));
                model.activate_tab(tab_id.clone(), cx);
                // Drawn again so the list follows the pointer from here, even on the active row.
                cx.notify();
            });
        })
        .child(Favicon::new(tab.clone(), url, tone).busy(tab.loading && !active).badges(true))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .type_style(TextVariant::Body)
                .when(active, |title| title.weight(Weight::Medium))
                .tone(
                    if active {
                        Role::TabTextActive
                    } else if tab.discarded == Some(true) {
                        Role::TextTertiary
                    } else {
                        Role::TabText
                    },
                    &theme,
                )
                .child(merlin_ui::fade::fade_text(title.clone())),
        );
    let sound_button = sound.then(|| {
        let (press, tab_id) = (model.clone(), tab.id.clone());
        let (label, tip, symbol) =
            if muted { ("Unmute", "Unmute tab", "speaker.slash.fill") } else { ("Mute", "Mute tab", "speaker.wave.2.fill") };
        IconButton::new(SharedString::from(format!("tab-sound-{}", tab.id)), format!("{label} {title}"), symbol)
            .size(IconButtonSize::Small)
            .tone(Role::IconSecondary)
            .tip(Some(TooltipSpec::new(tip)))
            .on_click(move |_, _, cx| {
                press.update(cx, |model, cx| {
                    model.mute_tab(tab_id.clone(), !muted, cx);
                })
            })
    });
    let close = div().w(pt(geometry::CONTROL)).flex().items_center().justify_center().when(hovered || active, |slot| {
        let (press, tab_id) = (model.clone(), tab.id.clone());
        slot.child(
            IconButton::new(SharedString::from(format!("tab-close-{}", tab.id)), format!("Close {title}"), "xmark")
                .size(IconButtonSize::Small)
                .tip(Some(TooltipSpec::new("Close tab").keys(["⌘", "W"])))
                .on_click(move |_, _, cx| {
                    press.update(cx, |model, cx| {
                        model.close_tab(tab_id.clone(), cx);
                    })
                }),
        )
    });
    let spoken = format!(
        "{title}{}{}{}{}",
        if tab.loading { ", loading" } else { "" },
        if muted {
            ", muted"
        } else if tab.audible {
            ", playing audio"
        } else {
            ""
        },
        if tab.engine == Some(merlin_protocol::TabEngine::Webkit) { ", in WebKit" } else { "" },
        if tab.discarded == Some(true) { ", asleep" } else { "" },
    );
    let row = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(spoken))
        .aria_selected(active)
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .min_h(pt(geometry::TAB_ROW))
        .radius(Radius::Row)
        .child(cover().fill(Role::TabHover, &theme).opacity(wash as f32))
        .when(pressed && !active, |row| row.child(cover().fill(Role::TabPressed, &theme)))
        .when(active, |row| {
            row.child(
                Panel::new()
                    .fill(Role::TabActive)
                    .radius(Radius::Row)
                    .elevation(glow(prefs.selected_tab_glow))
                    .border(Some(Role::TabActiveBorder))
                    .absolute()
                    .inset_0(),
            )
        })
        // Lifted while dragged: a card with a shadow over the rows, as in Ardia.
        .when(place.lifted && !active && !place.pinning, |row| {
            row.child(
                Panel::new()
                    .fill(Role::TabActive)
                    .radius(Radius::Row)
                    .elevation(Elevation::Menu)
                    .border(Some(Role::TabActiveBorder))
                    .absolute()
                    .inset_0(),
            )
        })
        // Resting on another row to group with it, the card turns solid, so only its own title reads.
        .when(place.lifted && place.dragged_contact, |row| {
            row.child(
                Panel::new()
                    .fill(Role::SurfacePopoverSolid)
                    .radius(Radius::Row)
                    .elevation(Elevation::Menu)
                    .border(Some(Role::TabActiveBorder))
                    .absolute()
                    .inset_0(),
            )
        })
        // The row it rests on rings in the accent just outside its edge, as the group the two will make.
        .when(place.target_contact, |row| {
            row.child(
                div()
                    .absolute()
                    .top(pt(-geometry::TILE_RING))
                    .bottom(pt(-geometry::TILE_RING))
                    .left(pt(-geometry::TILE_RING))
                    .right(pt(-geometry::TILE_RING))
                    .rounded(pt(merlin_theme::tokens::radius::ROW + geometry::TILE_RING))
                    .border(pt(geometry::TILE_RING))
                    .border_color(merlin_ui::style::color(theme.colors.get(Role::Accent))),
            )
        })
        .child(main)
        .children(sound_button)
        .child(close)
        .top(pt(place.offset))
        // Over the favourites the row fades: its tile stands in for it there.
        .when(place.pinning, |row| row.opacity(opacity::DIM));
    let (menu_model, menu_tab) = (model.clone(), tab.id.clone());
    let row = context_menu(interaction.wire(row, true), move |_, cx| {
        menu_model.update(cx, |model, cx| model.tab_menu(menu_tab.clone(), cx));
    });
    let row = with_hover_card(row.into_any_element(), model, &tab.id, CardSide::Right, 0.0, window, cx).into_any_element();
    // Drawn over the other rows while it follows the pointer.
    if place.lifted { gpui::deferred(row).with_priority(1).into_any_element() } else { row }
}

/// A group's colour as a role.
pub fn group_role(color: GroupColor) -> Role {
    match color {
        GroupColor::Grey => Role::GroupGrey,
        GroupColor::Blue => Role::GroupBlue,
        GroupColor::Red => Role::GroupRed,
        GroupColor::Yellow => Role::GroupYellow,
        GroupColor::Green => Role::GroupGreen,
        GroupColor::Pink => Role::GroupPink,
        GroupColor::Purple => Role::GroupPurple,
        GroupColor::Cyan => Role::GroupCyan,
        GroupColor::Orange => Role::GroupOrange,
    }
}

/// The open tabs: runs by group, a split's tabs on one pill.
/// The sidebar's open tabs, in their groups. Only the rows crossing
/// `band` (the list's coordinates, from `visible_rows::band`) are drawn,
/// with the active and dragged ones; the rest are spaces of their height.
pub fn tab_list(model: &Entity<WindowModel>, band: (f32, f32), window: &mut Window, cx: &mut App) -> AnyElement {
    let Some(snapshot) = model.read(cx).snapshot().cloned() else { return div().into_any_element() };
    let active = snapshot.active_tab_id.clone();
    let open: Vec<_> = snapshot.tabs.iter().filter(|t| !t.pinned).cloned().collect();
    let groups = snapshot.groups.as_deref().unwrap_or_default();
    let (places, follow) = crate::row_drag::row_places(model, window, cx);
    let place = |id: &str| places.get(id).cloned().unwrap_or_default();
    let mut list = div().relative().flex().flex_col().gap(pt(geometry::TAB_ROW_GAP)).child(follow);
    // No favourites: the first one's place is the band just above the list.
    if open.len() == snapshot.tabs.len() {
        list = list.child(crate::favourites::zone_probe(model, |frame| Frame {
            y: frame.y - geometry::FAVOURITE - crate::favourites::TILE_GAP,
            height: geometry::FAVOURITE,
            ..frame
        }));
    }
    // Ordinary tabs already have the right order. Let the same culling code
    // draw them without allocating a group and a separate vector per tab.
    if open.iter().all(|t| t.group.is_none() && t.split.is_none()) {
        let units: Vec<&[Arc<Tab>]> = open.chunks(1).collect();
        let (rows, _) = unit_rows(model, units, 0.0, band, active.as_deref(), &place, window, cx);
        return list.children(rows).into_any_element();
    }
    // Where the next row starts, down the list.
    let mut y = 0.0;
    // Units in a row outside any group, drawn or not together.
    let mut loose: Vec<Vec<Arc<Tab>>> = Vec::new();
    let flush = |loose: &mut Vec<Vec<Arc<Tab>>>, y: &mut f32, list: gpui::Div, window: &mut Window, cx: &mut App| {
        let (rows, end) = unit_rows(model, std::mem::take(loose), *y, band, active.as_deref(), &place, window, cx);
        if end > *y {
            *y = end + geometry::TAB_ROW_GAP;
        }
        list.children(rows)
    };
    for block in tab_blocks(&open, groups) {
        let Some(group) = block.group else {
            loose.extend(tab_units(&block.tabs));
            continue;
        };
        list = flush(&mut loose, &mut y, list, window, cx);
        let holds_active = block.tabs.iter().any(|t| active.as_deref() == Some(t.id.as_str()));
        let inner = y + geometry::ROW + geometry::TAB_ROW_GAP;
        let (rows, end) = if group_open(&group, holds_active) {
            unit_rows(model, tab_units(&block.tabs), inner, band, active.as_deref(), &place, window, cx)
        } else {
            (Vec::new(), y + geometry::ROW)
        };
        y = end + geometry::TAB_ROW_GAP;
        list = list.child(sidebar_group(model, &group, block.tabs.len(), holds_active, rows, window, cx));
    }
    list = flush(&mut loose, &mut y, list, window, cx);
    list.into_any_element()
}

/// The rows of `units` laid from `start`: drawn where they cross `band`, or
/// when active or dragged, and spaces of their height elsewhere. Returns
/// the rows and where the last one ends.
#[allow(clippy::too_many_arguments)]
fn unit_rows(
    model: &Entity<WindowModel>,
    units: Vec<impl AsRef<[Arc<Tab>]>>,
    start: f32,
    band: (f32, f32),
    active: Option<&str>,
    place: &dyn Fn(&str) -> RowPlace,
    window: &mut Window,
    cx: &mut App,
) -> (Vec<AnyElement>, f32) {
    // A split view's rows sit a hairline apart on their pill.
    let heights: Vec<f32> = units
        .iter()
        .map(|unit| {
            let count = unit.as_ref().len();
            count as f32 * geometry::TAB_ROW + (count - 1) as f32 * geometry::HAIRLINE
        })
        .collect();
    let keep = |index: usize| {
        units[index].as_ref().iter().any(|tab| active == Some(tab.id.as_str()) || place(&tab.id) != RowPlace::default())
    };
    let (slots, end) = visible_rows(&heights, geometry::TAB_ROW_GAP, start, band, keep);
    let rows = slots
        .into_iter()
        .map(|slot| match slot {
            Slot::Space(height) => div().flex_shrink_0().h(pt(height)).into_any_element(),
            Slot::Row(index) => {
                let unit = units[index].as_ref();
                if let [tab] = unit {
                    return tab_row(model, tab, active == Some(tab.id.as_str()), &place(&tab.id), window, cx);
                }
                let rows: Vec<AnyElement> = unit
                    .iter()
                    .map(|tab| tab_row(model, tab, active == Some(tab.id.as_str()), &place(&tab.id), window, cx))
                    .collect();
                split_pill(rows, cx)
            }
        })
        .collect();
    (rows, end)
}

/// A split view's tabs, together on one soft pill, as across the top.
fn split_pill(rows: Vec<AnyElement>, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    div()
        .flex()
        .flex_col()
        .gap(pt(geometry::HAIRLINE))
        .radius(Radius::Row)
        .fill(Role::SplitChip, &theme)
        .children(rows)
        .into_any_element()
}

/// A tab group: its header (colour, name, chevron; pressing it collapses
/// the group), then its tabs beside a rail in the group's colour.
fn sidebar_group(
    model: &Entity<WindowModel>,
    group: &TabGroup,
    count: usize,
    holds_active: bool,
    rows: Vec<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let open = group_open(group, holds_active);
    let id = ElementId::from(SharedString::from(format!("group-{}", group.id)));
    let interaction = Interaction::of(&id, window, cx);
    let hovered = interaction.hovered(cx);
    let (press, group_id) = (model.clone(), group.id.clone());
    let colour = group_role(group.color);
    let header = div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap_t(Space::Sm)
        .min_h(pt(geometry::ROW))
        .pl(pt(Space::Sm.value() + Space::Hair.value() + Space::Xs.value()))
        .pr(pt(Space::Sm.value() + Space::Hair.value()))
        .radius(Radius::Row)
        .when(hovered, |header| header.fill(Role::TabHover, &theme))
        .child(div().size(pt(geometry::DOT)).radius(Radius::Pill).fill(colour, &theme))
        .child(
            div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().child(
                text(
                    group_title(group).to_owned(),
                    TextVariant::Label,
                    Some(if group.title.is_empty() { Role::TextTertiary } else { Role::TextSecondary }),
                    &theme,
                )
                .weight(Weight::Semibold),
            ),
        )
        .when(!open, |header| header.child(text(count.to_string(), TextVariant::Caption, Some(Role::TextTertiary), &theme)))
        .child(icon(
            if open { "chevron.down" } else { "chevron.right" },
            Role::IconSecondary,
            IconSize::Chevron,
            IconWeight::Semibold,
            &theme,
            window,
            cx,
        ))
        .on_click(move |_, _, cx| {
            press.update(cx, |model, cx| {
                model.toggle_group(group_id.clone(), cx);
            });
        });
    let (menu_model, menu_group) = (model.clone(), group.id.clone());
    let header = context_menu(interaction.wire(header, true), move |_, cx| {
        menu_model.update(cx, |model, cx| model.group_menu(menu_group.clone(), cx));
    });
    div()
        .flex()
        .flex_col()
        .gap(pt(geometry::TAB_ROW_GAP))
        .child(header)
        .when(open, |block| {
            block.child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(pt(geometry::TAB_ROW_GAP))
                    .pad_left(Space::Sm)
                    .child(
                        div()
                            .absolute()
                            .left(pt(Space::Xs.value()))
                            .top(pt(Space::Xs.value()))
                            .bottom(pt(Space::Xs.value()))
                            .w(pt(geometry::GROUP_LINE))
                            .radius(Radius::Pill)
                            .fill(colour, &theme),
                    )
                    .children(rows),
            )
        })
        .into_any_element()
}

/// New Tab; while the new-tab pop-up is open it stands for the tab about
/// to open.
pub fn new_tab_row(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let pending = model.read(cx).state().panel == Some(merlin_state::Panel::NewTab);
    let id = ElementId::from("new-tab");
    let interaction = Interaction::of(&id, window, cx);
    let (hovered, pressed) = (interaction.hovered(cx), interaction.pressed(cx));
    let wash = use_eased("new-tab-wash", hovered || pending, theme.reduce_motion, window, cx);
    let tone = if pending { Role::AccentSoftText } else { Role::TextSecondary };
    let press = model.clone();
    let row = div()
        .id(id)
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(Space::Sm.value() + Space::Hair.value()))
        .min_h(pt(geometry::TAB_ROW))
        .pl(pt(Space::Sm.value() + Space::Hair.value()))
        .pad_right(Space::Sm)
        .radius(Radius::Row)
        .border(pt(geometry::HAIRLINE))
        .border_color(merlin_ui::style::color(theme.colors.get(if pending { Role::FocusRing } else { Role::FillTransparent })))
        .child(div().absolute().inset_0().radius(Radius::Row).fill(Role::TabHover, &theme).opacity(wash as f32))
        .when(pressed, |row| row.child(div().absolute().inset_0().radius(Radius::Row).fill(Role::TabPressed, &theme)))
        .child(icon(
            "plus",
            if pending { Role::AccentSoftText } else { Role::IconSecondary },
            IconSize::Small,
            IconWeight::Medium,
            &theme,
            window,
            cx,
        ))
        .child(div().flex_1().child(text(if pending { "New tab…" } else { "New Tab" }, TextVariant::Body, Some(tone), &theme)))
        .when(hovered, |row| row.child(text("⌘T", TextVariant::Caption, Some(Role::TextTertiary), &theme)))
        .on_click(move |_, _, cx| press.update(cx, |model, cx| model.open_new_tab(cx)));
    interaction.wire(row, true).into_any_element()
}

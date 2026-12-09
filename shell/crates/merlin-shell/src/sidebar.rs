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
use merlin_theme::Role;
use merlin_theme::tokens::geometry;
use merlin_ui::button::{IconButton, IconButtonSize};
use merlin_ui::favicon::Favicon;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::menu::context_menu;
use merlin_ui::motion::use_eased;
use merlin_ui::press::Interaction;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, pt, text, theme};
use merlin_ui::surface::{Elevation, Panel};
use merlin_ui::tooltip::TooltipSpec;

use crate::hover_card::with_hover_card;
use crate::model::WindowModel;

fn glow(glow: TabGlow) -> Elevation {
    match glow {
        TabGlow::Full => Elevation::TabGlow,
        TabGlow::Soft => Elevation::Tab,
        TabGlow::Off => Elevation::None,
    }
}

/// A tab in the sidebar list.
pub fn tab_row(model: &Entity<WindowModel>, tab: &Arc<Tab>, active: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let prefs = crate::prefs::get(cx);
    let id = ElementId::from(SharedString::from(format!("tab-{}", tab.id)));
    let interaction = Interaction::of(&id, window, cx);
    let (hovered, pressed) = (interaction.hovered(cx), interaction.pressed(cx));
    let reduce = theme.reduce_motion;
    let wash = use_eased((id.clone(), "wash"), !active && hovered, reduce, window, cx);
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
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            pick.update(cx, |model, cx| {
                model.activate_tab(tab_id.clone(), cx);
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
                .child(title.clone()),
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
    let row = div()
        .id(id)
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
        .child(main)
        .children(sound_button)
        .child(close);
    let (menu_model, menu_tab) = (model.clone(), tab.id.clone());
    let row = context_menu(interaction.wire(row, true), move |_, cx| {
        menu_model.update(cx, |model, cx| model.tab_menu(menu_tab.clone(), cx));
    });
    with_hover_card(row.into_any_element(), model, &tab.id, CardSide::Right, 0.0, window, cx).into_any_element()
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
pub fn tab_list(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> AnyElement {
    let Some(snapshot) = model.read(cx).snapshot().cloned() else { return div().into_any_element() };
    let active = snapshot.active_tab_id.clone();
    let open: Vec<_> = snapshot.tabs.iter().filter(|t| !t.pinned).cloned().collect();
    let groups = snapshot.groups.clone().unwrap_or_default();
    let mut list = div().flex().flex_col().gap(pt(geometry::TAB_ROW_GAP));
    for block in tab_blocks(&open, &groups) {
        let rows: Vec<AnyElement> = tab_units(&block.tabs)
            .into_iter()
            .map(|unit| {
                let rows: Vec<AnyElement> =
                    unit.iter().map(|tab| tab_row(model, tab, active.as_deref() == Some(tab.id.as_str()), window, cx)).collect();
                if unit.len() > 1 { split_pill(rows, cx) } else { rows.into_iter().next().expect("a unit has a tab") }
            })
            .collect();
        list = match block.group {
            Some(group) => {
                let holds_active = block.tabs.iter().any(|t| active.as_deref() == Some(t.id.as_str()));
                list.child(sidebar_group(model, &group, block.tabs.len(), holds_active, rows, window, cx))
            }
            None => list.children(rows),
        };
    }
    list.into_any_element()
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

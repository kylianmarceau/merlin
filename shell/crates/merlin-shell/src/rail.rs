//! The sidebar folded to a column of icons. It is the same column as ever:
//! as it folds, its icons glide to the middle of what is left, its
//! favourite tiles become rows, and its names fade. Pointed at, it widens
//! over the page and the names come back, with no icon moving.

use std::sync::Arc;

use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, Window, div, prelude::FluentBuilder,
};
use merlin_protocol::vocabulary::MediaAction;
use merlin_protocol::{Call, DownloadState, Tab, TabLayout};
use merlin_state::format::tab_title;
use merlin_state::media_player::media_playing;
use merlin_state::prefs::SidebarFold;
use merlin_theme::Role;
use merlin_theme::motion::presence;
use merlin_theme::tokens::{geometry, space};
use merlin_ui::button::{IconButton, IconButtonSize};
use merlin_ui::icon::IconSize;
use merlin_ui::menu::context_menu;
use merlin_ui::motion::{use_latest, use_presence};
use merlin_ui::press::Interaction;
use merlin_ui::style::{Radius, TextVariant, Tokens, pt, text, theme};
use merlin_ui::tooltip::TooltipSpec;

use crate::model::WindowModel;

/// How far the sidebar is folded, for whatever draws a part of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rail {
    /// 0 the whole sidebar to 1 a column of icons.
    pub fold: f32,
    /// How strongly names show. They are out over the page in a folded
    /// sidebar that is pointed at.
    pub names: f32,
}

impl Rail {
    pub const WHOLE: Rail = Rail { fold: 0.0, names: 1.0 };

    /// Something's measure on the way from the whole sidebar's to the folded one's.
    pub fn between(self, whole: f32, folded: f32) -> f32 {
        whole + (folded - whole) * self.fold
    }

    /// The folded measure that `between` makes `now` of, with `whole`.
    pub fn folded(self, now: f32, whole: f32) -> f32 {
        ((now - whole * (1.0 - self.fold)) / self.fold).clamp(0.0, whole.max(now))
    }

    /// A row's room before its icon, which the folded sidebar centres.
    pub fn lead(self) -> f32 {
        self.between(geometry::TAB_ROW_INSET, lead_for(geometry::FAVICON))
    }

    pub fn named(self) -> bool {
        self.names > 0.0
    }
}

/// The room before something `width` wide in the middle of a folded row.
pub fn lead_for(width: f32) -> f32 {
    geometry::RAIL / 2.0 - geometry::SIDEBAR_LIST_INSET - width / 2.0
}

/// Whether this window's tabs fold to icons rather than hide.
pub fn folds(model: &WindowModel, cx: &App) -> bool {
    model.snapshot().is_some_and(|s| s.modal.tab_layout != Some(TabLayout::Top))
        && crate::prefs::get(cx).sidebar_fold == SidebarFold::Icons
}

/// A folded sidebar's row: `icon` in the middle of the column and `name`
/// beside it once there is room.
#[allow(clippy::too_many_arguments, reason = "a row's facts, each read once")]
fn rail_row(
    id: ElementId,
    label: String,
    icon: AnyElement,
    icon_width: f32,
    name: &str,
    rail: Rail,
    window: &mut Window,
    cx: &mut App,
) -> (gpui::Stateful<gpui::Div>, Interaction) {
    let theme = theme(cx);
    let interaction = Interaction::of(&id, window, cx);
    let (hovered, pressed) = (interaction.hovered(cx), interaction.pressed(cx));
    let gap = geometry::TAB_ROW_TITLE_GAP - (icon_width - geometry::FAVICON) / 2.0;
    let row = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(label))
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .h(pt(geometry::TAB_ROW))
        .radius(Radius::Row)
        .pl(pt(lead_for(icon_width)))
        .gap(pt(gap.max(0.0)))
        .when(hovered, |row| row.child(div().absolute().inset_0().radius(Radius::Row).fill(Role::TabHover, &theme)))
        .when(pressed, |row| row.child(div().absolute().inset_0().radius(Radius::Row).fill(Role::TabPressed, &theme)))
        .child(div().relative().flex_none().w(pt(icon_width)).flex().justify_center().child(icon))
        .when(rail.named(), |row| {
            row.child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .opacity(rail.names)
                    .type_style(TextVariant::Body)
                    .tone(Role::TabText, &theme)
                    .child(merlin_ui::fade::fade_text(name.to_owned())),
            )
        });
    (row, interaction)
}

/// The bottom of a folded sidebar: what plays elsewhere, downloads on their
/// way, and the space, with Downloads and More beside its name.
pub fn rail_foot(model: &Entity<WindowModel>, rail: Rail, window: &mut Window, cx: &mut App) -> AnyElement {
    let downloading = {
        let state = model.read(cx);
        state.downloads_finishing
            || state.snapshot().is_some_and(|s| s.downloads.iter().any(|d| d.state == DownloadState::Progress))
    };
    let downloads = downloading.then(|| {
        let theme = theme(cx);
        let toggle = model.clone();
        let button = crate::footer::downloads_button(model, window, cx);
        div()
            .id("rail-downloads")
            .flex()
            .flex_row()
            .items_center()
            .h(pt(geometry::TAB_ROW))
            .pl(pt(lead_for(geometry::CONTROL)))
            .gap(pt(space::HAIR))
            .child(button)
            .when(rail.named(), |row| {
                let name = text("Downloads", TextVariant::Body, Some(Role::TabText), &theme);
                row.child(name.flex_1().min_w_0().truncate().opacity(rail.names))
            })
            .on_click(move |_, _, cx| {
                toggle.update(cx, |model, cx| model.toggle_popover(merlin_state::store::PopoverName::Downloads, cx));
            })
    });
    let player = rail_player(model, rail, window, cx);
    div()
        .flex_none()
        .px(pt(geometry::SIDEBAR_LIST_INSET - geometry::SIDEBAR_INSET))
        .pt(pt(geometry::TAB_ROW_GAP))
        .flex()
        .flex_col()
        .gap(pt(geometry::TAB_ROW_GAP))
        .children(player)
        .children(downloads)
        .children(space_row(model, rail, !downloading, window, cx))
        .into_any_element()
}

/// The space showing, by its icon. A click lists the others.
fn space_row(model: &Entity<WindowModel>, rail: Rail, downloads: bool, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let theme = theme(cx);
    let space = crate::spaces::active_space(model, cx);
    let private = model.read(cx).snapshot().is_some_and(|s| s.private);
    if space.is_none() && !private {
        return None;
    }
    let (name, symbol) = space.as_ref().map_or(("Private window", "eye.slash"), |space| (&space.name, &space.icon));
    let label = if space.is_some() { format!("Space {name}") } else { name.to_owned() };
    let face = crate::spaces::space_icon(symbol, Role::IconSecondary, IconSize::Medium, &theme, window, cx);
    let (row, interaction) = rail_row("rail-space".into(), label, face, geometry::FAVICON, name, rail, window, cx);
    let row = row.when(rail.named(), |row| {
        row.child(
            div()
                .relative()
                .flex_none()
                .flex()
                .flex_row()
                .gap(pt(space::HAIR))
                .pr(pt(space::XS))
                .opacity(rail.names)
                .when(downloads, |row| row.child(crate::footer::downloads_button(model, window, cx)))
                .when(space.is_some(), |row| row.child(crate::spaces::more_button(model))),
        )
    });
    let Some(space) = space else { return Some(row.into_any_element()) };
    let row = row.child(crate::spaces::space_spot(model, cx));
    let (list, menu) = (model.clone(), model.clone());
    let row = interaction.wire(row, true).on_click(move |_, _, cx| list.update(cx, |model, cx| model.space_switch_menu(cx)));
    Some(context_menu(row, move |_, cx| menu.update(cx, |model, cx| model.space_menu(space.id.clone(), cx))).into_any_element())
}

/// What plays in a tab you have left: Play or Pause in the column, and the
/// title, which goes to its tab.
fn rail_player(model: &Entity<WindowModel>, rail: Rail, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let tab = model.update(cx, |model, _| model.player_tab());
    let theme = theme(cx);
    let shown = use_presence("rail-player", tab.is_some(), presence::MEDIA_PLAYER, theme.reduce_motion, window, cx)?;
    let tab: Arc<Tab> = use_latest("rail-player-tab", tab, window, cx)?;
    let page = tab_title(&tab, "New Tab");
    let title = tab.media.as_ref().map(|m| m.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| page.clone());
    let playing = media_playing(&tab);
    let (act, id) = (model.clone(), tab.id.clone());
    let control = tab.media.as_ref().map(|media| {
        let (label, symbol, action) =
            if media.playing { ("Pause", "pause.fill", MediaAction::Pause) } else { ("Play", "play.fill", MediaAction::Play) };
        IconButton::new("rail-media-play", format!("{label} {title}"), symbol)
            .size(IconButtonSize::Regular)
            .tip(Some(TooltipSpec::new(label)))
            .on_click(move |_, _, cx| {
                act.update(cx, |model, cx| {
                    model.run(Call::TabsMedia { tab_id: id.clone(), action }, cx);
                });
            })
            .into_any_element()
    });
    let control = control.unwrap_or_else(|| {
        merlin_ui::feedback::equaliser("rail-equaliser", tab.audible, Role::IconSecondary, window, cx).into_any_element()
    });
    let label = format!("{title}, {} in {page}. Go to tab", if playing { "playing" } else { "paused" });
    let (row, interaction) = rail_row("rail-player".into(), label, control, geometry::CONTROL, &title, rail, window, cx);
    let (back, id) = (model.clone(), tab.id.clone());
    let row = interaction.wire(row, true).on_click(move |_, _, cx| {
        back.update(cx, |model, cx| {
            model.activate_tab(id.clone(), cx);
        });
    });
    Some(row.opacity(shown.clamp(0.0, 1.0) as f32).into_any_element())
}

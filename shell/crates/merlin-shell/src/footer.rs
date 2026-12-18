//! The sidebar's bottom row and the shared Downloads button.

use std::rc::Rc;

use gpui::{AnyElement, App, ElementId, Entity, SharedString, Window, div, prelude::*};
use merlin_protocol::DownloadState;
use merlin_state::format::overall_progress;
use merlin_state::geometry::Rect;
use merlin_state::store::{AnchorName, Panel, PopoverName};
use merlin_theme::Role;
use merlin_theme::motion::{press_scale, spring};
use merlin_theme::tokens::{geometry, space};
use merlin_ui::button::{IconButton, frame_probe};
use merlin_ui::feedback::{BadgeTone, ProgressRing, badge};
use merlin_ui::motion::{use_nudge, use_spring};
use merlin_ui::popover::Frame;
use merlin_ui::press::Interaction;
use merlin_ui::rule::Divider;
use merlin_ui::sidebar::{download_width, hover_dip, ripple};
use merlin_ui::style::{Radius, TextVariant, Tokens, color, pt, text, text_width, theme};
use merlin_ui::tooltip::{TooltipSpec, with_tooltip};

use crate::model::WindowModel;

/// Remembers where a popover's button is, to anchor the popover to it.
pub(crate) fn anchor(model: &Entity<WindowModel>, name: AnchorName) -> impl Fn(Frame, &mut Window, &mut App) + 'static {
    let model = model.clone();
    move |frame, _, cx| {
        let rect = Rect { x: frame.x.into(), y: frame.y.into(), width: frame.width.into(), height: frame.height.into() };
        model.update(cx, |model, cx| model.set_anchor(name, rect, cx));
    }
}

/// In the top strip the button always fits one square control.
pub(crate) fn downloads_button(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> AnyElement {
    download_control(model, geometry::CONTROL, window, cx)
}

fn download_control(model: &Entity<WindowModel>, room: f32, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let id = ElementId::from("downloads");
    let interaction = Interaction::of(&id, window, cx);
    let pressed = interaction.pressed(cx);
    let focused = window.last_input_was_keyboard() && interaction.focus.is_focused(window);
    let over = interaction.hovered(cx);
    let width = if room > geometry::CONTROL {
        let measure = |s: &'static str| text_width(&s.into(), TextVariant::Label, window).ceil();
        download_width(room, measure("Downloads").max(measure("1 download")))
    } else {
        geometry::CONTROL
    };
    let labelled = width > geometry::CONTROL;
    let landings = model.read(cx).state().download_landings;
    let nudge = use_nudge("downloads-nudge", landings, theme.reduce_motion, window, cx);
    let scale = use_spring(
        "downloads-press",
        spring::press(),
        if pressed { press_scale::ICON } else { 1.0 },
        theme.reduce_motion,
        window,
        cx,
    );
    let state = model.read(cx);
    let selected = state.state().popover == Some(PopoverName::Downloads);
    let running: Vec<_> =
        state.snapshot().map(|s| s.downloads.iter().filter(|d| d.state == DownloadState::Progress).collect()).unwrap_or_default();
    let count = running.len();
    let progress = overall_progress(&running.iter().map(|d| (d.received, d.total)).collect::<Vec<_>>());
    let paused = count > 0 && running.iter().all(|d| d.status.as_deref() == Some("paused"));
    let ring = count > 0 || state.downloads_finishing;
    let caption: SharedString = match count {
        0 => "Downloads".into(),
        1 if paused => "Paused".into(),
        1 => "1 download".into(),
        n => format!("{n} files").into(),
    };
    let tone = if paused {
        Role::IconSecondary
    } else if ring {
        Role::ProgressFill
    } else {
        Role::IconPrimary
    };
    let dip = hover_dip((over || focused) && !ring && !theme.reduce_motion, window, cx);
    let mark = div()
        .relative()
        .size(pt(geometry::CONTROL))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .scale((nudge * scale) as f32)
        .child(ripple(color(theme.colors.get(tone)), ring, dip))
        .when(ring, |slot| {
            let side = geometry::ICON_LARGE - geometry::HAIRLINE;
            let value = if count > 0 { progress } else { Some(1.0) };
            slot.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(ProgressRing::new("downloads-ring", value, side).muted(paused)),
            )
        })
        .when(!labelled && count > 1, |slot| {
            slot.child(div().absolute().top(pt(-space::HAIR)).right(pt(-space::HAIR)).child(badge(
                count.to_string(),
                BadgeTone::Accent,
                &theme,
            )))
        });
    let fill = if selected {
        Role::FillShellControl
    } else if pressed {
        Role::FillPressed
    } else if over {
        Role::FillHover
    } else {
        Role::FillTransparent
    };
    let button = div()
        .id(id.clone())
        .role(gpui::Role::Button)
        .aria_label("Downloads")
        .aria_expanded(selected)
        .when(count > 0, |button| {
            let status = if paused { "paused" } else { "in progress" };
            let value = progress.map_or_else(String::new, |p| format!(", {}%", (p * 100.0).round()));
            button.aria_description(format!("{count} {status}{value}"))
        })
        .relative()
        .flex_none()
        .w(pt(width))
        .h(pt(geometry::CONTROL))
        .radius(Radius::Control)
        .fill(fill, &theme)
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::XS))
        .child(mark)
        .when(labelled, |button| button.child(text(caption, TextVariant::Label, Some(tone), &theme).min_w_0().truncate()))
        .when(focused, |button| {
            button.child(
                div()
                    .absolute()
                    .inset_0()
                    .radius(Radius::Control)
                    .border(pt(geometry::FOCUS_RING))
                    .border_color(color(theme.colors.get(Role::FocusRing))),
            )
        })
        .child(frame_probe(Rc::new(anchor(model, AnchorName::Downloads))));
    let tip = TooltipSpec::new("Downloads").keys(["⌥", "⌘", "L"]);
    let press = model.clone();
    with_tooltip(interaction.wire(button, true), (id, "tip"), Some(tip), window, cx)
        .on_click(move |_, _, cx| press.update(cx, |model, cx| model.toggle_popover(PopoverName::Downloads, cx)))
        .into_any_element()
}

/// The extensions button when the address is in the sidebar.
fn extensions_button(model: &Entity<WindowModel>, cx: &App) -> AnyElement {
    let state = model.read(cx);
    let selected =
        state.state().popover == Some(PopoverName::Extensions) || state.snapshot().is_some_and(|s| s.extension_popup.is_some());
    let toggle = model.clone();
    IconButton::new("footer-extensions", "Extensions", "puzzlepiece")
        .tip(Some(TooltipSpec::new("Extensions")))
        .selected(selected)
        .selected_fill(Role::FillShellControl)
        .on_frame(anchor(model, AnchorName::Extensions))
        .on_click(move |_, _, cx| toggle.update(cx, |model, cx| model.toggle_popover(PopoverName::Extensions, cx)))
        .into_any_element()
}

/// With Spaces in the header, the footer is reserved for downloads,
/// extensions (when absent from the toolbar), and the More menu. Private
/// windows retain direct command, Library and Settings controls.
pub fn sidebar_footer(
    model: &Entity<WindowModel>,
    width: f32,
    show_extensions: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = model.read(cx);
    let spaces = state.state().active_space.is_some();
    let modal = state.snapshot().is_none_or(|s| s.modal.modal_browsing != Some(false));
    let inset = space::XS - geometry::HAIRLINE;
    let gap = if spaces { space::XS + geometry::HAIRLINE } else { space::HAIR };
    let controls = (if spaces { 1 } else { 3 }) + usize::from(show_extensions);
    let room = width - inset * 2.0 - controls as f32 * (geometry::CONTROL + gap);
    let trailing =
        div().flex().flex_row().items_center().gap(pt(gap)).when(show_extensions, |row| row.child(extensions_button(model, cx)));
    let trailing =
        if spaces { trailing.child(crate::spaces::more_button(model)) } else { private_controls(trailing, modal, model) };
    div()
        .mx(pt(inset))
        .flex()
        .flex_col()
        .gap(pt(space::SM))
        .child(Divider::horizontal().tone(Role::SidebarRule))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(download_control(model, room, window, cx))
                .child(trailing),
        )
        .into_any_element()
}

fn private_controls(row: gpui::Div, modal: bool, model: &Entity<WindowModel>) -> gpui::Div {
    let on = |act: fn(&mut WindowModel, &mut gpui::Context<WindowModel>)| {
        let model = model.clone();
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| model.update(cx, act)
    };
    let menu_tip = TooltipSpec::new("Command menu");
    let menu_tip = if modal { menu_tip.detail("Normal mode: M") } else { menu_tip };
    row.child(IconButton::new("footer-command", "Command menu", "command").tip(Some(menu_tip)).on_click(on(|model, cx| {
        model.command("palette menu", cx);
    })))
    .child(
        IconButton::new("footer-library", "Library", "books.vertical")
            .tip(Some(TooltipSpec::new("History, bookmarks and downloads").keys(["⌘", "Y"])))
            .on_click(on(|model, cx| model.open_panel(Panel::History, cx))),
    )
    .child(
        IconButton::new("footer-settings", "Settings", "gearshape")
            .tip(Some(TooltipSpec::new("Settings").keys(["⌘", ","])))
            .on_click(on(|model, cx| model.open_panel(Panel::Settings, cx))),
    )
}

//! The sidebar's bottom row (`SidebarFooter` in `tabs/WindowButtons.tsx`).

use gpui::{AnyElement, App, Entity, IntoElement, ParentElement, Styled, Window, div, prelude::FluentBuilder};
use merlin_protocol::DownloadState;
use merlin_state::format::overall_progress;
use merlin_state::geometry::Rect;
use merlin_state::store::{AnchorName, Panel, PopoverName};
use merlin_theme::Role;
use merlin_theme::tokens::geometry;
use merlin_ui::button::IconButton;
use merlin_ui::feedback::{BadgeTone, ProgressRing, badge};
use merlin_ui::popover::Frame;
use merlin_ui::style::{Space, pt, theme};
use merlin_ui::tooltip::TooltipSpec;

use crate::model::WindowModel;

/// Remembers where a popover's button is, to anchor the popover to it.
pub(crate) fn anchor(model: &Entity<WindowModel>, name: AnchorName) -> impl Fn(Frame, &mut Window, &mut App) + 'static {
    let model = model.clone();
    move |frame, _, cx| {
        let rect = Rect { x: frame.x.into(), y: frame.y.into(), width: frame.width.into(), height: frame.height.into() };
        model.update(cx, |model, cx| model.set_anchor(name, rect, cx));
    }
}

/// Recent downloads. While files arrive a ring around the arrow fills with
/// their progress (circling until their size is known), with a count when
/// there are several; it fills completely as the last one finishes. A new
/// download's icon flies into the button, which nudges as it lands.
pub(crate) fn downloads_button(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let landings = model.read(cx).state().download_landings;
    let nudge = merlin_ui::motion::use_nudge("downloads-nudge", landings, theme.reduce_motion, window, cx);
    let state = model.read(cx);
    let selected = state.state().popover == Some(PopoverName::Downloads);
    let running: Vec<_> = state
        .snapshot()
        .map(|s| s.downloads.iter().filter(|d| d.state == DownloadState::Progress).cloned().collect())
        .unwrap_or_default();
    let finishing = state.downloads_finishing;
    let count = running.len();
    let progress = overall_progress(&running.iter().map(|d| (d.received, d.total)).collect::<Vec<_>>());
    let paused = count > 0 && running.iter().all(|d| d.status.as_deref() == Some("paused"));
    let ring = count > 0 || finishing;
    let label = match (count, progress) {
        (0, _) => "Downloads".to_owned(),
        (n, None) => format!("Downloads, {n} in progress"),
        (n, Some(p)) => format!("Downloads, {n} in progress, {}%", (p * 100.0).round()),
    };
    let press = model.clone();
    let button = IconButton::new("downloads", label, if ring { "arrow.down" } else { "arrow.down.to.line" })
        .tip(Some(TooltipSpec::new("Downloads").keys(["⌥", "⌘", "L"])))
        .selected(selected)
        .selected_fill(Role::FillShellControl)
        .on_frame(anchor(model, AnchorName::Downloads))
        .on_click(move |_, _, cx| press.update(cx, |model, cx| model.toggle_popover(PopoverName::Downloads, cx)));
    let cover = || div().absolute().inset_0().flex().items_center().justify_center();
    div()
        .relative()
        .child(button)
        .when(ring, |slot| {
            slot.child(
                cover().child(
                    ProgressRing::new(
                        "downloads-ring",
                        if count > 0 { progress } else { Some(1.0) },
                        geometry::CONTROL - Space::Xs.value(),
                    )
                    .muted(paused),
                ),
            )
        })
        .when(count > 1, |slot| {
            slot.child(div().absolute().top(pt(-Space::Hair.value())).right(pt(-Space::Hair.value())).child(badge(
                count.to_string(),
                BadgeTone::Accent,
                &theme,
            )))
        })
        .when(nudge != 1.0, |slot| slot.scale(nudge as f32))
        .into_any_element()
}

/// The extensions button when the address is in the sidebar.
fn extensions_button(model: &Entity<WindowModel>, cx: &App) -> AnyElement {
    let state = model.read(cx);
    let selected =
        state.state().popover == Some(PopoverName::Extensions) || state.snapshot().is_some_and(|s| s.extension_popup.is_some());
    let toggle = model.clone();
    IconButton::new("footer-extensions", "Extensions", "shippingbox")
        .tip(Some(TooltipSpec::new("Extensions")))
        .selected(selected)
        .selected_fill(Role::FillShellControl)
        .on_frame(anchor(model, AnchorName::Extensions))
        .on_click(move |_, _, cx| toggle.update(cx, |model, cx| model.toggle_popover(PopoverName::Extensions, cx)))
        .into_any_element()
}

/// The sidebar's bottom row. With spaces, as Arc's: downloads and
/// extensions on the left, a button per space in the middle, New Space and
/// ⋯ on the right. In a window without spaces (private), downloads on the
/// left and the other controls on the right. `width` is the row's.
pub fn sidebar_footer(
    model: &Entity<WindowModel>,
    width: f32,
    show_extensions: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if model.read(cx).state().active_space.is_some() {
        // Extensions lives beside the address. Only one button at a time
        // can report the anchor for its popover.
        let buttons = if show_extensions { 4.0 } else { 3.0 };
        let room = width - buttons * (geometry::CONTROL + Space::Hair.value());
        let switcher = crate::spaces::space_switcher(model, room, window, cx);
        return div()
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(Space::Hair.value()))
            .child(downloads_button(model, window, cx))
            .when(show_extensions, |row| row.child(extensions_button(model, cx)))
            .child(switcher)
            .children(crate::spaces::new_space_button(model, cx))
            .child(crate::spaces::more_button(model))
            .into_any_element();
    }
    let state = model.read(cx);
    let modal = state.snapshot().is_none_or(|s| s.modal.modal_browsing != Some(false));
    let on = |act: fn(&mut WindowModel, &mut gpui::Context<WindowModel>)| {
        let model = model.clone();
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| model.update(cx, act)
    };
    let menu_tip = TooltipSpec::new("Command menu");
    let menu_tip = if modal { menu_tip.detail("Normal mode: M") } else { menu_tip };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(Space::Hair.value()))
        .child(downloads_button(model, window, cx))
        .child(div().flex_1())
        .when(show_extensions, |row| row.child(extensions_button(model, cx)))
        .child(IconButton::new("footer-command", "Command menu", "command").tip(Some(menu_tip)).on_click(on(|model, cx| {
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
        .into_any_element()
}

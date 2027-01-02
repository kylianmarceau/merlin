//! The Downloads button, and the sidebar's bottom row for what its header
//! has no room for.

use std::rc::Rc;

use gpui::{AnyElement, App, ElementId, Entity, Window, div, prelude::*};
use merlin_protocol::DownloadState;
use merlin_state::format::overall_progress;
use merlin_state::geometry::Rect;
use merlin_state::store::{AnchorName, Panel, PopoverName};
use merlin_theme::Role;
use merlin_theme::motion::press_scale;
use merlin_theme::motion::telling::aside;
use merlin_theme::tokens::{geometry, space};
use merlin_ui::button::{Button, ButtonSize, ButtonVariant, IconButton, IconButtonSize, frame_probe, warmed};
use merlin_ui::feedback::{BadgeTone, ProgressRing, badge};
use merlin_ui::motion::{use_eased, use_knock};
use merlin_ui::popover::Frame;
use merlin_ui::press::Interaction;
use merlin_ui::rule::Divider;
use merlin_ui::sidebar::{download_arrow, download_mark, hover_dip};
use merlin_ui::style::{Radius, Tokens, color, pt, theme};
use merlin_ui::tooltip::{TooltipSpec, forget_tooltip, with_tooltip};

use crate::model::WindowModel;

/// Remembers where a popover's button is, to anchor the popover to it.
pub(crate) fn anchor(model: &Entity<WindowModel>, name: AnchorName) -> impl Fn(Frame, &mut Window, &mut App) + 'static {
    let model = model.clone();
    move |frame, _, cx| {
        let rect = Rect { x: frame.x.into(), y: frame.y.into(), width: frame.width.into(), height: frame.height.into() };
        model.update(cx, |model, cx| model.set_anchor(name, rect, cx));
    }
}

/// In the sidebar's header or its bottom row, a ringed arrow.
pub(crate) fn downloads_button(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> AnyElement {
    downloads(model, false, window, cx)
}

/// In the pill at the end of the tabs along the top, an arrow alone; the
/// ring is there only while files arrive.
pub(crate) fn pill_downloads(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> AnyElement {
    downloads(model, true, window, cx)
}

fn downloads(model: &Entity<WindowModel>, pill: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let id = ElementId::from("downloads");
    let interaction = Interaction::of(&id, window, cx);
    let pressed = interaction.pressed(cx);
    let focused = window.last_input_was_keyboard() && interaction.focus.is_focused(window);
    let over = interaction.hovered(cx);
    // A file that lands knocks the arrow down, and so does one that is here.
    let came = model.read(cx).state().download_landings + model.read(cx).corner.came();
    let knock = use_knock("downloads-knock", came, aside::PUSH, aside::landed(), theme.reduce_motion, window, cx);
    let scale = interaction.scale(press_scale::ICON, window, cx);
    let state = model.read(cx);
    let selected = state.state().popover == Some(PopoverName::Downloads);
    let running: Vec<_> =
        state.snapshot().map(|s| s.downloads.iter().filter(|d| d.state == DownloadState::Progress).collect()).unwrap_or_default();
    let count = running.len();
    let progress = overall_progress(&running.iter().map(|d| (d.received, d.total)).collect::<Vec<_>>());
    let paused = count > 0 && running.iter().all(|d| d.status.as_deref() == Some("paused"));
    let ring = count > 0 || state.downloads_finishing;
    let tone = if paused { Role::IconSecondary } else { Role::IconPrimary };
    let dip = hover_dip((over || focused) && !ring && !theme.reduce_motion, window, cx);
    let (width, height, radius) = if pill {
        (geometry::PILL_BUTTON, geometry::CONTROL_COMPACT, Radius::Pill)
    } else {
        (geometry::CONTROL, geometry::CONTROL, Radius::Control)
    };
    let ink = color(theme.colors.get(tone));
    // The plain arrow gives way to the ringed one.
    let ringed = if pill { use_eased("downloads-ringed", ring, theme.reduce_motion, window, cx) as f32 } else { 1.0 };
    let plain = (ringed < 1.0).then(|| {
        let slot = div().absolute().inset_0().flex().items_center().justify_center();
        slot.opacity(1.0 - ringed).child(download_arrow(ink, dip))
    });
    let mark = div()
        .relative()
        .w(pt(width))
        .h(pt(height))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .scale(scale)
        .top(pt(knock as f32))
        .children(plain)
        .children((ringed > 0.0).then(|| div().opacity(ringed).child(download_mark(ink, ring || pill, dip))))
        .when(ring, |slot| {
            let value = if count > 0 { progress } else { Some(1.0) };
            slot.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(ProgressRing::new("downloads-ring", value, geometry::DOWNLOAD_MARK).bare().muted(paused)),
            )
        })
        .when(count > 1, |slot| {
            slot.child(div().absolute().top(pt(-space::HAIR)).right(pt(-space::HAIR)).child(badge(
                count.to_string(),
                BadgeTone::Accent,
                &theme,
            )))
        });
    let resting = !selected && !pressed;
    let warm = warmed(&id, Role::FillTransparent, Role::FillHover, over && resting, &theme, window, cx);
    let fill = if selected {
        color(theme.colors.get(Role::FillShellControl))
    } else if pressed {
        color(theme.colors.get(Role::FillPressed))
    } else {
        warm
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
        .h(pt(height))
        .radius(radius)
        .bg(fill)
        .child(mark)
        .when(focused, |button| {
            button.child(
                div()
                    .absolute()
                    .inset_0()
                    .radius(radius)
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
    let selected = crate::pinned::list_is_open(state);
    let toggle = model.clone();
    IconButton::new("footer-extensions", "Extensions", "puzzlepiece")
        .tip(Some(TooltipSpec::new("Extensions")))
        .selected(selected)
        .selected_fill(Role::FillShellControl)
        .on_frame(anchor(model, AnchorName::Extensions))
        .on_click(move |_, _, cx| toggle.update(cx, |model, cx| model.toggle_popover(PopoverName::Extensions, cx)))
        .into_any_element()
}

/// What the sidebar's header leaves for its bottom row: Extensions when the
/// toolbar has none, and Downloads and More in a sidebar too narrow for
/// them. Private windows, without More, keep the command menu, Library and
/// Settings here. A sidebar out of the window's edge has the way to keep it
/// open here, as strong as `keep`. `None` when there is nothing to hold.
pub fn sidebar_footer(
    model: &Entity<WindowModel>,
    in_header: usize,
    show_extensions: bool,
    keep: f32,
    width: f32,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let state = model.read(cx);
    let spaces = state.state().active_space.is_some();
    let modal = state.snapshot().is_none_or(|s| s.modal.modal_browsing != Some(false));
    if keep <= 0.0 {
        forget_tooltip(KEEP_TIP, window, cx);
        forget_tooltip((ElementId::from("peek-keep-open"), "tip"), window, cx);
    }
    let downloads = in_header < 1;
    let more = spaces && in_header < 2;
    if spaces && !downloads && !more && !show_extensions {
        // The row is only for this, and folds away with it.
        return (keep > 0.0).then(|| {
            div()
                .mx(pt(space::XS - geometry::HAIRLINE))
                .h(pt(geometry::CONTROL * keep))
                .overflow_hidden()
                .child(div().h(pt(geometry::CONTROL)).flex().items_center().child(keep_open(model, true, keep, window, cx)))
                .into_any_element()
        });
    }
    // The others keep their places as this one comes and goes.
    let others = usize::from(downloads) + usize::from(show_extensions) + if spaces { usize::from(more) } else { 3 };
    let room = width - others as f32 * (geometry::CONTROL + space::SM);
    let keep = (keep > 0.0).then(|| keep_open(model, room >= geometry::KEEP_OPEN, keep, window, cx));
    let gap = if spaces { space::XS + geometry::HAIRLINE } else { space::HAIR };
    let pins = show_extensions
        .then(|| {
            let room = if keep.is_some() { room - geometry::CONTROL - space::SM } else { room };
            crate::pinned::pinned_extensions(model, (IconButtonSize::Regular, Radius::Control), room, space::HAIR, window, cx)
        })
        .flatten();
    let trailing = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(gap))
        .children(pins)
        .when(show_extensions, |row| row.child(extensions_button(model, cx)))
        .when(more, |row| row.child(crate::spaces::more_button(model)));
    let trailing = if spaces { trailing } else { private_controls(trailing, modal, model) };
    Some(
        div()
            .mx(pt(space::XS - geometry::HAIRLINE))
            .flex()
            .flex_col()
            .gap(pt(space::SM))
            .child(Divider::horizontal().tone(Role::SidebarRule))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .when(downloads, |row| row.child(downloads_button(model, window, cx)))
                    .children(keep)
                    .child(div().flex_1())
                    .child(trailing),
            )
            .into_any_element(),
    )
}

const KEEP_TIP: &str = "peek-keep-tip";

/// Keeps a sidebar that is only out for a moment, with its name where
/// there is room.
pub(crate) fn keep_open(
    model: &Entity<WindowModel>,
    named: bool,
    strength: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let press = model.clone();
    let keep = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
        press.update(cx, |model, cx| {
            model.command("sidebar", cx);
        });
    };
    // Kept, the button goes from under the pointer.
    let tip = (strength >= 1.0).then(|| TooltipSpec::new("Keep sidebar open").keys(["⌘", "S"]));
    let button = div().id("peek-keep").flex_none().opacity(strength);
    if !named {
        let icon = IconButton::new("peek-keep-open", "Keep sidebar open", "sidebar.left").tip(tip).on_click(keep);
        return button.child(icon).into_any_element();
    }
    let label = Button::new("peek-keep-open", "Keep open")
        .size(ButtonSize::Small)
        .variant(ButtonVariant::Ghost)
        .icon("sidebar.left")
        .on_click(keep);
    with_tooltip(button.child(label), KEEP_TIP, tip, window, cx).into_any_element()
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

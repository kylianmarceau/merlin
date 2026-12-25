//! Merlin's key mode and the keys typed so far (`window/StatusLine.tsx`),
//! on a small plate over the page's bottom corner: the page keeps its size
//! as it comes and goes. After a pause mid-sequence it lists the keys that
//! can follow, like which-key. Command results and browser errors appear
//! briefly in the same place.

use gpui::{AnyElement, App, Entity, IntoElement, ParentElement, Styled, Window, div, prelude::*};
use merlin_state::status_line::StatusLine;
use merlin_theme::Role;
use merlin_theme::motion::{curve, duration, presence};
use merlin_theme::tokens::geometry;
use merlin_ui::motion::{use_shown, use_tween};
use merlin_ui::rule::KeyCap;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, pt, text, theme};
use merlin_ui::surface::{Elevation, Panel};

use crate::model::WindowModel;

/// The plate, over the foot of its parent, or `None` when it has gone.
pub fn status_line(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let theme = theme(cx);
    let state = model.read(cx).state();
    let line = state.snapshot.as_ref().and_then(|s| StatusLine::of(&s.modal, state.status_message.as_ref()));
    let coming = line.is_some();
    let lengths = (duration::BASE, duration::FAST);
    let (line, there) = use_shown("status-line", line, lengths, curve::ENTER, theme.reduce_motion, window, cx)?;
    // It grows into place, but only fades as it goes.
    let from = presence::POPOVER.scale_from;
    let scale = if coming { from + (1.0 - from) * there } else { 1.0 };
    let listing = if line.next.is_empty() { 0.0 } else { 1.0 };
    let listed = use_tween("status-keys", listing, duration::BASE, curve::ENTER, theme.reduce_motion, window, cx);
    let spoken = [line.mode.as_deref(), Some(line.pending.as_str()), line.message.as_ref().map(|m| m.text.as_str())];
    let spoken = spoken.into_iter().flatten().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ");
    let keys = line.next.into_iter().map(|key| {
        let does = text(key.description, TextVariant::Caption, Some(Role::TextSecondary), &theme).whitespace_nowrap();
        div().flex().flex_row().items_center().gap_t(Space::Xs).opacity(listed as f32).child(KeyCap(key.keys.into())).child(does)
    });
    let said = line.message.map(|message| {
        let tone = if message.is_error { Role::TextDanger } else { Role::TextSecondary };
        text(message.text, TextVariant::Caption, Some(tone), &theme).min_w_0()
    });
    // Solid on glass too: small text over any page has to be read at a glance.
    let plate = Panel::new()
        .fill(Role::SurfacePopoverSolid)
        .radius(Radius::Control)
        .elevation(Elevation::Menu)
        .border(Some(Role::SurfaceBorder))
        .max_w_full()
        .min_h(pt(geometry::MESSAGE))
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_t(Space::Md)
        .pad_x(Space::Md)
        .pad_y(Space::Xs)
        .children(line.mode.map(|mode| text(mode, TextVariant::Label, Some(Role::TextAccent), &theme)))
        .when(!line.pending.is_empty(), |plate| plate.child(text(line.pending, TextVariant::Caption, None, &theme)))
        .children(keys)
        .children(said);
    Some(
        div()
            .absolute()
            .left(pt(Space::Md.value()))
            .right(pt(Space::Md.value()))
            .bottom(pt(Space::Md.value()))
            .flex()
            .flex_row()
            .child(
                div()
                    .id("status-line")
                    .role(gpui::Role::Status)
                    .aria_label(spoken)
                    .max_w_full()
                    .opacity(there as f32)
                    .scale(scale as f32)
                    .child(plate),
            )
            .into_any_element(),
    )
}

//! Merlin's key mode and the keys typed so far (`window/StatusLine.tsx`).
//! After a pause mid-sequence it lists the keys that can follow, like
//! which-key. Command results and browser errors appear briefly in the
//! same line.

use gpui::{AnyElement, App, Entity, IntoElement, ParentElement, Styled, div, prelude::FluentBuilder};
use merlin_theme::Role;
use merlin_ui::rule::KeyCap;
use merlin_ui::style::{Space, TextVariant, Tokens, text, theme};

use crate::model::WindowModel;

/// The line, or `None` when it has nothing to say.
pub fn status_line(model: &Entity<WindowModel>, cx: &mut App) -> Option<AnyElement> {
    let theme = theme(cx);
    let state = model.read(cx);
    let modal = state.snapshot()?.modal.clone();
    let message = state.state().status_message.clone();
    let next = modal.which_key.clone().unwrap_or_default();
    let show_mode = modal.mode != "Normal" || !modal.pending.is_empty() || !next.is_empty();
    if !show_mode && message.is_none() {
        return None;
    }
    let keys = (!next.is_empty()).then(|| {
        div().flex().flex_row().flex_wrap().gap_t(Space::Md).pad_x(Space::Md).pad_top(Space::Xs).children(next.into_iter().map(
            |k| {
                div().flex().flex_row().items_center().gap_t(Space::Xs).child(KeyCap(k.keys.into())).child(text(
                    k.description,
                    TextVariant::Caption,
                    Some(Role::TextSecondary),
                    &theme,
                ))
            },
        ))
    });
    let line = div()
        .flex()
        .flex_row()
        .gap_t(Space::Md)
        .pad_x(Space::Md)
        .pad_y(Space::Xs)
        .when(show_mode, |line| line.child(text(modal.mode.clone(), TextVariant::Label, Some(Role::TextAccent), &theme)))
        .when(!modal.pending.is_empty(), |line| {
            line.child(div().flex_1().min_w_0().overflow_hidden().child(text(
                modal.pending.clone(),
                TextVariant::Caption,
                None,
                &theme,
            )))
        })
        .when_some(message, |line, message| {
            let tone = if message.is_error { Role::TextDanger } else { Role::TextSecondary };
            line.child(div().flex_1().min_w_0().child(text(message.text, TextVariant::Caption, Some(tone), &theme)))
        });
    Some(div().edge_top(Role::ToolbarDivider, &theme).children(keys).child(line).into_any_element())
}

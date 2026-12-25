//! The keys that open a page's links, over the page: they pop in from the
//! top, fall away as other letters are typed, and the one chosen swells
//! into its link.

use std::time::Instant;

use gpui::{AnyElement, App, Entity, Window, div, prelude::*};
use merlin_protocol::Tab;
use merlin_theme::Role;
use merlin_theme::motion::hint;
use merlin_ui::page_hints::Hints;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, pt, text, theme};

use crate::model::WindowModel;

/// The hints over the active page.
pub fn hints(model: &Entity<WindowModel>, tab: &Tab, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let theme = theme(cx);
    let state = window.use_keyed_state("page-hints", cx, |_, _| Hints::default());
    let read = model.read(cx);
    let modal = read.snapshot().map(|s| &s.modal);
    let list = modal.and_then(|m| m.hints.as_deref()).unwrap_or_default();
    let typed = modal.and_then(|m| m.hint_prefix.as_deref()).unwrap_or_default();
    if list.is_empty() && state.read(cx).shown.is_empty() {
        return None;
    }
    let key = read.host.and_then(merlin_macos::input::last_key).filter(|(_, at)| at.elapsed() < hint::KEY).map(|(key, _)| key);
    let (list, typed) = (list.to_vec(), typed.to_owned());
    let now = Instant::now();
    let reduce = theme.reduce_motion;
    let (drawn, moving) = state.update(cx, |state, _| {
        state.step(&tab.id, &list, &typed, key, now);
        if reduce {
            state.shown.retain(|s| !s.leaving());
        }
        let drawn: Vec<_> =
            state.shown.iter().map(|shown| (shown.hint.clone(), if reduce { (1.0, 1.0) } else { shown.look(now) })).collect();
        let moving = !reduce && state.shown.iter().any(|s| s.moving(now));
        (drawn, moving)
    });
    if moving {
        window.request_animation_frame();
    }
    let badges = drawn.into_iter().map(|(hint, (seen, scale))| {
        let done = if hint.label.starts_with(&typed) { typed.len() } else { 0 };
        let (typed, left) = hint.label.split_at(done);
        let letters = |letters: &str| text(letters.to_owned(), TextVariant::Label, Some(Role::HintText), &theme);
        div()
            .absolute()
            .left(pt(hint.x as f32))
            .top(pt(hint.y as f32))
            .pad_x(Space::Xs)
            .radius(Radius::Xs)
            .fill(Role::HintFill, &theme)
            .edge(Role::HintBorder, &theme)
            .flex()
            .flex_row()
            .opacity(seen as f32)
            .when(scale != 1.0, |badge| badge.scale(scale as f32))
            .when(!typed.is_empty(), |badge| badge.child(letters(typed).opacity(hint::TYPED)))
            .child(letters(left))
    });
    Some(div().absolute().inset_0().children(badges).into_any_element())
}

//! What closes the window's open popovers (`OutsidePress` in
//! `ShellInteraction.swift`): Escape closes the newest one that asks for it,
//! wherever the focus is, the page included, and goes no further; the
//! window losing focus closes them all. A press outside one is the
//! popover's own `on_mouse_down_out`, which GPUI also sees over pages.
//!
//! A popover registers each frame it is drawn. Its entry lives as long as
//! a token kept in its element state, so a popover that stops being drawn
//! drops out on its own.

use std::rc::{Rc, Weak};

use gpui::{App, ElementId, Global, IntoElement, Window, WindowId};

/// Why a popover is asked to close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseReason {
    /// A press outside it, the page included.
    Press,
    Escape,
    /// The window went to the back.
    Blur,
}

/// Asks a popover to close.
pub type OnClose = Rc<dyn Fn(CloseReason, &mut Window, &mut App)>;

struct Entry {
    window: WindowId,
    order: u64,
    escape: bool,
    alive: Weak<Token>,
    close: OnClose,
}

/// Kept in a popover's element state while it is drawn.
#[derive(Debug)]
pub struct Token {
    order: u64,
}

#[derive(Default)]
struct Dismissers {
    entries: Vec<Entry>,
    next: u64,
}

impl Global for Dismissers {}

/// Registers the popover under `id` for this frame. `escape` lets Escape
/// close it; the address field's own suggestions leave Escape to the field.
pub fn register(id: impl Into<ElementId>, escape: bool, close: OnClose, window: &mut Window, cx: &mut App) {
    let next = cx.default_global::<Dismissers>().next;
    let token = window.use_keyed_state(id, cx, |_, _| Rc::new(Token { order: next }));
    let token = token.read(cx).clone();
    let window_id = window.window_handle().window_id();
    let dismissers = cx.default_global::<Dismissers>();
    if token.order == dismissers.next {
        dismissers.next += 1;
    }
    dismissers.entries.retain(|entry| entry.alive.strong_count() > 0 && entry.order != token.order);
    dismissers.entries.push(Entry { window: window_id, order: token.order, escape, alive: Rc::downgrade(&token), close });
    dismissers.entries.sort_by_key(|entry| entry.order);
}

fn live(window: WindowId, cx: &mut App) -> Vec<(u64, bool, OnClose)> {
    let Some(dismissers) = cx.try_global::<Dismissers>() else {
        return Vec::new();
    };
    dismissers
        .entries
        .iter()
        .filter(|entry| entry.window == window && entry.alive.strong_count() > 0)
        .map(|entry| (entry.order, entry.escape, entry.close.clone()))
        .collect()
}

/// Escape was pressed in `window`: closes the newest popover that takes
/// Escape, and says whether one did (the key then goes no further).
pub fn escape(window: &mut Window, cx: &mut App) -> bool {
    let entries = live(window.window_handle().window_id(), cx);
    let Some((_, _, close)) = entries.into_iter().rev().find(|(_, escape, _)| *escape) else {
        return false;
    };
    close(CloseReason::Escape, window, cx);
    true
}

/// `window` went to the back: every popover in it closes.
pub fn blur(window: &mut Window, cx: &mut App) {
    for (_, _, close) in live(window.window_handle().window_id(), cx).into_iter().rev() {
        close(CloseReason::Blur, window, cx);
    }
}

/// Whether any popover is open in `window`.
pub fn any_open(window: &Window, cx: &App) -> bool {
    let id = window.window_handle().window_id();
    cx.try_global::<Dismissers>()
        .is_some_and(|d| d.entries.iter().any(|entry| entry.window == id && entry.alive.strong_count() > 0))
}

/// A window's root: Escape closes the newest pop-over that Escape closes
/// before anything else hears it (a page included: GPUI is offered keys
/// ahead of the page), and the window's tooltip is drawn above `content`.
/// Call [`blur`] when the window goes to the back.
pub fn window_root(content: impl IntoElement, window: &mut Window, cx: &mut App) -> impl IntoElement {
    use gpui::{InteractiveElement, ParentElement, Styled, div};
    let size = window.viewport_size();
    let tips = crate::tooltip::tooltip_layer((f32::from(size.width), f32::from(size.height)), false, window, cx);
    div()
        .size_full()
        .relative()
        .capture_key_down(|event, window, cx| {
            let keys = &event.keystroke;
            if keys.key == "escape" && !keys.modifiers.modified() && escape(window, cx) {
                cx.stop_propagation();
            }
        })
        .child(content)
        .child(tips)
}

//! Pressing, hovering and focusing a control (`interaction.ts`,
//! `Pressable.tsx`): the state a control draws from, kept between frames.

use gpui::{App, Div, ElementId, Entity, FocusHandle, MouseButton, Stateful, Window, prelude::*};

/// Whether a control is held down, and its keyboard focus.
#[derive(Clone, Debug)]
pub struct Interaction {
    pressed: Entity<bool>,
    hovered: Entity<bool>,
    pub focus: FocusHandle,
}

impl Interaction {
    /// The state kept for the control `id`.
    pub fn of(id: &ElementId, window: &mut Window, cx: &mut App) -> Self {
        let pressed = window.use_keyed_state((id.clone(), "pressed"), cx, |_, _| false);
        let hovered = window.use_keyed_state((id.clone(), "hovered"), cx, |_, _| false);
        let focus = window.use_keyed_state((id.clone(), "focus"), cx, |_, cx| cx.focus_handle().tab_stop(true)).read(cx).clone();
        Self { pressed, hovered, focus }
    }

    pub fn pressed(&self, cx: &App) -> bool {
        *self.pressed.read(cx)
    }

    /// The pointer is over it.
    pub fn hovered(&self, cx: &App) -> bool {
        *self.hovered.read(cx)
    }

    /// It, or something inside it, has keyboard focus.
    pub fn focus_within(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    /// Tracks only the pointer over `element`, for a row whose own buttons
    /// count as part of it.
    pub fn watch_hover(&self, element: Stateful<Div>) -> Stateful<Div> {
        let hovered = self.hovered.clone();
        element.on_hover(move |over, _, cx| {
            hovered.update(cx, |held, cx| {
                if *held != *over {
                    *held = *over;
                    cx.notify();
                }
            });
        })
    }

    /// Tracks presses, the pointer and focus on `element`: down sets
    /// pressed, up anywhere clears it. A press on a control never reaches
    /// what it sits on, such as a window drag region.
    pub fn wire(&self, element: Stateful<Div>, enabled: bool) -> Stateful<Div> {
        let element = self.watch_hover(element.track_focus(&self.focus));
        if !enabled {
            return element;
        }
        let set = |pressed: Entity<bool>, value: bool| {
            move |_: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
                cx.stop_propagation();
                pressed.update(cx, |held, cx| {
                    if *held != value {
                        *held = value;
                        cx.notify();
                    }
                });
            }
        };
        let release = |pressed: Entity<bool>| {
            move |_: &gpui::MouseUpEvent, _: &mut Window, cx: &mut App| {
                pressed.update(cx, |held, cx| {
                    if *held {
                        *held = false;
                        cx.notify();
                    }
                });
            }
        };
        element
            .on_mouse_down(MouseButton::Left, set(self.pressed.clone(), true))
            .on_mouse_up(MouseButton::Left, release(self.pressed.clone()))
            .on_mouse_up_out(MouseButton::Left, release(self.pressed.clone()))
    }
}

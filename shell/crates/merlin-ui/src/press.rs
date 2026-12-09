//! Pressing, hovering and focusing a control (`interaction.ts`,
//! `Pressable.tsx`): the state a control draws from, kept between frames.

use gpui::{prelude::*, App, ElementId, Entity, FocusHandle, MouseButton, Stateful, Window, Div};

/// Whether a control is held down, and its keyboard focus.
#[derive(Clone, Debug)]
pub struct Interaction {
    pressed: Entity<bool>,
    pub focus: FocusHandle,
}

impl Interaction {
    /// The state kept for the control `id`.
    pub fn of(id: &ElementId, window: &mut Window, cx: &mut App) -> Self {
        let pressed = window.use_keyed_state((id.clone(), "pressed"), cx, |_, _| false);
        let focus = window
            .use_keyed_state((id.clone(), "focus"), cx, |_, cx| cx.focus_handle().tab_stop(true))
            .read(cx)
            .clone();
        Self { pressed, focus }
    }

    pub fn pressed(&self, cx: &App) -> bool {
        *self.pressed.read(cx)
    }

    /// Tracks presses and focus on `element`: down sets pressed, up
    /// anywhere clears it.
    pub fn wire(&self, element: Stateful<Div>, enabled: bool) -> Stateful<Div> {
        let element = element.track_focus(&self.focus);
        if !enabled {
            return element;
        }
        let set = |pressed: Entity<bool>, value: bool| {
            move |_: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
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

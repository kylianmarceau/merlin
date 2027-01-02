//! Pressing, hovering and focusing a control (`interaction.ts`,
//! `Pressable.tsx`): the state a control draws from, kept between frames.

use std::time::Instant;

use gpui::{App, Div, ElementId, Entity, FocusHandle, MouseButton, Stateful, Window, prelude::*};

use crate::motion::Dip;
use crate::scroll_calm::ScrollCalm;
use crate::style::theme;

/// Whether a control is held down, and its keyboard focus.
#[derive(Clone, Debug)]
pub struct Interaction {
    press: Entity<Dip>,
    hovered: Entity<bool>,
    calm: Option<Entity<ScrollCalm>>,
    pub focus: FocusHandle,
}

impl Interaction {
    /// The state kept for the control `id`.
    pub fn of(id: &ElementId, window: &mut Window, cx: &mut App) -> Self {
        let press = window.use_keyed_state((id.clone(), "pressed"), cx, |_, _| Dip::default());
        let hovered = window.use_keyed_state((id.clone(), "hovered"), cx, |_, _| false);
        let focus = window.use_keyed_state((id.clone(), "focus"), cx, |_, cx| cx.focus_handle().tab_stop(true)).read(cx).clone();
        Self { press, hovered, calm: None, focus }
    }

    /// A row of a list that scrolls: it doesn't light up in passing.
    pub fn calm(mut self, list: &Entity<ScrollCalm>) -> Self {
        self.calm = Some(list.clone());
        self
    }

    pub fn pressed(&self, cx: &App) -> bool {
        self.press.read(cx).held()
    }

    /// The size to draw what a press moves: 1 at rest, `depth` all the way
    /// down. Still with Reduce Motion, where the pressed fill says it.
    pub fn scale(&self, depth: f64, window: &mut Window, cx: &mut App) -> f32 {
        if self.press.read(cx).resting() {
            return 1.0;
        }
        let reduce = theme(cx).reduce_motion;
        let (dip, moving) = self.press.update(cx, |press, _| press.tick(Instant::now(), reduce));
        if moving {
            window.request_animation_frame();
        }
        (1.0 - (1.0 - depth) * dip) as f32
    }

    /// Dips and comes back, as for a click made with the keyboard.
    pub fn tap(&self, cx: &mut App) {
        self.press.update(cx, |press, cx| {
            press.press();
            press.release();
            cx.notify();
        });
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
        let (hovered, calm) = (self.hovered.clone(), self.calm.clone());
        element.on_hover(move |over, _, cx| {
            if let Some(calm) = &calm {
                calm.update(cx, |calm, cx| calm.hover(&hovered, *over, cx));
                return;
            }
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
        if enabled { self.press_on(element) } else { element }
    }

    /// Tracks only presses on `element`, for one of a group that has the
    /// keyboard's focus as a whole.
    pub fn press_on(&self, element: Stateful<Div>) -> Stateful<Div> {
        let press = self.press.clone();
        let release = |press: Entity<Dip>| {
            move |_: &gpui::MouseUpEvent, _: &mut Window, cx: &mut App| {
                press.update(cx, |press, cx| {
                    if press.held() {
                        press.release();
                        cx.notify();
                    }
                });
            }
        };
        element
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                cx.stop_propagation();
                press.update(cx, |press, cx| {
                    press.press();
                    cx.notify();
                });
            })
            .on_mouse_up(MouseButton::Left, release(self.press.clone()))
            .on_mouse_up_out(MouseButton::Left, release(self.press.clone()))
    }
}

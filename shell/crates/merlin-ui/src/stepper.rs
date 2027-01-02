//! A number between a − and a +, such as a page's zoom. Held, a button keeps
//! going, quicker and quicker; dragged, the number steps along. At either
//! end it is knocked aside and glows amber. A click on the number itself
//! goes back to its usual value.

use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, DispatchPhase, ElementId, Entity, HitboxBehavior, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Role as AxRole, SharedString, Task, Window, canvas, div, prelude::*,
};
use merlin_theme::motion::controls::stepper as motion;
use merlin_theme::motion::{Curve, press_scale};
use merlin_theme::tokens::{geometry, opacity, space};
use merlin_theme::{Role, Theme};

use crate::button::{IconButton, warmed};
use crate::feel::tick_trackpad;
use crate::motion::SpringValue;
use crate::press::Interaction;
use crate::roll::{Face, rolling};
use crate::style::{Radius, TextVariant, Tokens, Weight, color, pt, theme};

/// Takes one step, up or down.
type OnStep = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type OnHome = Rc<dyn Fn(&mut Window, &mut App)>;

/// A hand pulling the number along.
#[derive(Clone, Copy, Debug)]
struct Pull {
    from: Pixels,
    steps: i32,
    moved: bool,
}

impl Pull {
    /// Where the steps it has asked for would be with the hand at `x`.
    fn wants(&mut self, x: Pixels) -> i32 {
        let far = f32::from(x - self.from);
        self.moved |= far.abs() > motion::DRAG_FROM;
        if self.moved { (far / motion::DRAG).round() as i32 } else { self.steps }
    }

    /// An end was reached: from here, the way back counts at once.
    fn stops(&mut self, x: Pixels) {
        self.from = x - pt(self.steps as f32 * motion::DRAG);
    }
}

struct Stepping {
    /// Steps for as long as its button is held.
    held: Option<Task<()>>,
    pull: Option<Pull>,
    /// The click that ends a drag is none.
    swallow: bool,
    knock: SpringValue,
    warned: Option<Instant>,
    ends: (bool, bool),
}

/// One step, unless it is at that end: then it is knocked, and false.
fn step(state: &Entity<Stepping>, up: bool, on_step: &OnStep, window: &mut Window, cx: &mut App) -> bool {
    let ends = state.read(cx).ends;
    if if up { ends.1 } else { ends.0 } {
        state.update(cx, |state, cx| {
            state.knock.push(if up { motion::KNOCK } else { -motion::KNOCK });
            state.warned = Some(Instant::now());
            cx.notify();
        });
        tick_trackpad(cx);
        return false;
    }
    on_step(up, window, cx);
    true
}

/// Steps at once, and goes on after a moment for as long as it is held.
fn hold(state: &Entity<Stepping>, up: bool, on_step: OnStep, window: &mut Window, cx: &mut App) {
    if !step(state, up, &on_step, window, cx) {
        return;
    }
    let weak = state.downgrade();
    let going = window.spawn(cx, async move |cx| {
        cx.background_executor().timer(motion::HOLD).await;
        let mut every = motion::EVERY;
        loop {
            let went = cx.update(|window, cx| weak.upgrade().is_some_and(|state| step(&state, up, &on_step, window, cx)));
            if !went.unwrap_or(false) {
                break;
            }
            cx.background_executor().timer(every).await;
            every = every.mul_f64(motion::QUICKENS).max(motion::FASTEST);
        }
    });
    state.update(cx, |state, _| state.held = Some(going));
}

/// Listens over what it fills for a button being held.
fn holds(state: Entity<Stepping>, up: bool, on_step: OnStep) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds: Bounds<Pixels>, hitbox, window, _| {
            let begins = state.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left && hitbox.is_hovered(window) {
                    hold(&begins, up, on_step.clone(), window, cx);
                }
            });
            let leaves = state.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && !bounds.contains(&event.position) && leaves.read(cx).held.is_some() {
                    leaves.update(cx, |state, _| state.held = None);
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && state.read(cx).held.is_some() {
                    state.update(cx, |state, _| state.held = None);
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

/// Listens over the number for a hand that pulls it along.
fn pulls(state: Entity<Stepping>, on_step: OnStep) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let begins = state.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left && hitbox.is_hovered(window) {
                    begins.update(cx, |state, _| {
                        state.pull = Some(Pull { from: event.position.x, steps: 0, moved: false });
                        state.swallow = false;
                    });
                }
            });
            let moves = state.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || !event.dragging() {
                    return;
                }
                let Some(mut pull) = moves.read(cx).pull else { return };
                let wants = pull.wants(event.position.x);
                while pull.steps != wants {
                    let up = wants > pull.steps;
                    if !step(&moves, up, &on_step, window, cx) {
                        pull.stops(event.position.x);
                        break;
                    }
                    pull.steps += if up { 1 } else { -1 };
                }
                moves.update(cx, |state, _| state.pull = Some(pull));
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && state.read(cx).pull.is_some() {
                    state.update(cx, |state, _| state.swallow = state.pull.take().is_some_and(|pull| pull.moved));
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

/// The number's own button: its id, and what a click on it does.
struct Home {
    id: ElementId,
    press: OnHome,
}

#[derive(IntoElement)]
pub struct Stepper {
    value: SharedString,
    ends: (bool, bool),
    less: IconButton,
    more: IconButton,
    home: Home,
    on_step: OnStep,
}

debug_fields!(Stepper { value, ends, less, more });

impl Stepper {
    /// `value` between the buttons `less` and `more`, which `on_step` acts
    /// for. A click on the number, whose button is `home`, does `on_home`.
    pub fn new(
        home: impl Into<ElementId>,
        value: impl Into<SharedString>,
        (less, more): (IconButton, IconButton),
        on_step: impl Fn(bool, &mut Window, &mut App) + 'static,
        on_home: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        let home = Home { id: home.into(), press: Rc::new(on_home) };
        Self { value: value.into(), ends: (false, false), less, more, home, on_step: Rc::new(on_step) }
    }
    /// It is at its smallest, or its largest.
    pub fn ends(mut self, least: bool, most: bool) -> Self {
        self.ends = (least, most);
        self
    }
}

impl RenderOnce for Stepper {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let id = self.home.id.clone();
        let state = window.use_keyed_state((id.clone(), "steps"), cx, |_, _| Stepping {
            held: None,
            pull: None,
            swallow: false,
            knock: SpringValue::at(motion::knock(), 0.0).resting_within(0.02, 0.5),
            warned: None,
            ends: self.ends,
        });
        let now = Instant::now();
        let (knock, warns, moving) = state.update(cx, |state, _| {
            state.ends = self.ends;
            let warned = state.warned.map(|at| now.duration_since(at)).filter(|since| *since < motion::WARNS);
            if warned.is_none() {
                state.warned = None;
            }
            let warns = warned.map_or(0.0, |since| 1.0 - since.as_secs_f64() / motion::WARNS.as_secs_f64());
            let knock = if theme.reduce_motion {
                state.knock.jump(0.0);
                0.0
            } else {
                state.knock.tick(now)
            };
            (knock as f32, Curve::SinInOut.ease(warns) as f32, state.knock.moving() || warned.is_some())
        });
        if moving {
            window.request_animation_frame();
        }
        let side = |button: IconButton, up: bool, at_end: bool| {
            let (steps, on_step) = (state.clone(), self.on_step.clone());
            // The pointer's press has been taken already, as it went down.
            let button = button.on_click(move |event, window, cx| {
                if !matches!(event, ClickEvent::Mouse(_)) {
                    step(&steps, up, &on_step, window, cx);
                }
            });
            div().relative().flex_none().when(at_end, |side| side.opacity(opacity::DISABLED)).child(button).child(holds(
                state.clone(),
                up,
                self.on_step.clone(),
            ))
        };
        let less = side(self.less, false, self.ends.0);
        let more = side(self.more, true, self.ends.1);
        div()
            .size_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(less)
            .child(number(&self.value, self.home, &state, self.on_step.clone(), (knock, warns), &theme, window, cx))
            .child(more)
    }
}

/// The number: it rolls, is knocked aside by `knock` points and is amber by
/// `warns`.
#[allow(clippy::too_many_arguments, reason = "what it says, does and looks like")]
fn number(
    value: &SharedString,
    home: Home,
    state: &Entity<Stepping>,
    on_step: OnStep,
    (knock, warns): (f32, f32),
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let interaction = Interaction::of(&home.id, window, cx);
    let scale = interaction.scale(press_scale::CONTROL, window, cx);
    let focused = window.last_input_was_keyboard() && interaction.focus.is_focused(window);
    let warm = warmed(&home.id, Role::FillTransparent, Role::FillHover, interaction.hovered(cx), theme, window, cx);
    let face = |tone| Face { variant: TextVariant::Label, tone, weight: Weight::Medium, size: None };
    let plain = rolling((home.id.clone(), "number"), value.clone(), face(Role::TextPrimary), theme, window, cx);
    let amber = (warns > 0.0).then(|| {
        let words = rolling((home.id.clone(), "amber"), value.clone(), face(Role::TextWarning), theme, window, cx);
        div().absolute().inset_0().opacity(warns).child(words)
    });
    let words = div().relative().left(pt(knock)).scale(scale);
    let words = words.child(div().opacity(1.0 - warns).child(plain)).children(amber);
    let plate = div()
        .id(home.id.clone())
        .role(AxRole::Button)
        .aria_label(value.clone())
        .relative()
        .flex_none()
        .h(pt(geometry::CONTROL - space::HAIR))
        .px(pt(space::MD))
        .radius(Radius::Pill)
        .flex()
        .items_center()
        .justify_center()
        .bg(warm)
        .border(pt(geometry::HAIRLINE))
        .border_color(color(theme.colors.get(if focused { Role::FocusRing } else { Role::FillTransparent })))
        .cursor_ew_resize()
        .child(words)
        .child(pulls(state.clone(), on_step));
    let (tapped, press, clicks) = (interaction.clone(), home.press, state.clone());
    interaction
        .wire(plate, true)
        .on_click(move |event, window, cx| {
            if clicks.update(cx, |state, _| std::mem::take(&mut state.swallow)) {
                return;
            }
            if matches!(event, ClickEvent::Keyboard(_)) {
                tapped.tap(cx);
            }
            press(window, cx);
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_steps_every_so_many_points_and_turns_round_at_an_end() {
        let mut pull = Pull { from: pt(100.0), steps: 0, moved: false };
        assert_eq!(pull.wants(pt(103.0)), 0, "a click with a shaky hand is still a click");
        assert_eq!(pull.wants(pt(100.0 + motion::DRAG)), 1);
        assert_eq!(pull.wants(pt(100.0 - 2.0 * motion::DRAG)), -2);
        pull.steps = 3;
        pull.stops(pt(400.0));
        assert_eq!(pull.wants(pt(400.0)), 3);
        assert_eq!(pull.wants(pt(400.0 - motion::DRAG)), 2, "the way back counts at once");
    }
}

//! A slider with some give (`Choice.tsx`'s `Slider`): the thumb glides to
//! where its track is clicked, a drop carries the value over it while it is
//! dragged, it catches on the usual setting and stretches a little past
//! either end.

use std::cell::Cell;
use std::f32::consts::PI;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, ElementId, Entity, KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent,
    PathBuilder, Pixels, Role as AxRole, SharedString, Window, canvas, deferred, div, point, prelude::*,
};
use merlin_theme::motion::{controls::slider as motion, spring};
use merlin_theme::tokens::controls::{DROP, DROP_PIVOT, DROP_POINT, DROP_RISE, DROP_STANDS, MARK};
use merlin_theme::tokens::{geometry, opacity};
use merlin_theme::{Role, Theme};

use crate::feel::tick_trackpad;
use crate::motion::SpringValue;
use crate::press::Interaction;
use crate::roll::{Face, rolling};
use crate::style::{Radius, TextVariant, Tokens, Weight, color, pt, theme};
use crate::surface::{Elevation, drop_shadow};

type OnChange = Rc<dyn Fn(f64, &mut Window, &mut App)>;

/// How far one arrow key or VoiceOver step moves a 0 to 1 slider.
pub const SLIDER_STEP: f64 = 0.05;

/// The value one step up or down from `value`, on the steps themselves
/// (`slider.ts`); `None` when nothing should change.
pub fn stepped_value(value: f64, up: bool, disabled: bool) -> Option<f64> {
    if disabled {
        return None;
    }
    let steps = 1.0 / SLIDER_STEP;
    let next = ((value * steps).round() + if up { 1.0 } else { -1.0 }) / steps;
    let next = next.clamp(0.0, 1.0);
    ((next - value).abs() > f64::EPSILON).then_some(next)
}

/// Where along a slider of `width` a point `x` from its left edge puts it.
pub fn slider_value_at(x: f32, width: f32) -> f64 {
    reached(x, width).clamp(0.0, 1.0)
}

/// The same, past either end too.
fn reached(x: f32, width: f32) -> f64 {
    let thumb = geometry::SLIDER_THUMB;
    f64::from((x - thumb / 2.0) / (width - thumb).max(1.0))
}

/// Where a slider's thumb is at `value`, from its left edge.
pub fn slider_place(value: f32, width: f32) -> f32 {
    geometry::SLIDER_THUMB / 2.0 + (width - geometry::SLIDER_THUMB) * value
}

/// How far the track stretches for a hand `past` points over its end: less
/// and less, and never further than `most`.
fn stretch(past: f32, most: f32) -> f32 {
    past.signum() * most * (1.0 - (-past.abs() / motion::STRETCH_EASES).exp())
}

/// What a slider shows at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SliderPose {
    /// Where the thumb is, 0 to 1, on its way to the value.
    pub value: f32,
    /// How far past an end it is pulled, in points.
    pub give: f32,
    /// How much the pointer, and a press, have to say, 0 to 1.
    pub near: f32,
    pub held: f32,
}

/// A hand on the thumb.
#[derive(Clone, Copy, Debug)]
struct Hold {
    /// The track as it was pressed: it may move as its value is written out.
    frame: Bounds<Pixels>,
    last: Pixels,
    /// Where on the thumb it took hold.
    off: f32,
    since: Instant,
    caught: bool,
}

/// A slider between frames.
#[derive(Debug)]
struct Gliding {
    place: SpringValue,
    give: SpringValue,
    /// How far it gives past either end, in points.
    most: f32,
    near: SpringValue,
    held: SpringValue,
    /// How much of the drop is there, and where it is along the track.
    drop: SpringValue,
    trail: SpringValue,
    hold: Option<Hold>,
    /// The drop stays until then.
    until: Option<Instant>,
}

impl Gliding {
    fn at(value: f64, width: f32) -> Self {
        let points = |spring, at: f32| SpringValue::at(spring, f64::from(at)).resting_within(0.02, 0.5);
        Self {
            place: SpringValue::at(motion::glide(), value),
            give: points(motion::back(), 0.0),
            most: motion::STRETCH,
            near: SpringValue::at(spring::hint(), 0.0),
            held: SpringValue::at(spring::press(), 0.0),
            drop: SpringValue::at(motion::drop(), 0.0),
            trail: points(motion::trail(), slider_place(value as f32, width)),
            hold: None,
            until: None,
        }
    }

    fn moving(&self, now: Instant) -> bool {
        [&self.place, &self.give, &self.near, &self.held, &self.drop, &self.trail].iter().any(|spring| spring.moving())
            || self.until.is_some_and(|until| until > now)
    }

    /// Shows the drop for a moment, for a key that moved it.
    fn say(&mut self, now: Instant) {
        self.until = Some(now + motion::DROP_STAYS);
    }

    /// The hand is at `x` in its track: the value there, held at `home` close
    /// to it, and whether it has just caught on it.
    fn pull(&mut self, x: Pixels, home: Option<f64>, now: Instant) -> Option<(f64, bool)> {
        let hold = self.hold.as_mut()?;
        hold.last = x;
        let width = f32::from(hold.frame.size.width);
        let travel = f64::from((width - geometry::SLIDER_THUMB).max(1.0));
        let mut raw = reached(f32::from(x - hold.frame.left()) - hold.off, width);
        let near = home.filter(|home| (raw - home).abs() * travel < f64::from(motion::CATCH));
        let caught = near.is_some() && !hold.caught;
        hold.caught = near.is_some();
        raw = near.unwrap_or(raw);
        let value = raw.clamp(0.0, 1.0);
        self.give.jump(f64::from(stretch(((raw - value) * travel) as f32, self.most)));
        // A press on the track glides there; after that it keeps up.
        let glides = hold.off == 0.0 && now.saturating_duration_since(hold.since) < motion::GLIDES;
        self.place.aim_on(if glides { motion::glide() } else { spring::keep_up() }, value);
        Some((value, caught))
    }

    /// The next moment, on its way to `value`, with the pointer `near`.
    fn tick(&mut self, value: f64, width: f32, near: bool, reduce: bool, now: Instant) -> SliderPose {
        let held = self.hold.is_some();
        if self.until.is_some_and(|until| until <= now) {
            self.until = None;
        }
        let shown = held || self.until.is_some();
        let share = |on: bool| if on { 1.0 } else { 0.0 };
        if !held {
            self.place.aim_on(motion::glide(), value);
            self.give.aim_on(motion::back(), 0.0);
        }
        self.near.aim(share(near || held));
        self.held.aim_on(if held { spring::press() } else { spring::release() }, share(held));
        if self.drop.value() < 0.05 && shown && !self.drop.moving() {
            self.trail.jump(f64::from(slider_place(self.place.value() as f32, width)));
        }
        self.drop.aim(share(shown));
        if reduce {
            let stand = |spring: &mut SpringValue| spring.jump(spring.target());
            [&mut self.place, &mut self.near, &mut self.held, &mut self.drop].into_iter().for_each(stand);
            if !held {
                self.give.jump(0.0);
            }
        }
        let place = self.place.tick(now) as f32;
        let give = self.give.tick(now) as f32;
        self.trail.aim(f64::from(slider_place(self.place.target() as f32, width) + give));
        if reduce {
            self.trail.jump(self.trail.target());
        }
        self.trail.tick(now);
        self.drop.tick(now);
        SliderPose { value: place, give, near: self.near.tick(now) as f32, held: self.held.tick(now) as f32 }
    }
}

/// A 0 to 1 slider. It reports while dragged; `label` and `value_text` are
/// read by VoiceOver, and the arrow keys move it by a step.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    label: SharedString,
    value: f64,
    value_text: SharedString,
    amount: Option<SharedString>,
    home: Option<f64>,
    gives: f32,
    disabled: bool,
    face: Option<(f32, f32, SliderFace)>,
    on_change: Option<OnChange>,
}

/// Draws a slider over its bounds, in place of track and thumb. The bounds
/// are longer while it is pulled past an end.
type SliderFace = Rc<dyn Fn(Bounds<Pixels>, SliderPose, &mut Window)>;

debug_fields!(Slider { id, label, value, value_text, home, disabled });

impl Slider {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: f64,
        value_text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value,
            value_text: value_text.into(),
            amount: None,
            home: None,
            gives: motion::STRETCH,
            disabled: false,
            face: None,
            on_change: None,
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// What the drop over the thumb says, if not what VoiceOver does.
    pub fn amount(mut self, amount: impl Into<SharedString>) -> Self {
        self.amount = Some(amount.into());
        self
    }
    /// The usual setting, which the thumb catches on as it passes.
    pub fn home(mut self, home: f64) -> Self {
        self.home = Some(home);
        self
    }
    /// How far it stretches past either end, in points, where its panel has
    /// less room beside it than it likes.
    pub fn gives(mut self, most: f32) -> Self {
        self.gives = most.min(motion::STRETCH);
        self
    }
    /// Draws itself, `width` by `height`. The value runs between half a
    /// thumb from either end, as a plain one's does (`slider_place`).
    pub fn face(mut self, width: f32, height: f32, paint: impl Fn(Bounds<Pixels>, SliderPose, &mut Window) + 'static) -> Self {
        self.face = Some((width, height, Rc::new(paint)));
        self
    }
    pub fn on_change(mut self, handler: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// A plain slider's track and thumb, `width` across.
fn plain(pose: SliderPose, width: f32, theme: &Theme) -> [AnyElement; 2] {
    let (thumb, track) = (geometry::SLIDER_THUMB, geometry::SLIDER_TRACK);
    let give = pose.give;
    let at = slider_place(pose.value, width) + give;
    let thick = (1.0 + motion::TRACK * pose.near.clamp(0.0, 1.2)) * (1.0 - give.abs() / motion::TRACK_THINS);
    let large = 1.0 + motion::THUMB * pose.near - motion::THUMB_HELD * pose.held;
    let pulled = give.abs() / motion::THUMB_PULLED;
    let left = give.min(0.0);
    let rail = div()
        .absolute()
        .left(pt(left))
        .top(pt((thumb - track) / 2.0))
        .w(pt(width + give.abs()))
        .h(pt(track))
        .radius(Radius::Pill)
        .fill(Role::FillTrack, theme)
        .scale_xy(1.0, thick)
        .child(div().w(pt((at - left).max(0.0))).h(pt(track)).radius(Radius::Pill).fill(Role::Accent, theme));
    let knob = div()
        .absolute()
        .top_0()
        .left(pt(at - thumb / 2.0))
        .size(pt(thumb))
        .radius(Radius::Pill)
        .fill(Role::FillThumb, theme)
        .border(pt(geometry::HAIRLINE))
        .border_color(color(theme.colors.get(Role::BorderStrong)))
        .scale_xy(large * (1.0 + pulled), large * (1.0 - pulled));
    [rail.into_any_element(), knob.into_any_element()]
}

/// The drop's point, under its middle.
fn drop_point(ink: gpui::Hsla) -> impl IntoElement {
    let (tall, half) = DROP_POINT;
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let (middle, top) = (bounds.center().x, bounds.top());
            let mut path = PathBuilder::fill();
            path.move_to(point(middle - pt(half * 1.6), top));
            path.curve_to(point(middle, top + pt(tall)), point(middle - pt(half * 0.5), top + pt(tall * 0.3)));
            path.curve_to(point(middle + pt(half * 1.6), top), point(middle + pt(half * 0.5), top + pt(tall * 0.3)));
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, ink);
            }
        },
    )
    .absolute()
    .left_0()
    .right_0()
    .top(pt(DROP.1 - geometry::HAIRLINE))
    .h(pt(tall))
}

/// The drop that carries the value over the thumb, `shown` of the way up,
/// with its middle at `at` and leaning by `lean` of a turn. It grows and
/// leans about its point.
#[allow(clippy::too_many_arguments, reason = "where a drop is, and what it says")]
fn drop_over(
    id: ElementId,
    words: SharedString,
    (at, middle): (f32, f32),
    shown: f32,
    lean: f32,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (width, height) = DROP;
    let up = shown.max(0.0);
    let face = Face { variant: TextVariant::Label, tone: Role::TextOnAccent, weight: Weight::Semibold, size: None };
    let words = rolling((id, "drop"), words, face, theme, window, cx);
    let drop = div()
        .relative()
        .w(pt(width))
        .h(pt(height))
        .radius(Radius::Pill)
        .fill(Role::Accent, theme)
        .shadow(drop_shadow(Elevation::Menu, theme))
        .flex()
        .items_center()
        .justify_center()
        .child(drop_point(color(theme.colors.get(Role::Accent))))
        .child(words);
    let hung = div()
        .absolute()
        .left(pt(at - width / 2.0))
        .top(pt(middle - DROP_STANDS + DROP_RISE * (1.0 - up)))
        .w(pt(width))
        .h(pt(DROP_PIVOT * 2.0))
        .opacity((up * 1.6).min(1.0))
        .scale(motion::DROP_FROM + (1.0 - motion::DROP_FROM) * up)
        .rotate(gpui::Radians(-lean * 2.0 * PI))
        .child(drop);
    deferred(hung).with_priority(DROP_LAYER).into_any_element()
}

/// Above the panel a slider is in, which is a layer itself.
const DROP_LAYER: usize = 90;

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let thumb = geometry::SLIDER_THUMB;
        let (width, height) = self.face.as_ref().map_or((geometry::SLIDER, thumb), |(width, height, _)| (*width, *height));
        let value = self.value.clamp(0.0, 1.0);
        let gliding = window.use_keyed_state((self.id.clone(), "glide"), cx, |_, _| Gliding::at(value, width));
        let now = Instant::now();
        let (near, gives) = (!self.disabled && interaction.hovered(cx), self.gives);
        let (pose, trail, shown, moving) = gliding.update(cx, |gliding, _| {
            gliding.most = gives;
            let pose = gliding.tick(value, width, near, theme.reduce_motion, now);
            (pose, gliding.trail.value() as f32, gliding.drop.value() as f32, gliding.moving(now))
        });
        if moving {
            window.request_animation_frame();
        }
        let at = slider_place(pose.value, width) + pose.give;
        let slider = div()
            .id(self.id.clone())
            .role(AxRole::Slider)
            .aria_label(self.label.clone())
            .aria_value(self.value_text.clone())
            .aria_numeric_value(self.value)
            .aria_numeric_value_step(SLIDER_STEP)
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(1.0)
            .aria_disabled(self.disabled)
            .relative()
            .flex_none()
            .w(pt(width))
            .h(pt(height))
            .when(self.disabled, |s| s.opacity(opacity::DISABLED));
        let slider = match self.face {
            Some((_, _, paint)) => slider.child(
                canvas(|_, _, _| {}, move |bounds, (), window, _| paint(bounds, pose, window))
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(pt(pose.give.min(0.0)))
                    .right(pt((-pose.give).min(0.0))),
            ),
            None => slider.children(plain(pose, width, &theme)),
        };
        // The usual setting, marked while there is something to aim at.
        let slider = slider.when_some(self.home.filter(|_| shown > 0.0), |slider, home| {
            let there = if (value - home).abs() < 0.004 { 1.0 } else { opacity::DIM };
            slider.child(
                div()
                    .absolute()
                    .left(pt(slider_place(home as f32, width) - MARK.0 / 2.0))
                    .top(pt(height / 2.0 + MARK.1))
                    .size(pt(MARK.0))
                    .radius(Radius::Pill)
                    .fill(Role::TextSecondary, &theme)
                    .opacity(shown.clamp(0.0, 1.0) * there),
            )
        });
        let slider = slider.when(shown > 0.01, |slider| {
            let words = self.amount.clone().unwrap_or(self.value_text.clone());
            let lean = ((at - trail) * motion::LEAN).clamp(-motion::LEAN_MOST, motion::LEAN_MOST);
            slider.child(drop_over(self.id.clone(), words, (trail, height / 2.0), shown, lean, &theme, window, cx))
        });
        let slider = interaction.watch_hover(slider.track_focus(&interaction.focus));
        let (Some(change), false) = (self.on_change, self.disabled) else {
            return slider;
        };
        let current = self.value;
        let home = self.home;
        let frame = Rc::new(Cell::new(None::<Bounds<Pixels>>));
        let step = {
            let (change, gliding) = (change.clone(), gliding.clone());
            move |up: bool, window: &mut Window, cx: &mut App| {
                let next = stepped_value(current, up, false);
                gliding.update(cx, |gliding, cx| {
                    gliding.say(Instant::now());
                    if next.is_none() {
                        gliding.give.push(if up { motion::KNOCK } else { -motion::KNOCK });
                    }
                    cx.notify();
                });
                if let Some(next) = next {
                    change(next, window, cx);
                }
            }
        };
        let (on_key, on_increment, on_decrement) = (step.clone(), step.clone(), step);
        slider
            .child(followed(gliding.clone(), frame.clone(), home, change.clone()))
            // VoiceOver's increment and decrement step it as the arrow keys do.
            .on_a11y_action(gpui::accesskit::Action::Increment, move |_, window, cx| on_increment(true, window, cx))
            .on_a11y_action(gpui::accesskit::Action::Decrement, move |_, window, cx| on_decrement(false, window, cx))
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                let Some(frame) = frame.get() else { return };
                cx.stop_propagation();
                window.focus(&interaction.focus, cx);
                let x = f32::from(event.position.x - frame.left());
                let now = Instant::now();
                let value = gliding.update(cx, |gliding, cx| {
                    let thumb = slider_place(current as f32, width);
                    let on = (x - thumb).abs() < geometry::SLIDER_THUMB / 2.0 + motion::THUMB_NEAR;
                    let off = if on { x - thumb } else { 0.0 };
                    gliding.hold = Some(Hold { frame, last: event.position.x, off, since: now, caught: on });
                    gliding.until = None;
                    cx.notify();
                    // A press on the thumb only takes hold of it.
                    if on { None } else { gliding.pull(event.position.x, home, now) }
                });
                if let Some((value, _)) = value {
                    change(value, window, cx);
                }
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let up = match event.keystroke.key.as_str() {
                    "right" | "up" => true,
                    "left" | "down" => false,
                    _ => return,
                };
                on_key(up, window, cx);
                cx.stop_propagation();
            })
    }
}

/// Follows a hand on the thumb from the first movement, including outside
/// its bounds. The track from mouse-down is kept across redraws, so a
/// changing percentage label cannot move the thumb under it.
fn followed(
    gliding: Entity<Gliding>,
    frame: Rc<Cell<Option<Bounds<Pixels>>>>,
    home: Option<f64>,
    change: OnChange,
) -> impl IntoElement {
    let follow = move |x: Pixels, release: bool, window: &mut Window, cx: &mut App| {
        let Some(last) = gliding.read(cx).hold.map(|hold| hold.last) else { return };
        let now = Instant::now();
        let pulled = gliding.update(cx, |gliding, cx| {
            let pulled = if x == last { None } else { gliding.pull(x, home, now) };
            if release {
                gliding.hold = None;
                gliding.until = Some(now + motion::DROP_LINGERS);
            }
            cx.notify();
            pulled
        });
        if let Some((value, caught)) = pulled {
            if caught {
                tick_trackpad(cx);
            }
            change(value, window, cx);
        }
    };
    canvas(
        move |bounds, _, _| frame.set(Some(bounds)),
        move |_, _, window, _| {
            let moving = follow.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.dragging() {
                    moving(event.position.x, false, window, cx);
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    follow(event.position.x, true, window, cx);
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn steps_on_the_twentieths_within_the_range() {
        assert_eq!(stepped_value(0.5, true, false), Some(0.55));
        assert_eq!(stepped_value(0.57, false, false), Some(0.5));
        assert_eq!(stepped_value(1.0, true, false), None);
        assert_eq!(stepped_value(0.0, false, false), None);
        assert_eq!(stepped_value(0.5, true, true), None);
    }

    #[test]
    fn a_press_on_the_track_lands_under_the_thumbs_centre() {
        let thumb = geometry::SLIDER_THUMB;
        assert_eq!(slider_value_at(thumb / 2.0, geometry::SLIDER), 0.0);
        assert_eq!(slider_value_at(geometry::SLIDER - thumb / 2.0, geometry::SLIDER), 1.0);
        assert_eq!(slider_value_at(-40.0, geometry::SLIDER), 0.0);
    }

    fn held(value: f64, now: Instant) -> Gliding {
        let mut gliding = Gliding::at(value, geometry::SLIDER);
        let frame = Bounds::new(point(pt(0.0), pt(0.0)), gpui::size(pt(geometry::SLIDER), pt(geometry::SLIDER_THUMB)));
        gliding.hold = Some(Hold { frame, last: pt(0.0), off: 0.0, since: now, caught: false });
        gliding
    }

    #[test]
    fn it_catches_on_the_usual_setting_once_and_lets_go_past_it() {
        let now = Instant::now();
        let mut gliding = held(0.2, now);
        let travel = geometry::SLIDER - geometry::SLIDER_THUMB;
        let at = |value: f32, off: f32| pt(slider_place(value, geometry::SLIDER) + off);
        assert_eq!(gliding.pull(at(0.5, -3.0), Some(0.5), now), Some((0.5, true)));
        assert_eq!(gliding.pull(at(0.5, 2.0), Some(0.5), now), Some((0.5, false)), "one tick, not one a move");
        let (past, caught) = gliding.pull(at(0.5, motion::CATCH + 1.0), Some(0.5), now).unwrap();
        assert!((past - 0.5 - f64::from((motion::CATCH + 1.0) / travel)).abs() < 1e-4 && !caught);
        assert_eq!(gliding.pull(at(0.5, 0.0), Some(0.5), now), Some((0.5, true)), "and again on the way back");
    }

    #[test]
    fn past_an_end_it_gives_less_and_less_and_comes_all_the_way_back() {
        let now = Instant::now();
        let mut gliding = held(0.9, now);
        let mut last = 0.0;
        for past in [10.0, 40.0, 200.0, 2000.0] {
            let (value, _) = gliding.pull(pt(geometry::SLIDER + past), None, now).unwrap();
            assert_eq!(value, 1.0);
            let give = gliding.give.value();
            assert!(give > last && give <= f64::from(motion::STRETCH), "{give}");
            last = give;
        }
        gliding.most = 8.0;
        gliding.pull(pt(geometry::SLIDER + 2001.0), None, now);
        assert!((7.9..=8.0).contains(&gliding.give.value()), "no further than it has room for");
        gliding.hold = None;
        for frame in 0..240 {
            gliding.tick(1.0, geometry::SLIDER, false, false, now + Duration::from_micros(16_667 * frame));
        }
        assert_eq!((gliding.give.value(), gliding.place.value()), (0.0, 1.0));
    }

    #[test]
    fn with_reduce_motion_it_is_where_its_value_is_at_once() {
        let mut gliding = Gliding::at(0.0, geometry::SLIDER);
        let pose = gliding.tick(0.7, geometry::SLIDER, true, true, Instant::now());
        assert_eq!((pose.value, pose.near, pose.give), (0.7, 1.0, 0.0));
        assert!(!gliding.place.moving());
    }
}

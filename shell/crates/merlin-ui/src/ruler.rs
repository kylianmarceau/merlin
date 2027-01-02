//! A ruler beside a list that goes back in time: a mark for every day, as
//! long as the day was full. The marks reach out towards the pointer, a
//! plate says which day it is on, and a press or a drag takes the list
//! there. The day on show is in the accent colour.

use std::cell::Cell;
use std::f32::consts::PI;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, ElementId, KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent, Path,
    PathBuilder, Pixels, Role as AxRole, SharedString, Window, canvas, div, point, prelude::*, px,
};
use merlin_theme::motion::{lists::ruler as motion, spring};
use merlin_theme::tokens::{lists as shape, space};
use merlin_theme::{Role, chrome::GlassRole};

use crate::motion::SpringValue;
use crate::roll::{Face, rolling};
use crate::style::{Radius, TextVariant, Tokens, Weight, color, pt, text, theme};
use crate::surface::{Elevation, Panel};

/// A day of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Day {
    /// "Yesterday", or "Wednesday, December 30".
    pub name: SharedString,
    pub visits: usize,
}

/// Called with the day the list is to go to.
pub type OnGo = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// How far apart the marks of `days` days are on a strip `tall` high.
fn step(days: usize, tall: f32) -> f32 {
    let room = (tall - 2.0 * shape::RULER_ENDS).max(0.0);
    (room / days.saturating_sub(1).max(1) as f32).clamp(shape::RULER_STEP, shape::RULER_APART)
}

/// How many days a strip `tall` high has room for.
fn fits(days: usize, tall: f32) -> usize {
    let room = (tall - 2.0 * shape::RULER_ENDS).max(0.0);
    days.min((room / shape::RULER_STEP) as usize + 1)
}

/// The day whose mark is nearest to `y` down the strip.
fn day_at(y: f32, days: usize, tall: f32) -> usize {
    (((y - shape::RULER_ENDS) / step(days, tall)).round().max(0.0) as usize).min(days.saturating_sub(1))
}

fn mark_at(day: usize, days: usize, tall: f32) -> f32 {
    shape::RULER_ENDS + day as f32 * step(days, tall)
}

/// How much a mark `away` from the pointer reaches out for it, 0 to 1.
fn nearness(away: f32) -> f32 {
    let away = away.abs() / shape::RULER_NEAR;
    if away < 1.0 { (f32::cos(PI * away) + 1.0) / 2.0 } else { 0.0 }
}

#[derive(Debug)]
struct Reach {
    /// Where the pointer is, and how near it has come.
    pointer: SpringValue,
    near: SpringValue,
    /// The day it is on.
    over: usize,
    held: bool,
    /// Where the strip is in the window.
    strip: Rc<Cell<Bounds<Pixels>>>,
}

impl Reach {
    fn new() -> Self {
        Self {
            pointer: SpringValue::at(spring::keep_up(), 0.0).resting_within(0.05, 1.0),
            near: SpringValue::at(motion::near(), 0.0),
            over: 0,
            held: false,
            strip: Rc::default(),
        }
    }

    /// The pointer is `y` down the strip.
    fn come(&mut self, y: f32, days: usize, reduce: bool) {
        let tall = f32::from(self.strip.get().size.height);
        // Coming from outside, it starts where it is.
        if reduce || self.near.target() <= 0.0 {
            self.pointer.jump(f64::from(y))
        } else {
            self.pointer.aim(f64::from(y))
        }
        if reduce {
            self.near.jump(1.0)
        } else {
            self.near.aim(1.0)
        }
        self.over = day_at(y, fits(days, tall), tall);
    }

    fn leave(&mut self, reduce: bool) {
        self.held = false;
        if reduce { self.near.jump(0.0) } else { self.near.aim(0.0) }
    }
}

/// The ruler for `days`, newest first, with the list showing day `at`. It
/// fills the right edge of the box it is put in, its plate beside it.
pub fn ruler(id: impl Into<ElementId>, days: Rc<[Day]>, at: usize, on_go: OnGo, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let (id, reduce, now) = (id.into(), theme.reduce_motion, Instant::now());
    let reach = window.use_keyed_state((id.clone(), "reach"), cx, |_, _| Reach::new());
    let focus = window.use_keyed_state((id.clone(), "focus"), cx, |_, cx| cx.focus_handle().tab_stop(true)).read(cx).clone();
    let (pointer, near, over, strip, moving) = reach.update(cx, |reach, _| {
        let (pointer, near) = (reach.pointer.tick(now) as f32, reach.near.tick(now).clamp(0.0, 1.2) as f32);
        let moving = reach.pointer.moving() || reach.near.moving();
        (pointer, near, reach.over.min(days.len().saturating_sub(1)), reach.strip.clone(), moving)
    });
    if moving {
        window.request_animation_frame();
    }
    let most = days.iter().map(|day| day.visits).max().unwrap_or(1).max(1);
    let tall = f32::from(strip.get().size.height);
    let plate = (near > 0.0 && !days.is_empty()).then(|| {
        let day = &days[over];
        let top = (pointer - shape::PLATE / 2.0).min(tall - shape::PLATE - shape::PLATE_ENDS).max(shape::PLATE_ENDS);
        let count = Face { variant: TextVariant::Caption, tone: Role::TextSecondary, weight: Weight::Regular, size: None };
        let visits = merlin_state::library::visits(day.visits);
        let words = div()
            .h(pt(shape::PLATE))
            .px(pt(space::MD))
            .flex()
            .flex_col()
            .justify_center()
            .items_end()
            .child(text(day.name.clone(), TextVariant::BodyStrong, None, &theme).whitespace_nowrap())
            .child(rolling((id.clone(), "visits"), visits, count, &theme, window, cx));
        div()
            .absolute()
            .right(pt(shape::PLATE_RIGHT - shape::PLATE_FROM * (1.0 - near)))
            .top(pt(top))
            .opacity(near.min(1.0))
            .scale(motion::PLATE_FROM + (1.0 - motion::PLATE_FROM) * near)
            .child(
                Panel::new()
                    .glass(GlassRole::Popover)
                    .fill(Role::SurfacePopoverSolid)
                    .radius(Radius::Card)
                    .elevation(Elevation::Menu)
                    .child(words),
            )
    });
    let marks = {
        let days: Vec<f32> = days.iter().map(|day| day.visits as f32 / most as f32).collect();
        let (ink, accent) = (theme.colors.get(Role::TextPrimary), theme.colors.get(Role::Accent));
        let strip = strip.clone();
        canvas(
            move |bounds, _, _| strip.set(bounds),
            move |bounds, (), window, _| {
                let tall = f32::from(bounds.size.height);
                let count = fits(days.len(), tall);
                let right = bounds.right() - pt(shape::RULER_RIGHT);
                for (day, full) in days.iter().take(count).enumerate() {
                    let y = mark_at(day, count, tall);
                    let close = nearness(y - pointer) * near.min(1.0);
                    let long = shape::RULER_MARK + shape::RULER_MORE * full + shape::RULER_REACH * close;
                    let ink = match day == at {
                        true => accent,
                        false => ink.with_alpha(ink.a * (motion::REST + motion::NEAR * close)),
                    };
                    paint_mark(right, bounds.top() + pt(y), long, color(ink), window);
                }
            },
        )
        .absolute()
        .inset_0()
    };
    let come = {
        let (reach, count) = (reach.clone(), days.len());
        move |y: Pixels, cx: &mut App| {
            reach.update(cx, |reach, cx| {
                let y = f32::from(y - reach.strip.get().top());
                let was = reach.over;
                reach.come(y, count, reduce);
                cx.notify();
                (reach.over, reach.over != was)
            })
        }
    };
    let hover = reach.clone();
    let (press_come, press_go, press_reach, press_focus) = (come.clone(), on_go.clone(), reach.clone(), focus.clone());
    let blurred = reach.clone();
    let steps = {
        let (reach, go, count) = (reach.clone(), on_go.clone(), days.len());
        move |by: isize, window: &mut Window, cx: &mut App| {
            let day = at.saturating_add_signed(by).min(count.saturating_sub(1));
            reach.update(cx, |reach, cx| {
                let tall = f32::from(reach.strip.get().size.height);
                reach.come(mark_at(day, fits(count, tall), tall), count, reduce);
                cx.notify();
            });
            go(day, window, cx);
        }
    };
    let (on_key, on_more, on_less) = (steps.clone(), steps.clone(), steps);
    let named = days.get(at).map(|day| day.name.clone()).unwrap_or_default();
    let count = days.len();
    let strip = div()
        .id(id)
        .role(AxRole::Slider)
        .aria_label("Day")
        .aria_value(named)
        .aria_numeric_value(at as f64 + 1.0)
        .aria_min_numeric_value(1.0)
        .aria_max_numeric_value(count as f64)
        .track_focus(&focus)
        .absolute()
        .right_0()
        .top_0()
        .bottom_0()
        .w(pt(shape::RULER))
        .radius(Radius::Control)
        .on_a11y_action(gpui::accesskit::Action::Increment, move |_, window, cx| on_more(1, window, cx))
        .on_a11y_action(gpui::accesskit::Action::Decrement, move |_, window, cx| on_less(-1, window, cx))
        .on_hover(move |over, _, cx| {
            hover.update(cx, |reach, cx| {
                if !*over && !reach.held {
                    reach.leave(reduce);
                    cx.notify();
                }
            })
        })
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            cx.stop_propagation();
            window.focus(&press_focus, cx);
            press_reach.update(cx, |reach, _| reach.held = true);
            let (day, _) = press_come(event.position.y, cx);
            press_go(day, window, cx);
        })
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let by = match event.keystroke.key.as_str() {
                "down" => 1,
                "up" => -1,
                "pagedown" => WEEK,
                "pageup" => -WEEK,
                "home" => -(count as isize),
                "end" => count as isize,
                _ => return,
            };
            on_key(by, window, cx);
            cx.stop_propagation();
        })
        .child(marks)
        .child(followed(reach.clone(), come, on_go, reduce));
    // With the keyboard gone elsewhere, the plate goes too.
    let focused = focus.is_focused(window);
    let was = window.use_keyed_state("ruler-focused", cx, |_, _| false);
    if was.update(cx, |was, _| std::mem::replace(was, focused)) && !focused {
        blurred.update(cx, |reach, _| reach.leave(reduce));
        window.request_animation_frame();
    }
    div().absolute().inset_0().child(strip).children(plate).into_any_element()
}

const WEEK: isize = 7;

/// One mark, from its right end.
fn paint_mark(right: Pixels, middle: Pixels, long: f32, ink: gpui::Hsla, window: &mut Window) {
    if let Some(mark) = capsule(right - pt(long), right, middle, pt(shape::RULER_LINE / 2.0)) {
        window.paint_path(mark, ink);
    }
}

/// A line with round ends from `left` to `right`, `half` as thick on either
/// side of its `middle`.
pub(crate) fn capsule(left: Pixels, right: Pixels, middle: Pixels, half: Pixels) -> Option<Path> {
    let (left, right, round) = (left + half, right - half, point(half, half));
    let mut path = PathBuilder::fill();
    path.move_to(point(left, middle - half));
    path.line_to(point(right, middle - half));
    path.arc_to(round, px(0.0), false, true, point(right, middle + half));
    path.line_to(point(left, middle + half));
    path.arc_to(round, px(0.0), false, true, point(left, middle - half));
    path.close();
    path.build().ok()
}

/// Follows the pointer over the strip, and wherever it goes while it is held.
fn followed(
    reach: gpui::Entity<Reach>,
    come: impl Fn(Pixels, &mut App) -> (usize, bool) + 'static,
    on_go: OnGo,
    reduce: bool,
) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let held = reach.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                let holds = held.read(cx).held && event.dragging();
                if phase != DispatchPhase::Capture || !(holds || hitbox.is_hovered(window) && !event.dragging()) {
                    return;
                }
                let (day, other) = come(event.position.y, cx);
                if holds && other {
                    on_go(day, window, cx);
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left && reach.read(cx).held {
                    reach.update(cx, |reach, cx| {
                        reach.held = false;
                        if !reach.strip.get().contains(&event.position) {
                            reach.leave(reduce);
                        }
                        cx.notify();
                    });
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_spread_over_the_strip_but_never_too_close_or_far() {
        let tall = 424.0;
        assert_eq!(step(21, tall), 20.0);
        assert_eq!(step(2, tall), shape::RULER_APART);
        assert_eq!(step(400, tall), shape::RULER_STEP);
        assert_eq!((fits(21, tall), fits(400, tall)), (21, 101));
        assert_eq!(mark_at(20, 21, tall), tall - shape::RULER_ENDS);
    }

    #[test]
    fn the_nearest_day_is_the_one_meant() {
        let tall = 424.0;
        assert_eq!(day_at(-30.0, 21, tall), 0);
        assert_eq!(day_at(12.0 + 29.0, 21, tall), 1);
        assert_eq!(day_at(12.0 + 31.0, 21, tall), 2);
        assert_eq!(day_at(900.0, 21, tall), 20);
        assert_eq!(day_at(100.0, 1, tall), 0);
    }

    #[test]
    fn marks_reach_out_less_the_further_away_they_are() {
        assert_eq!((nearness(0.0), nearness(44.0), nearness(-60.0)), (1.0, 0.0, 0.0));
        assert!((nearness(22.0) - 0.5).abs() < 1e-3);
        assert!(nearness(-10.0) > nearness(20.0));
    }

    #[test]
    fn coming_from_outside_the_plate_starts_where_the_pointer_is() {
        let mut reach = Reach::new();
        reach.strip.set(Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(46.0), px(424.0))));
        reach.come(200.0, 21, false);
        assert_eq!((reach.pointer.value(), reach.over), (200.0, 9));
        reach.come(240.0, 21, false);
        assert!(reach.pointer.moving() && reach.over == 11);
        reach.leave(true);
        assert_eq!(reach.near.value(), 0.0);
    }
}

//! A row that is pushed aside to be thrown away, with two fingers or the
//! pointer. Red and a bin come out behind it; past the line the bin jumps,
//! the red deepens and the trackpad ticks, and letting go there throws the
//! row away with the speed it had. Before the line it swings back.

use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, ElementId, Entity, HitboxBehavior, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, ScrollEvent, Window, canvas, div, prelude::*,
};
use merlin_theme::color::Rgba;
use merlin_theme::motion::lists::swipe as motion;
use merlin_theme::motion::spring;
use merlin_theme::tokens::{lists as shape, space};

use crate::feel::{Pace, tick_trackpad};
use crate::gesture::{ScrollSample, SwipePhase, SwipeTracker};
use crate::icon::{IconSize, IconWeight, icon_ink};
use crate::leaving::Passage;
use crate::motion::SpringValue;
use crate::picking::RowEdge;
use crate::style::{Tokens, color, pt, theme};

/// Called once the row is thrown away.
pub type OnOff = Rc<dyn Fn(&mut Window, &mut App)>;

/// Where a row goes that is pulled `by` points, to the left below zero.
fn follows(by: f32, wide: f32) -> f32 {
    let far = wide * motion::FAR;
    if by > 0.0 {
        by * motion::WRONG_WAY
    } else if by < -far {
        -far + (by + far) * motion::BEYOND
    } else {
        by
    }
}

#[derive(Debug)]
struct Hand {
    from: Point<Pixels>,
    pace: Pace,
    /// It pushes the row, so letting go is no click.
    pushes: bool,
}

/// A row between frames.
#[derive(Debug)]
struct Push {
    x: SpringValue,
    /// How deep the red is, and how large the bin.
    deep: SpringValue,
    bin: SpringValue,
    hand: Option<Hand>,
    fingers: SwipeTracker,
    /// Past the line: letting go throws it away.
    past: bool,
    /// Let go there.
    thrown: bool,
    wide: f32,
}

impl Default for Push {
    fn default() -> Self {
        Self {
            x: SpringValue::at(motion::back(), 0.0).resting_within(0.1, 2.0),
            deep: SpringValue::at(motion::deep(), 0.0),
            bin: SpringValue::at(spring::pop(), 1.0),
            hand: None,
            fingers: SwipeTracker::default(),
            past: false,
            thrown: false,
            wide: 0.0,
        }
    }
}

impl Push {
    fn mark(&mut self, past: bool, reduce: bool) -> bool {
        let came = past && !self.past;
        self.past = past;
        if reduce {
            self.deep.jump(f64::from(u8::from(past)));
            return came;
        }
        self.deep.aim(f64::from(u8::from(past)));
        if came {
            self.bin.jump(motion::BIN_FROM);
            self.bin.aim(1.0);
        }
        came
    }

    /// Pulled `by` points. Says whether it has just come past the line.
    fn pull(&mut self, by: f32, reduce: bool) -> bool {
        let x = follows(by, self.wide);
        self.x.jump(f64::from(x));
        self.mark(-x > shape::SWIPE_LINE, reduce)
    }

    fn throw(&mut self, speed: f64, reduce: bool) {
        self.thrown = true;
        self.mark(true, reduce);
        let out = -f64::from(self.wide + shape::SWIPE_PAST);
        if reduce {
            self.x.jump(out);
        } else {
            self.x.aim_on(motion::leaves(), out);
            self.x.push(speed.min(-motion::LEAST_SPEED));
        }
    }

    /// Let go at `speed` points a second. Says whether it has been thrown away.
    fn let_go(&mut self, speed: f32, reduce: bool) -> bool {
        let flung = speed < -motion::FLING && self.x.value() < -f64::from(shape::SWIPE_LEAST);
        if self.past || flung {
            self.throw(f64::from(speed), reduce);
            return true;
        }
        self.mark(false, reduce);
        if reduce {
            self.x.jump(0.0);
        } else {
            self.x.aim_on(motion::back(), 0.0);
            self.x.push(f64::from(speed));
        }
        false
    }

    fn moving(&self) -> bool {
        self.x.moving() || self.deep.moving() || self.bin.moving()
    }
}

/// How a row can be pushed.
#[derive(Clone)]
pub struct Pushes {
    /// From this far in, the pointer pushes it too; what is before that
    /// does something else with a drag.
    pub by_hand: Option<f32>,
    /// It is thrown away.
    pub on_off: OnOff,
}

impl std::fmt::Debug for Pushes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pushes").field("by_hand", &self.by_hand).finish_non_exhaustive()
    }
}

/// `row`, whose plate has this `edge`, can be pushed off to the left if it `pushes`. `passage` is
/// where it is on its way out of its list, as for [`crate::leaving::departing`],
/// which goes around it.
pub fn swipe_off(
    id: impl Into<ElementId>,
    passage: Option<Passage>,
    pushes: Option<Pushes>,
    edge: RowEdge,
    row: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let reduce = theme.reduce_motion;
    let id = id.into();
    let state = window.use_keyed_state((id.clone(), "push"), cx, |_, _| Push::default());
    let now = Instant::now();
    let (x, deep, bin, moving) = state.update(cx, |push, _| {
        match passage {
            // Taken out with a key: it goes the same way.
            Some(Passage::Pushed(_)) if !push.thrown => push.throw(-motion::LEAST_SPEED, reduce),
            Some(Passage::Back { .. }) if push.thrown => {
                push.thrown = false;
                push.mark(false, reduce);
                push.x.aim_on(motion::returns(), 0.0);
            }
            None if push.thrown => *push = Push { wide: push.wide, ..Push::default() },
            _ => {}
        }
        (push.x.tick(now) as f32, push.deep.tick(now) as f32, push.bin.tick(now) as f32, push.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    let out = (-x).max(0.0);
    let red = (out > 0.0).then(|| {
        let ink = merlin_theme::chrome::thrown_red(&theme);
        let depth = motion::PALE + (1.0 - motion::PALE) * deep.clamp(0.0, 1.0);
        let seen = ((out - shape::SWIPE_BIN_AFTER) / shape::SWIPE_BIN_OVER).clamp(0.0, 1.0);
        let shift = shape::SWIPE_BIN_SHIFT * (1.0 - (out / shape::SWIPE_LINE).min(1.0));
        let mark = icon_ink("trash", Rgba::WHITE, IconSize::Small.points(), IconWeight::Medium, window, cx);
        div()
            .absolute()
            .right(pt(edge.inset))
            .top(pt(space::HAIR))
            .bottom(pt(space::HAIR))
            .w(pt((out - shape::SWIPE_GAP).max(0.0)))
            .overflow_hidden()
            .radius(edge.round)
            .bg(color(ink.with_alpha(depth)))
            .opacity((out / shape::SWIPE_RED).min(1.0))
            .child(
                div()
                    .absolute()
                    .right(pt(-shift))
                    .top_0()
                    .bottom_0()
                    .w(pt(shape::SWIPE_BIN))
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity(seen)
                    .child(div().flex_none().scale(bin.max(0.0)).child(mark)),
            )
    });
    let watch = pushes.filter(|_| !passage.is_some_and(Passage::gone)).map(|pushes| watch(&state, pushes, reduce));
    let room = {
        let state = state.clone();
        canvas(
            move |bounds: Bounds<Pixels>, _, cx| {
                let wide = f32::from(bounds.size.width);
                if state.read(cx).wide != wide {
                    state.update(cx, |push, _| push.wide = wide);
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h_0()
    };
    div()
        .id(id)
        .relative()
        .w_full()
        .when(x != 0.0, |slot| slot.overflow_hidden())
        .children(red)
        .child(div().relative().when(x != 0.0, |place| place.left(pt(x))).child(row))
        .child(room)
        .children(watch)
        .into_any_element()
}

/// Hears two fingers and the pointer over the row.
fn watch(state: &Entity<Push>, pushes: Pushes, reduce: bool) -> impl IntoElement + use<> {
    let state = state.clone();
    let started = Instant::now();
    let pull = {
        let state = state.clone();
        move |by: f32, cx: &mut App| {
            let came = state.update(cx, |push, cx| {
                cx.notify();
                push.pull(by, reduce)
            });
            if came {
                tick_trackpad(cx);
            }
        }
    };
    let let_go = {
        let (state, on_off) = (state.clone(), pushes.on_off.clone());
        move |speed: f32, window: &mut Window, cx: &mut App| {
            let thrown = state.update(cx, |push, cx| {
                cx.notify();
                push.let_go(speed, reduce)
            });
            if thrown {
                on_off(window, cx);
            }
        }
    };
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds: Bounds<Pixels>, hitbox, window, _| {
            let over = hitbox.clone();
            let (fingers, pulled, released) = (state.clone(), pull.clone(), let_go.clone());
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let mut sample = ScrollSample::of(event, bounds, started.elapsed().as_secs_f64());
                sample.inside &= over.should_handle_scroll(window);
                let (take, swipe) =
                    fingers.update(cx, |push, _| if push.thrown { (false, None) } else { push.fingers.feed(sample) });
                if take {
                    cx.stop_propagation();
                }
                match swipe {
                    Some(swipe) if matches!(swipe.phase, SwipePhase::Begin | SwipePhase::Move) => pulled(swipe.dx, cx),
                    Some(swipe) if swipe.phase == SwipePhase::End => released(swipe.velocity, window, cx),
                    Some(_) => fingers.update(cx, |push, cx| {
                        push.past = false;
                        push.let_go(0.0, reduce);
                        cx.notify();
                    }),
                    None => {}
                }
            });
            let Some(from) = pushes.by_hand else { return };
            let press = state.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                let inside = event.position.x - bounds.left() >= pt(from) && hitbox.is_hovered(window);
                if phase != DispatchPhase::Capture || event.button != MouseButton::Left || !inside || event.modifiers.modified() {
                    return;
                }
                press.update(cx, |push, _| {
                    let pace = Pace::start(event.position.x.into(), Instant::now());
                    push.hand = (!push.thrown).then_some(Hand { from: event.position, pace, pushes: false });
                });
            });
            let (follow, pulled) = (state.clone(), pull.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture || follow.read(cx).hand.is_none() {
                    return;
                }
                let moved = follow.update(cx, |push, cx| {
                    let hand = push.hand.as_mut()?;
                    let by = event.position - hand.from;
                    let (x, y) = (f32::from(by.x), f32::from(by.y));
                    if !event.dragging() {
                        // Let go where the window couldn't see it.
                        let pushed = hand.pushes;
                        push.hand = None;
                        if pushed {
                            push.past = false;
                            push.let_go(0.0, reduce);
                            cx.notify();
                        }
                        return None;
                    }
                    hand.pace.feed(event.position.x.into(), Instant::now());
                    if !hand.pushes && x.hypot(y) > space::XS {
                        if x < 0.0 && x.abs() > y.abs() {
                            hand.pushes = true;
                        } else {
                            push.hand = None;
                            return None;
                        }
                    }
                    push.hand.as_ref().filter(|hand| hand.pushes).map(|_| x)
                });
                if let Some(x) = moved {
                    cx.stop_propagation();
                    pulled(x, cx);
                }
            });
            let hand = state.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || event.button != MouseButton::Left || hand.read(cx).hand.is_none() {
                    return;
                }
                let held = hand.update(cx, |push, _| push.hand.take());
                if let Some(held) = held.filter(|held| held.pushes) {
                    cx.stop_propagation();
                    let_go(held.pace.speed(Instant::now()), window, cx);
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

    fn push(wide: f32) -> Push {
        Push { wide, ..Push::default() }
    }

    fn run(push: &mut Push, ms: u64) -> Vec<f64> {
        let start = Instant::now();
        (1..=ms / 16)
            .map(|step| {
                let now = start + Duration::from_millis(step * 16);
                push.deep.tick(now);
                push.bin.tick(now);
                push.x.tick(now)
            })
            .collect()
    }

    #[test]
    fn a_row_follows_to_the_left_and_hardly_to_the_right() {
        assert_eq!(follows(-80.0, 500.0), -80.0);
        assert_eq!(follows(-360.0, 500.0), -360.0);
        assert_eq!(follows(-400.0, 500.0), -370.0, "less and less past most of it");
        assert_eq!(follows(100.0, 500.0), 18.0);
    }

    #[test]
    fn it_ticks_once_as_it_comes_past_the_line() {
        let mut row = push(500.0);
        assert!(!row.pull(-90.0, false));
        assert!(row.pull(-93.0, false) && row.past);
        assert!(!row.pull(-140.0, false), "it is past it already");
        assert!(!row.pull(-60.0, false) && !row.past, "it can still be taken back");
        assert!(row.pull(-100.0, false));
    }

    #[test]
    fn let_go_before_the_line_it_swings_back_and_past_it_leaves() {
        let mut row = push(500.0);
        row.pull(-70.0, false);
        assert!(!row.let_go(0.0, false));
        let back = run(&mut row, 900);
        assert!(back.iter().any(|x| *x > 0.5), "a little past its place: {back:?}");
        assert!(back.last().unwrap().abs() < 0.2);

        let mut row = push(500.0);
        row.pull(-120.0, false);
        assert!(row.let_go(0.0, false));
        let out = run(&mut row, 600);
        assert!(out.windows(2).all(|pair| pair[1] <= pair[0]), "it never turns round");
        assert!(*out.last().unwrap() < -500.0);
    }

    #[test]
    fn a_fling_throws_it_away_from_before_the_line() {
        let mut row = push(500.0);
        row.pull(-50.0, false);
        assert!(row.let_go(-1200.0, false));
        let mut slow = push(500.0);
        slow.pull(-50.0, false);
        assert!(!slow.let_go(-500.0, false));
        let mut barely = push(500.0);
        barely.pull(-20.0, false);
        assert!(!barely.let_go(-1200.0, false), "it has hardly moved");
    }

    #[test]
    fn nothing_swings_with_reduce_motion() {
        let mut row = push(500.0);
        row.pull(-60.0, true);
        row.let_go(0.0, true);
        assert!(row.x.value() == 0.0 && !row.moving());
        row.pull(-120.0, true);
        assert!(row.let_go(0.0, true) && !row.moving());
    }
}

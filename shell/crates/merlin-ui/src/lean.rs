//! Dots that notice the pointer: those near it lean towards it and brighten,
//! and a press sends a ring out that pushes them aside as it passes. Nothing
//! moves until the pointer does.

use std::time::Instant;

use gpui::{
    App, Bounds, DispatchPhase, ElementId, Entity, HitboxBehavior, IntoElement, MouseDownEvent, MouseExitEvent, MouseMoveEvent,
    Pixels, Window, canvas, point, prelude::*,
};
use merlin_theme::motion::marks::lean as motion;

use crate::motion::SpringValue;
use crate::style::pt;

type At = (f64, f64);

/// Where the pointer pulls, how hard, and the rings on their way out.
#[derive(Debug)]
pub struct Lean {
    x: SpringValue,
    y: SpringValue,
    on: SpringValue,
    rings: Vec<(At, Instant)>,
}

impl Lean {
    fn new() -> Self {
        let at = |spring| SpringValue::at(spring, 0.0).resting_within(0.05, 1.0);
        Self { x: at(motion::follows()), y: at(motion::follows()), on: SpringValue::at(motion::fades(), 0.0), rings: Vec::new() }
    }

    /// The pointer is at `to` in the window, or has left. True when that
    /// changes anything.
    fn aim(&mut self, to: Option<At>) -> bool {
        let was = (self.x.target(), self.y.target(), self.on.target());
        match to {
            Some((x, y)) => {
                // It starts to pull from where the pointer came in.
                if self.on.value() <= 0.0 && self.on.target() <= 0.0 {
                    self.x.jump(x);
                    self.y.jump(y);
                }
                self.x.aim(x);
                self.y.aim(y);
                self.on.aim(1.0);
            }
            None => self.on.aim(0.0),
        }
        was != (self.x.target(), self.y.target(), self.on.target())
    }

    /// Goes on to `now`. Says whether anything still moves.
    fn tick(&mut self, now: Instant) -> bool {
        self.x.tick(now);
        self.y.tick(now);
        self.on.tick(now);
        self.rings.retain(|(_, since)| now.duration_since(*since) < motion::LASTS);
        self.x.moving() || self.y.moving() || self.on.moving() || !self.rings.is_empty()
    }

    fn at(&self, now: Instant) -> Leaning {
        let ring = |(from, since): &(At, Instant)| {
            let since = now.duration_since(*since).as_secs_f64();
            let left = (1.0 - since / motion::LASTS.as_secs_f64()).max(0.0);
            Ring { from: *from, out: motion::RUNS * since, strength: left.powf(motion::DIES) }
        };
        Leaning {
            to: (self.x.value(), self.y.value()),
            pull: self.on.value().clamp(0.0, 1.0),
            rings: self.rings.iter().map(ring).collect(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Ring {
    from: At,
    out: f64,
    strength: f64,
}

/// What pulls and pushes the dots in this frame: nothing, by default.
#[derive(Clone, Debug, Default)]
pub struct Leaning {
    to: At,
    pull: f64,
    rings: Vec<Ring>,
}

/// What that does to one dot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leant {
    by: At,
    size: f64,
    /// How much brighter it is, 0 to 1.
    pub light: f32,
}

impl Leaning {
    /// What becomes of the dot at `at` in the window, if anything.
    pub fn of(&self, at: gpui::Point<Pixels>) -> Option<Leant> {
        let at = (f64::from(f32::from(at.x)), f64::from(f32::from(at.y)));
        let (mut by, mut size, mut light) = ((0.0, 0.0), 1.0, 0.0);
        let mut goes = |way: At, far: f64, length: f64| {
            if far > 0.0 {
                by = (by.0 + way.0 / far * length, by.1 + way.1 / far * length);
            }
        };
        let way = (self.to.0 - at.0, self.to.1 - at.1);
        let far = way.0.hypot(way.1);
        let near = (1.0 - far / motion::NEAR).max(0.0).powf(motion::EASES) * self.pull;
        if near > 0.0 {
            goes(way, far, (far * motion::SHARE).min(motion::MOST) * near);
            size *= 1.0 + motion::GROWS * near;
            light += motion::LIGHTENS * near;
        }
        for ring in &self.rings {
            let way = (at.0 - ring.from.0, at.1 - ring.from.1);
            let far = way.0.hypot(way.1);
            let near = (1.0 - (far - ring.out).abs() / motion::WIDE).max(0.0);
            let felt = (near * std::f64::consts::FRAC_PI_2).sin() * ring.strength;
            goes(way, far, motion::PUSHES * felt);
            size *= 1.0 + motion::SWELLS * felt;
            light += motion::LIGHTS * felt;
        }
        (size > 1.0 + 1e-4).then_some(Leant { by, size, light: light as f32 })
    }
}

impl Leant {
    /// Paints the dot whose middle is at `middle` while it rests where it is
    /// now, between pixels too.
    pub fn paint(&self, middle: gpui::Point<Pixels>, window: &mut Window, dot: impl FnOnce(&mut Window)) {
        // Growing about a point beside it, it moves as far as it should.
        let beside = 1.0 / (1.0 - self.size);
        let about = middle + point(pt((self.by.0 * beside) as f32), pt((self.by.1 * beside) as f32));
        window.with_scale(about, self.size as f32, dot);
    }
}

/// What pulls at the dots under `id` and how they are in this frame. While not
/// `awake` it lets go of them.
pub fn use_lean(id: impl Into<ElementId>, awake: bool, window: &mut Window, cx: &mut App) -> (Entity<Lean>, Leaning) {
    let lean = window.use_keyed_state(id, cx, |_, _| Lean::new());
    let now = Instant::now();
    let (leaning, moving) = lean.update(cx, |lean, _| {
        if !awake {
            lean.aim(None);
        }
        let moving = lean.tick(now);
        (lean.at(now), moving)
    });
    if moving {
        window.request_animation_frame();
    }
    (lean, leaning)
}

/// Feels for the pointer over the whole of what it is put in, under all that
/// lies there.
pub fn feels(lean: &Entity<Lean>) -> impl IntoElement + use<> {
    let lean = lean.clone();
    canvas(
        |bounds: Bounds<Pixels>, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let at = |position: gpui::Point<Pixels>| (f64::from(f32::from(position.x)), f64::from(f32::from(position.y)));
            let (moved, over) = (lean.clone(), hitbox.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    let to = over.is_hovered(window).then(|| at(event.position));
                    moved.update(cx, |lean, cx| lean.aim(to).then(|| cx.notify()));
                }
            });
            let left = lean.clone();
            window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    left.update(cx, |lean, cx| lean.aim(None).then(|| cx.notify()));
                }
            });
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && hitbox.is_hovered(window) {
                    lean.update(cx, |lean, cx| {
                        lean.rings.push((at(event.position), Instant::now()));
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
    use std::time::Duration;

    fn dot(x: f32, y: f32) -> gpui::Point<Pixels> {
        point(pt(x), pt(y))
    }

    #[test]
    fn nothing_moves_until_the_pointer_does() {
        assert_eq!(Leaning::default().of(dot(0.0, 0.0)), None);
        let mut lean = Lean::new();
        assert!(!lean.tick(Instant::now()));
        assert!(!lean.aim(None), "a pointer that was never there can't leave");
    }

    #[test]
    fn near_dots_go_towards_the_pointer_and_never_past_it() {
        let leaning = Leaning { to: (100.0, 100.0), pull: 1.0, rings: Vec::new() };
        for far in [1.0_f32, 4.0, 12.0, 30.0, 60.0] {
            let leant = leaning.of(dot(100.0 - far, 100.0)).expect("it is near");
            assert!(leant.by.0 > 0.0 && leant.by.0 <= motion::MOST && leant.by.0 < f64::from(far), "{far}: {leant:?}");
            assert!(leant.by.1.abs() < 1e-9 && leant.size <= 1.0 + motion::GROWS && leant.light > 0.0);
        }
        let under = leaning.of(dot(100.0, 100.0)).expect("the one under it grows");
        assert_eq!(under.by, (0.0, 0.0));
        assert_eq!(leaning.of(dot(164.0, 100.0)), None);
    }

    #[test]
    fn a_ring_pushes_dots_out_as_it_passes_and_dies_away() {
        let start = Instant::now();
        let mut lean = Lean::new();
        lean.rings.push(((0.0, 0.0), start));
        let at = |lean: &Lean, ms: u64, far: f32| lean.at(start + Duration::from_millis(ms)).of(dot(far, 0.0));
        assert_eq!(at(&lean, 0, 100.0), None);
        // 380 points a second: it is at 95 after a quarter of one.
        let passing = at(&lean, 250, 95.0).expect("it is there");
        assert!(passing.by.0 > 3.0 && passing.size > 1.2, "{passing:?}");
        assert_eq!(at(&lean, 250, 200.0), None);
        let late = at(&lean, 1000, 380.0).expect("it is there");
        assert!(late.by.0 < passing.by.0 / 4.0);
        assert!(lean.tick(start + Duration::from_millis(500)));
        assert!(!lean.tick(start + motion::LASTS));
    }
}

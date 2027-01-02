//! Petals in the Space's colours: seven that burst from a bookmark as it is
//! made, and a handful thrown up from a button for the few big moments.

use std::f64::consts::{FRAC_PI_2, TAU};
use std::time::{Duration, Instant};

use gpui::{AnyElement, App, ElementId, PathBuilder, Pixels, Point, Window, canvas, deferred, point, prelude::*};
use merlin_theme::Rgba;
use merlin_theme::motion::{curve, marks::bookmark, marks::petals as thrown, spring};
use merlin_theme::tokens::marks::{self as shape, At};

use crate::motion::SpringValue;
use crate::style::{color, pt};
use crate::surface::{Level, layer};

/// The colours the petals take turns in.
pub type Inks = [Rgba; 3];

/// How far into `of` the time `t` is, 0 to 1.
fn share(t: Duration, of: Duration) -> f64 {
    (t.as_secs_f64() / of.as_secs_f64()).clamp(0.0, 1.0)
}

/// Where a petal is: its place, its turn in radians, and its size each way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lie {
    at: (f64, f64),
    turn: f64,
    size: (f64, f64),
}

/// Draws an outline of curves from `foot` round to it again, turned about
/// its `middle`, which lies at `lie` from `origin`.
fn paint_petal(
    outline: &[(At, At, At)],
    foot: At,
    middle: f32,
    lie: Lie,
    origin: Point<Pixels>,
    ink: gpui::Hsla,
    window: &mut Window,
) {
    let (sin, cos) = lie.turn.sin_cos();
    let at = |(x, y): At| {
        let (x, y) = (f64::from(x) * lie.size.0, f64::from(y - middle) * lie.size.1);
        origin + point(pt((lie.at.0 + x * cos - y * sin) as f32), pt((lie.at.1 + x * sin + y * cos) as f32))
    };
    let mut path = PathBuilder::fill();
    path.move_to(at(foot));
    for (to, a, b) in outline {
        path.cubic_bezier_to(at(*to), at(*a), at(*b));
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, ink);
    }
}

/// Petal `index` of a bookmark's burst, `t` of the way.
fn bursting(index: usize, t: f64) -> Lie {
    let round = index as f64 / shape::BURST_PETALS as f64 * TAU - FRAC_PI_2;
    let odd = index % 2 == 1;
    let (near, far) = (f64::from(shape::BURST_FROM), f64::from(if odd { shape::BURST_FAR.1 } else { shape::BURST_FAR.0 }));
    let out = near + far * curve::SLIDE.ease(t);
    let size = bookmark::PETAL_SIZE
        * if t < bookmark::PETAL_GROWN {
            t / bookmark::PETAL_GROWN
        } else {
            1.0 - curve::EXIT.ease((t - bookmark::PETAL_GROWN) / (1.0 - bookmark::PETAL_GROWN))
        };
    let spin = bookmark::PETAL_TURNS.to_radians() * t * if odd { 1.0 } else { -1.0 };
    Lie {
        at: (round.cos() * out, round.sin() * out + bookmark::PETAL_FALLS * t * t),
        turn: round + FRAC_PI_2 + spin,
        size: (size.max(0.0), size.max(0.0)),
    }
}

/// The ring that the disc opens into, `t` of the way: its outer radius, the
/// width of its line, and its strength.
fn ring(t: f64) -> (f64, f64, f64) {
    let part = |from: f64, to: f64| ((t - from) / (to - from)).clamp(0.0, 1.0);
    let radius = f64::from(shape::BURST_RING) * curve::SLIDE.ease(part(0.0, bookmark::GROWN));
    let open = curve::SLIDE.ease(part(bookmark::OPENS, 1.0));
    (radius, radius * (1.0 - open), 1.0 - part(bookmark::FADES, 1.0))
}

/// How the bookmark stands, and the burst around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    /// The bookmark's size, 1 at rest.
    pub size: f32,
    /// How long ago it was made, while the burst lasts.
    pub since: Option<Duration>,
}

struct Bursting<S> {
    on: bool,
    subject: S,
    since: Option<Instant>,
    settle: SpringValue,
}

/// The burst as `on` comes true for the same `subject`; taken back, the mark
/// only settles. Another subject is simply as it is.
pub fn use_burst<S: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    on: bool,
    subject: S,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> Burst {
    let first = subject.clone();
    let state = window.use_keyed_state(id, cx, |_, _| Bursting {
        on,
        subject: first,
        since: None,
        settle: SpringValue::at(spring::release(), 1.0),
    });
    let now = Instant::now();
    let (burst, moving) = state.update(cx, |state, _| {
        let (was, same) = (std::mem::replace(&mut state.on, on), state.subject == subject);
        state.subject = subject;
        if !same || reduce {
            state.since = None;
            state.settle.jump(1.0);
        } else if on && !was {
            state.since = Some(now);
            state.settle.jump(1.0);
        } else if was && !on {
            state.since = None;
            state.settle.jump(bookmark::HELD);
            state.settle.aim(1.0);
        }
        state.since = state.since.filter(|since| now.duration_since(*since) < bookmark::SETTLED);
        let since = state.since.map(|since| now.duration_since(since));
        let size = match since {
            Some(since) => since
                .checked_sub(bookmark::MARK_AFTER)
                .map_or(0.0, |t| spring::pop().sample(0.0, 1.0, 0.0, t.as_secs_f64()).0.max(0.0)),
            None => state.settle.tick(now),
        };
        (Burst { size: size as f32, since }, since.is_some() || state.settle.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    burst
}

/// The burst around the middle of what it is put in, over everything near:
/// the ring in `accent`, the petals in `inks`.
pub fn burst(since: Duration, inks: Inks, accent: Rgba) -> AnyElement {
    let t = share(since, bookmark::RING);
    let flies = since.checked_sub(bookmark::PETALS_AFTER).map(|since| share(since, bookmark::PETALS)).filter(|t| *t < 1.0);
    let drawing = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let middle = bounds.center();
            let (radius, width, strength) = ring(t);
            if strength > 0.0 && width > 0.0 {
                let round = pt((radius - width / 2.0) as f32);
                let mut path = PathBuilder::stroke(pt(width as f32));
                path.move_to(middle - point(round, pt(0.0)));
                for side in [round, -round] {
                    path.arc_to(point(round, round), pt(0.0), false, true, middle + point(side, pt(0.0)));
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color(accent.with_alpha(accent.a * strength as f32)));
                }
            }
            for index in 0..flies.map_or(0, |_| shape::BURST_PETALS) {
                let lie = bursting(index, flies.unwrap_or(1.0));
                let ink = color(inks[index % inks.len()]);
                paint_petal(&shape::SLIM, shape::SLIM_FOOT, shape::SLIM_MIDDLE, lie, middle, ink, window);
            }
        },
    );
    deferred(drawing.absolute().inset_0()).with_priority(Level::Chrome.order() as usize).into_any_element()
}

/// One thrown petal.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Thrown {
    speed: (f64, f64),
    turn: f64,
    spin: f64,
    sways: f64,
    flutters: f64,
    size: f64,
    waits: Duration,
}

/// Numbers that only have to look like chance, the same for the same seed.
struct Chance(u64);

impl Chance {
    fn next(&mut self, (from, to): (f64, f64)) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        from + (to - from) * ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A handful of petals on their way up from a place in the window, and down.
#[derive(Clone, Debug)]
pub struct Petals {
    from: (f32, f32),
    inks: Inks,
    since: Instant,
    each: Vec<Thrown>,
}

impl Petals {
    /// Thrown up now from `from`. `seed` is what their chances come from.
    pub fn thrown(from: (f32, f32), inks: Inks, seed: u64) -> Self {
        let mut chance = Chance(seed);
        let each = (0..thrown::MANY)
            .map(|index| {
                let fan = (index as f64 / (thrown::MANY - 1) as f64 - 0.5) * thrown::FAN;
                let up = fan - FRAC_PI_2 + chance.next((-0.12, 0.12));
                let speed = chance.next(thrown::SPEED);
                Thrown {
                    speed: (up.cos() * speed, up.sin() * speed),
                    turn: chance.next((0.0, TAU)),
                    spin: chance.next((-thrown::SPIN, thrown::SPIN)).to_radians(),
                    sways: chance.next((0.0, TAU)),
                    flutters: chance.next(thrown::FLUTTER),
                    size: chance.next(thrown::SIZE),
                    waits: thrown::APART.mul_f64(chance.next((0.0, 1.0))),
                }
            })
            .collect();
        Self { from, inks, since: Instant::now(), each }
    }

    /// They have all faded by then.
    pub fn over(&self) -> bool {
        self.since.elapsed() >= thrown::FADES_AFTER + thrown::FADES
    }

    /// Over the whole window, for as long as they are in the air.
    pub fn draw(&self, window: &mut Window) -> Option<AnyElement> {
        if self.over() {
            return None;
        }
        window.request_animation_frame();
        let (petals, since) = (self.clone(), self.since.elapsed());
        let drawing = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let fades = 1.0 - share(since.saturating_sub(thrown::FADES_AFTER), thrown::FADES);
                let origin = bounds.origin + point(pt(petals.from.0), pt(petals.from.1));
                for (index, petal) in petals.each.iter().enumerate() {
                    let Some(t) = since.checked_sub(petal.waits) else { continue };
                    let ink = petals.inks[index % petals.inks.len()];
                    let ink = color(ink.with_alpha(ink.a * fades as f32));
                    let lie = petal.at(t.as_secs_f64());
                    paint_petal(&shape::FULL, shape::FULL_FOOT, shape::FULL_MIDDLE, lie, origin, ink, window);
                }
            },
        );
        Some(layer(Level::Activity, drawing.absolute().inset_0()).into_any_element())
    }
}

impl Thrown {
    /// Where it is `t` seconds after it set off. The air slows it, so that
    /// it soon falls at one pace, swaying and turning its face.
    fn at(&self, t: f64) -> Lie {
        let (drag, sinks) = (thrown::DRAG, thrown::FALL / thrown::DRAG);
        let slowed = (1.0 - (-drag * t).exp()) / drag;
        let sway = thrown::SWAY / self.flutters * (self.sways.cos() - (self.flutters * t + self.sways).cos());
        let face = (self.flutters * 0.8 * t + self.sways).cos().abs();
        Lie {
            at: (self.speed.0 * slowed + sway, (self.speed.1 - sinks) * slowed + sinks * t),
            turn: self.turn + self.spin * t,
            size: (self.size * (0.35 + 0.65 * face), self.size),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disc_grows_before_it_opens_and_then_it_fades() {
        let (radius, width, strength) = ring(0.3);
        assert!(radius > 12.0 && (width - radius).abs() < 1e-9, "still a disc: {radius} {width}");
        assert_eq!(strength, 1.0);
        let (radius, width, _) = ring(0.6);
        assert!((radius - f64::from(shape::BURST_RING)).abs() < 1e-6 && width < radius / 2.0, "open: {width}");
        assert!(ring(1.0).2 <= 0.0);
    }

    #[test]
    fn a_burst_opens_evenly_and_is_gone_at_its_end() {
        for index in 0..shape::BURST_PETALS {
            assert_eq!(bursting(index, 0.0).size.0, 0.0);
            assert!(bursting(index, 1.0).size.0 < 1e-6);
            let Lie { at, size, .. } = bursting(index, 0.4);
            let far = at.0.hypot(at.1);
            assert!((20.0..33.0).contains(&far) && size.0 > 0.3, "{index}: {far} {size:?}");
        }
    }

    #[test]
    fn thrown_petals_go_up_in_a_fan_then_sink_together() {
        let petals = Petals::thrown((0.0, 0.0), [Rgba::WHITE; 3], 7);
        assert_eq!(petals.each.len(), thrown::MANY);
        let high = |t: f64| petals.each.iter().map(|petal| petal.at(t).at.1).fold(f64::INFINITY, f64::min);
        assert!(high(0.35) < -50.0, "the best of them: {}", high(0.35));
        for petal in &petals.each {
            let (early, late) = (petal.at(1.2).at.1, petal.at(1.6).at.1);
            assert!(late > early, "it falls by then");
            assert!(petal.at(1.7).at.0.abs() < 220.0);
        }
        let sides = |right: bool| petals.each.iter().filter(|petal| (petal.speed.0 > 0.0) == right).count();
        assert!(sides(true) > 5 && sides(false) > 5);
        assert_eq!(petals.each, Petals::thrown((0.0, 0.0), [Rgba::WHITE; 3], 7).each, "the same for the same seed");
    }
}

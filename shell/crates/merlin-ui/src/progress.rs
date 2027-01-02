//! A bar of how far something has come. While that isn't known a run of
//! light crosses it again and again; once it is, that run finishes as the
//! bar fills from the left. Full, a glint crosses it.

use std::f64::consts::PI;
use std::time::{Duration, Instant};

use gpui::{App, ElementId, Role as AxRole, Window, div, linear_color_stop, linear_gradient, prelude::*, relative};
use merlin_theme::motion::waiting::bar as motion;
use merlin_theme::motion::{Curve, curve};
use merlin_theme::tokens::geometry;
use merlin_theme::{Rgba, Role};

use crate::motion::SpringValue;
use crate::style::{Tokens, color, pt, theme};

/// The bar between frames.
#[derive(Debug)]
struct Filling {
    filled: SpringValue,
    /// Light runs along it since, and until.
    runs: Option<(Instant, Option<Instant>)>,
    fresh: bool,
}

/// What is seen of it: how much is filled, and where a run of light begins
/// and ends, all from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bar {
    filled: f64,
    run: Option<(f64, f64)>,
    moving: bool,
}

/// Where a run of light is `t` of the way through its round.
fn run_at(t: f64) -> (f64, f64) {
    let eased = |t: f64| Curve::Bezier(0.45, 0.0, 0.55, 1.0).ease(t.clamp(0.0, 1.0));
    (eased((t - motion::TAIL) / (1.0 - motion::TAIL)), eased(t / motion::HEAD))
}

impl Filling {
    fn new() -> Self {
        Self { filled: SpringValue::at(motion::fill(), 0.0), runs: None, fresh: true }
    }

    fn at(&mut self, value: Option<f64>, still: bool, now: Instant) -> Bar {
        let fresh = std::mem::take(&mut self.fresh);
        match value {
            Some(value) if fresh || still => self.filled.jump(value),
            Some(value) => self.filled.aim(value),
            None => self.filled.jump(0.0),
        }
        let round = motion::ROUND.as_secs_f64();
        let into = |start: Instant| now.saturating_duration_since(start).as_secs_f64() / round;
        self.runs = match (self.runs, value.is_none() && !still) {
            (None, true) => Some((now, None)),
            (Some((start, _)), true) => Some((start, None)),
            // It is known now: this round is the last.
            (Some((start, None)), false) if !still => Some((start, Some(start + motion::ROUND.mul_f64(into(start).ceil())))),
            (Some((start, Some(end))), false) if now < end && !still => Some((start, Some(end))),
            _ => None,
        };
        let run = self.runs.map(|(start, _)| run_at(into(start).fract()));
        let filled = self.filled.tick(now).clamp(0.0, 1.0);
        Bar { filled, run, moving: run.is_some() || self.filled.moving() }
    }
}

#[derive(IntoElement)]
pub struct ProgressBar {
    id: ElementId,
    value: Option<f64>,
    paused: bool,
    done: Option<Duration>,
}

debug_fields!(ProgressBar { id, value, paused, done });

impl ProgressBar {
    /// `value` of the way, 0 to 1, or not known.
    pub fn new(id: impl Into<ElementId>, value: Option<f64>) -> Self {
        Self { id: id.into(), value, paused: false, done: None }
    }
    pub fn paused(mut self, paused: bool) -> Self {
        self.paused = paused;
        self
    }
    /// It was all there this long ago: the glint crosses it.
    pub fn done(mut self, since: Option<Duration>) -> Self {
        self.done = since;
        self
    }
}

/// How full a bar that isn't moving looks when nobody knows how far it is.
const UNKNOWN: f64 = 0.3;
/// The least that shows, so a bar never looks empty.
const LEAST: f64 = 0.03;

impl RenderOnce for ProgressBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let still = theme.reduce_motion || (self.paused && self.value.is_none());
        let state = window.use_keyed_state((self.id.clone(), "bar"), cx, |_, _| Filling::new());
        let bar = state.update(cx, |filling, _| filling.at(self.value, still, Instant::now()));
        let glint = self
            .done
            .filter(|_| !theme.reduce_motion)
            .map(|since| (since.saturating_sub(motion::FULL).as_secs_f64() / motion::GLINT.as_secs_f64(), since < motion::DONE));
        if bar.moving || glint.is_some_and(|(_, going)| going) {
            window.request_animation_frame();
        }
        let tone = if self.paused { Role::TextTertiary } else { Role::ProgressFill };
        let filled = match self.value {
            None if still => UNKNOWN,
            None => 0.0,
            Some(_) => bar.filled.max(LEAST),
        };
        let piece = |from: f64, to: f64| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(relative(from as f32))
                .w(relative((to - from).max(0.0) as f32))
                .rounded_full()
        };
        div()
            .id(self.id)
            .role(AxRole::ProgressIndicator)
            .when_some(self.value, |track, value| track.aria_numeric_value(value * 100.0))
            .relative()
            .w_full()
            .h(pt(geometry::PROGRESS - geometry::HAIRLINE))
            .rounded_full()
            .fill(Role::ProgressTrack, &theme)
            .overflow_hidden()
            .when(filled > 0.0, |track| track.child(piece(0.0, filled).fill(tone, &theme)))
            .children(bar.run.map(|(tail, head)| piece(tail, head).fill(tone, &theme)))
            .children(glint.filter(|(t, _)| *t > 0.0 && *t < 1.0).map(|(t, _)| {
                let at = -motion::GLINT_WIDTH + (1.0 + motion::GLINT_WIDTH) * curve::MOVE.ease(t);
                let (clear, bright) = (color(Rgba::WHITE.with_alpha(0.0)), color(Rgba::WHITE));
                let half = |from, to| {
                    div().h_full().w(relative(0.5)).bg(linear_gradient(
                        90.0,
                        linear_color_stop(from, 0.0),
                        linear_color_stop(to, 1.0),
                    ))
                };
                piece(at, at + motion::GLINT_WIDTH)
                    .flex()
                    .flex_row()
                    .opacity((PI * t).sin() as f32)
                    .child(half(clear, bright))
                    .child(half(bright, clear))
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn light_runs_while_nothing_is_known_and_its_last_round_ends_as_it_fills() {
        let start = Instant::now();
        let mut filling = Filling::new();
        filling.at(None, false, start);
        let seen = filling.at(None, false, at(start, 650));
        let (tail, head) = seen.run.unwrap();
        assert!(tail < head && seen.filled == 0.0);
        // The size is known from here on.
        let mut most = 0.0_f64;
        for ms in (900..2800).step_by(16) {
            let seen = filling.at(Some(0.4), false, at(start, ms));
            assert_eq!(seen.run.is_some(), ms < 1300, "it ends its round and starts no other: {ms} ms");
            most = most.max(seen.filled);
        }
        assert!((0.399..=0.4001).contains(&most), "never past it: {most}");
    }

    #[test]
    fn one_that_is_known_from_the_start_is_simply_there() {
        let mut filling = Filling::new();
        let seen = filling.at(Some(0.7), false, Instant::now());
        assert_eq!(seen, Bar { filled: 0.7, run: None, moving: false });
    }

    #[test]
    fn a_run_comes_in_at_one_end_and_goes_out_at_the_other() {
        assert_eq!(run_at(0.0), (0.0, 0.0));
        assert_eq!(run_at(1.0), (1.0, 1.0));
    }
}

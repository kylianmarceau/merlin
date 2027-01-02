//! The player's glyphs: play and pause are one shape whose halves pull
//! apart, and an arrow that skips leaves the way it points as its twin comes
//! in behind it.

use std::time::Instant;

use gpui::{
    AnyElement, App, ElementId, LineCap, LineJoin, PathBuilder, PathStyle, SharedString, StrokeOptions, Window, canvas, div,
    point, prelude::*,
};
use merlin_theme::motion::{curve, marks::player as motion, spring};
use merlin_theme::tokens::{marks as shape, waiting::UNITS};
use merlin_theme::{Role, Theme};

use crate::icon::{IconSize, IconWeight, icon};
use crate::motion::SpringValue;
use crate::style::{color, pt};

/// The halves `t` of the way from play to pause, corner by corner.
fn halves(t: f32) -> [[shape::At; 4]; 2] {
    let mix = |a: f32, b: f32| a + (b - a) * t;
    [0, 1].map(|half: usize| {
        [0, 1, 2, 3].map(|corner: usize| {
            let (from, to): (shape::At, shape::At) = (shape::PLAY[half][corner], shape::PAUSE[half][corner]);
            (mix(from.0, to.0), mix(from.1, to.1))
        })
    })
}

struct Melting {
    playing: bool,
    melt: SpringValue,
    dip: SpringValue,
}

/// Pause while `playing` and play while not, melting from one to the other.
pub fn play_pause(
    id: impl Into<ElementId>,
    playing: bool,
    size: IconSize,
    tone: Role,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let whole = |playing: bool| f64::from(u8::from(playing));
    let state = window.use_keyed_state(id, cx, |_, _| Melting {
        playing,
        melt: SpringValue::at(motion::melt(), whole(playing)),
        dip: SpringValue::at(spring::pop(), 1.0),
    });
    let now = Instant::now();
    let (melt, dip, moving) = state.update(cx, |state, _| {
        if theme.reduce_motion {
            state.melt.jump(whole(playing));
            state.dip.jump(1.0);
        } else if state.playing != playing {
            state.melt.aim(whole(playing));
            state.dip.jump(motion::DIP);
            state.dip.aim(1.0);
        }
        state.playing = playing;
        (state.melt.tick(now) as f32, state.dip.tick(now) as f32, state.melt.moving() || state.dip.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    let ink = color(theme.colors.get(tone));
    let drawing = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let unit = bounds.size.width / UNITS;
            let at = |(x, y): shape::At| bounds.origin + point(unit * x, unit * y);
            // Its line is part of it, and rounds its corners.
            let line = PathStyle::Stroke(StrokeOptions {
                line_width: f32::from(unit) * shape::PLAY_LINE,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..StrokeOptions::default()
            });
            for mut path in [PathBuilder::fill(), PathBuilder::default().with_style(line)] {
                for half in halves(melt) {
                    path.move_to(at(half[0]));
                    half[1..].iter().for_each(|corner| path.line_to(at(*corner)));
                    path.close();
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, ink);
                }
            }
        },
    );
    div().flex_none().size(pt(size.points())).scale(dip).child(drawing.size_full()).into_any_element()
}

/// Which way a skip goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Back,
    On,
}

impl Way {
    pub const fn sign(self) -> f64 {
        match self {
            Self::Back => -1.0,
            Self::On => 1.0,
        }
    }
}

/// An arrow that points `way`, sent off once each time `sent` goes up.
#[allow(clippy::too_many_arguments, reason = "an icon's look, and where it goes")]
pub fn skipping(
    id: impl Into<ElementId>,
    symbol: impl Into<SharedString>,
    way: Way,
    sent: u32,
    size: IconSize,
    tone: Role,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let symbol = symbol.into();
    let state = window.use_keyed_state(id, cx, |_, _| (sent, SpringValue::at(motion::skip(), 1.0)));
    let (run, moving) = state.update(cx, |(last, run), _| {
        if *last != sent && !theme.reduce_motion {
            run.jump(0.0);
            run.aim(1.0);
        }
        *last = sent;
        (run.tick(Instant::now()), run.moving())
    });
    let arrow = |window: &mut Window, cx: &mut App| -> AnyElement {
        icon(symbol.clone(), tone, size, IconWeight::Medium, theme, window, cx).into_any_element()
    };
    if !moving {
        return arrow(window, cx);
    }
    window.request_animation_frame();
    let along = way.sign() * motion::SKIPS;
    let at = |run: f64, strength: f64| {
        div().absolute().top_0().left(pt((along * run) as f32)).opacity(strength.clamp(0.0, 1.0) as f32)
    };
    let (gone, here) = (at(run, 1.0 - run * 1.3), at(run - 1.0, run * 1.3 - 0.3));
    let (gone, here) = (gone.child(arrow(window, cx)), here.child(arrow(window, cx)));
    div().relative().flex_none().size(pt(size.points())).child(gone).child(here).into_any_element()
}

/// A line whose words roll to the next ones: up on the way on, down on the
/// way back. `draw` draws a line of them.
#[allow(clippy::too_many_arguments, reason = "a line of words, and where it goes")]
pub fn rolled(
    id: impl Into<ElementId>,
    words: SharedString,
    way: Way,
    line: f32,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
    draw: impl Fn(&SharedString) -> AnyElement,
) -> AnyElement {
    let first = words.clone();
    let state = window.use_keyed_state(id, cx, |_, _| (first, None::<(SharedString, Instant)>));
    let was = state.update(cx, |(now, was), _| {
        if *now != words {
            let old = std::mem::replace(now, words.clone());
            *was = (!theme.reduce_motion).then(|| (old, Instant::now()));
        }
        *was = was.take().filter(|(_, since)| since.elapsed() < motion::ROLLS);
        was.clone()
    });
    let Some((old, since)) = was else { return draw(&words) };
    window.request_animation_frame();
    let share = |of: std::time::Duration| (since.elapsed().as_secs_f64() / of.as_secs_f64()).min(1.0);
    let (left, come) = (curve::EXIT.ease(share(motion::LEAVES)), curve::SLIDE.ease(share(motion::ROLLS)));
    let at = |by: f64| pt((by * way.sign()) as f32 * line);
    div()
        .relative()
        .h(pt(line))
        .overflow_y_hidden()
        .when(left < 1.0, |lines| {
            let old = div()
                .absolute()
                .left_0()
                .right_0()
                .top(at(-motion::LEAVES_BY * left))
                .opacity(1.0 - left as f32)
                .child(draw(&old));
            lines.child(old)
        })
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(at(motion::ROLLS_FROM * (1.0 - come)))
                .opacity(come as f32)
                .child(draw(&words)),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_and_pause_are_the_same_corners_moved() {
        assert_eq!(halves(0.0), shape::PLAY);
        assert_eq!(halves(1.0), shape::PAUSE);
        let middle = halves(0.5);
        let inside = |(x, y): shape::At| (2.0..=14.0).contains(&x) && (2.0..=14.0).contains(&y);
        assert!(middle.iter().flatten().all(|corner| inside(*corner)));
        // They only part on the way, and as the spring swings past pause.
        let apart = |t: f32| halves(t)[1][0].0 - halves(t)[0][1].0;
        assert!((0..12).all(|step| apart(step as f32 / 10.0) < apart((step + 1) as f32 / 10.0)));
        assert!(apart(0.0) > -shape::PLAY_LINE && apart(0.2) > 0.0);
    }
}

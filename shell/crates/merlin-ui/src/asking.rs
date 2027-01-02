//! The disc a site's question leads with. The symbol of what is asked for
//! acts out its part on it as the question opens, and again every so often;
//! the answer is drawn over it, and then the disc flies to the button that
//! keeps the answer.

use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, ElementId, FillOptions, LineCap, PathBuilder, PathStyle, Pixels, SharedString, StrokeOptions,
    Window, canvas, div, point, prelude::*,
};
use merlin_theme::chrome::ink_on;
use merlin_theme::motion::{acts, asking as motion, curve, spring};
use merlin_theme::tokens::asking as shape;
use merlin_theme::{Rgba, Role, Theme};

use crate::act::icon_at;
use crate::glyph::tick_ink;
use crate::motion::use_wake;
use crate::popover::Frame;
use crate::style::{Radius, Tokens, color, pt};

/// What a site was told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    Yes,
    No,
}

/// How long ago the symbol last set off, for one that acts so long after it
/// was drawn and then again and again, while `on`.
pub fn use_beat(id: impl Into<ElementId>, on: bool, reduce: bool, window: &mut Window, cx: &mut App) -> Option<Duration> {
    let id = id.into();
    let began = window.use_keyed_state(id.clone(), cx, |_, _| None::<Instant>);
    let now = Instant::now();
    let on = on && !reduce;
    let began = began.update(cx, |began, _| {
        if !on {
            *began = None;
        } else if began.is_none() {
            *began = Some(now);
        }
        *began
    });
    let beat = began.map(|began| beat_at(now.duration_since(began)));
    use_wake((id, "next"), beat.map(|(_, next)| now + next), window, cx);
    let since = beat?.0?;
    if since < motion::RING {
        window.request_animation_frame();
    }
    Some(since)
}

/// How long ago it last set off, and how soon it does next.
fn beat_at(since: Duration) -> (Option<Duration>, Duration) {
    let Some(since) = since.checked_sub(motion::FIRST) else { return (None, motion::FIRST - since) };
    let into = Duration::from_secs_f64(since.as_secs_f64() % acts::AGAIN.as_secs_f64());
    (Some(into), acts::AGAIN - into)
}

fn along(since: Duration, after: Duration, over: Duration) -> f64 {
    (since.saturating_sub(after).as_secs_f64() / over.as_secs_f64()).min(1.0)
}

/// A circle filling `bounds` grown by `by` on every side: a path, so one that
/// grows doesn't jump from pixel to pixel.
fn circle(bounds: Bounds<Pixels>, by: f32, style: PathStyle) -> Option<gpui::Path> {
    let (centre, half) = (bounds.center(), f32::from(bounds.size.width) / 2.0 + by);
    let (left, right) = (centre - point(pt(half), pt(0.0)), centre + point(pt(half), pt(0.0)));
    let mut path = PathBuilder::default().with_style(style);
    path.move_to(left);
    for to in [right, left] {
        path.arc_to(point(pt(half), pt(half)), pt(0.0), false, true, to);
    }
    path.close();
    path.build().ok()
}

fn stroke(points: f32) -> PathStyle {
    PathStyle::Stroke(StrokeOptions { line_width: points, line_cap: LineCap::Round, ..StrokeOptions::default() })
}

/// The disc with `symbol` on it, `beat` since it last acted, and the answer
/// `said` so long ago.
pub fn disc(
    symbol: &SharedString,
    beat: Option<Duration>,
    said: Option<(Said, Duration)>,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let accent = theme.colors.get(Role::Accent);
    let since = |answer: Said| {
        let since = said.filter(|(said, _)| *said == answer)?.1;
        Some(if theme.reduce_motion { Duration::MAX } else { since })
    };
    let struck = since(Said::No).map_or(0.0, |since| curve::SLIDE.ease(along(since, Duration::ZERO, motion::STRIKE)));
    let ground = accent.mix(Rgba::BLACK.mix(Rgba::WHITE, shape::PALE), motion::PALES * struck);
    let face = icon_at(symbol, ink_on(accent, theme), shape::SYMBOL, beat, window, cx);
    let ring = beat.filter(|beat| *beat < motion::RING && said.is_none()).map(|beat| {
        let t = curve::GLIDE.ease(along(beat, Duration::ZERO, motion::RING));
        let ink = color(accent.with_alpha((motion::RING_SHOWS * (1.0 - t)) as f32));
        let by = (motion::RING_GROWS * t) as f32 * shape::DISC / 2.0;
        let ring = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                if let Some(ring) = circle(bounds, by, stroke(shape::RING)) {
                    window.paint_path(ring, ink);
                }
            },
        );
        ring.absolute().inset_0()
    });
    let strike = (struck > 0.0).then(|| {
        let (edge, line) = (color(ground), color(theme.colors.get(Role::Danger)));
        let strike = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let [from, to] = shape::STRIKE;
                let at = |x: f32, y: f32| bounds.origin + point(pt(x), pt(y));
                let end = |a: f32, b: f32| a + (b - a) * struck as f32;
                for (width, ink) in [(shape::STRIKE_LINE + shape::STRIKE_EDGE, edge), (shape::STRIKE_LINE, line)] {
                    let mut path = PathBuilder::default().with_style(stroke(width));
                    path.move_to(at(from.0, from.1));
                    path.line_to(at(end(from.0, to.0), end(from.1, to.1)));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, ink);
                    }
                }
            },
        );
        strike.absolute().inset_0()
    });
    let badge = since(Said::Yes).map(|since| {
        let size = spring::pop().sample(0.0, 1.0, 0.0, since.as_secs_f64()).0;
        badge(size, curve::SLIDE.ease(along(since, motion::TICK_AFTER, motion::TICK)), theme)
    });
    div()
        .relative()
        .flex_none()
        .size(pt(shape::DISC))
        .children(ring)
        .child(
            div()
                .size_full()
                .radius(Radius::Pill)
                .bg(color(ground))
                .flex()
                .items_center()
                .justify_center()
                .child(div().opacity((1.0 - (1.0 - motion::STRUCK) * struck) as f32).child(face)),
        )
        .children(strike)
        .children(badge)
        .into_any_element()
}

/// The green badge that says yes, this large, its tick this far drawn.
fn badge(size: f64, drawn: f64, theme: &Theme) -> impl IntoElement + use<> {
    let (ground, rim) = (theme.colors.get(Role::Success), theme.colors.get(Role::SurfacePopoverSolid));
    let plate = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            for (by, ink) in [(shape::BADGE_RIM, rim), (0.0, ground)] {
                if let Some(plate) = circle(bounds, by, PathStyle::Fill(FillOptions::default())) {
                    window.paint_path(plate, color(ink));
                }
            }
        },
    );
    div()
        .absolute()
        .right(pt(-shape::BADGE_OVER))
        .bottom(pt(-shape::BADGE_OVER))
        .size(pt(shape::BADGE))
        .scale(size.max(0.0) as f32)
        .child(plate.absolute().inset_0())
        .child(div().absolute().inset_0().flex().items_center().justify_center().child(tick_ink(
            drawn,
            shape::BADGE_TICK,
            ink_on(ground, theme),
        )))
}

/// The disc on its way from `from` to the button at `to`, `t` of the way:
/// its centre, its size and how strongly it shows. It sets off sideways and
/// rises more and more.
pub fn flown(from: Frame, to: Frame, t: f64) -> ((f32, f32), f32, f32) {
    let t = t.clamp(0.0, 1.0);
    let centre = |frame: Frame| (frame.x + frame.width / 2.0, frame.y + frame.height / 2.0);
    let (a, b) = (centre(from), centre(to));
    let mix = |a: f32, b: f32, t: f64| a + (b - a) * t as f32;
    let place = (mix(a.0, b.0, 1.0 - (1.0 - t).powf(motion::SIDEWAYS)), mix(a.1, b.1, t.powf(motion::UPWARDS)));
    (place, mix(1.0, motion::LANDS as f32, curve::MOVE.ease(t)), ((1.0 - t) * motion::FADES).min(1.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn the_symbol_waits_a_moment_then_acts_again_and_again() {
        assert_eq!(beat_at(MS(0)), (None, motion::FIRST));
        assert_eq!(beat_at(MS(200)), (None, MS(20)));
        assert_eq!(beat_at(motion::FIRST), (Some(Duration::ZERO), acts::AGAIN));
        let (since, next) = beat_at(motion::FIRST + acts::AGAIN * 3 + MS(100));
        assert!((since.unwrap().as_secs_f64() - 0.1).abs() < 1e-6, "{since:?}");
        assert!((next.as_secs_f64() - 2.5).abs() < 1e-6, "{next:?}");
    }

    #[test]
    fn the_disc_flies_to_its_button_sideways_first_and_fades_last() {
        let (disc, button) = (Frame::new(600.0, 60.0, 44.0, 44.0), Frame::new(880.0, 10.0, 28.0, 28.0));
        assert_eq!(flown(disc, button, 0.0), ((622.0, 82.0), 1.0, 1.0));
        let ((x, y), size, shown) = flown(disc, button, 0.4);
        assert!((x - 622.0) / (894.0 - 622.0) > 0.6 && (82.0 - y) / (82.0 - 24.0) < 0.3, "{x} {y}");
        assert!(size < 1.0 && shown == 1.0);
        let (place, size, shown) = flown(disc, button, 1.0);
        assert_eq!((place, shown), ((894.0, 24.0), 0.0));
        assert!((size - 0.36).abs() < 1e-4);
    }

    #[test]
    fn an_answer_is_drawn_well_before_the_panel_folds() {
        let size = spring::pop().sample(0.0, 1.0, 0.0, motion::SAID.as_secs_f64()).0;
        assert!((size - 1.0).abs() < 0.03, "{size}");
        assert!(motion::TICK_AFTER + motion::TICK < motion::SAID && motion::STRIKE < motion::SAID);
    }
}

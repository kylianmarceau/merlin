//! How far along a track is: a thin line at the foot of its player. Near it
//! the line grows and has a knob, and the time shows. It is wound by
//! pressing or dragging it, and the sound follows once it is let go.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::accesskit::Action;
use gpui::{
    AnyElement, App, Bounds, CursorStyle, DispatchPhase, ElementId, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Window,
    canvas, div, prelude::*,
};
use merlin_state::media_player::time_words;
use merlin_theme::motion::{Spring, controls::scrub as motion, controls::slider, spring};
use merlin_theme::tokens::{controls as shape, geometry};
use merlin_theme::{Role, Theme};

use crate::motion::{SpringValue, use_spring, use_wake};
use crate::press::Interaction;
use crate::ruler::capsule;
use crate::style::{Radius, Tokens, color, pt, theme};

type OnWind = Rc<dyn Fn(f64, &mut Window, &mut App)>;

/// What a page says about its track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    /// Where it is now, and how long it is, in seconds.
    pub place: f64,
    pub length: f64,
    /// Seconds it goes on in one; none while it is paused.
    pub rate: f64,
    /// It can be wound.
    pub winds: bool,
    /// What the page last said, and when: another place is news.
    pub said: (f64, f64),
}

/// Where it was asked to go, until the page says that it is there.
#[derive(Clone, Copy, Debug)]
struct Asked {
    seconds: f64,
    at: Instant,
    said: (f64, f64),
}

/// The line of one player.
#[derive(Debug)]
pub struct Scrub {
    line: SpringValue,
    /// A hand has it, since then.
    hold: Option<Instant>,
    asked: Option<Asked>,
    /// The place it shows, in seconds.
    seconds: f64,
    /// It stays grown until then, once the pointer has left.
    lingers: Option<Instant>,
}

/// What a player shows of it.
pub struct Scrubber {
    /// The line, over the foot of the player.
    pub line: AnyElement,
    /// How much of it has come, 0 to 1: the words above make room for it.
    pub shown: f32,
    /// The time, in place of the track's maker while the line is pointed at.
    pub time: Option<String>,
    /// A hand has it.
    pub held: bool,
}

debug_fields!(Scrubber { shown, time, held });

impl Default for Scrub {
    fn default() -> Self {
        let line = SpringValue::at(spring::glide(), 0.0).resting_within(motion::STILL, motion::STILL);
        Self { line, hold: None, asked: None, seconds: 0.0, lingers: None }
    }
}

impl Scrub {
    fn to(&mut self, spring: Spring, share: f64, reduce: bool) {
        if reduce {
            self.line.jump(share);
        } else {
            self.line.aim_on(spring, share);
        }
    }

    /// Where the track is now, on a line `width` long.
    fn follow(&mut self, track: &Track, width: f32, reduce: bool, now: Instant) {
        if self.hold.is_some() {
            return;
        }
        self.asked = self.asked.filter(|asked| asked.said == track.said && now.duration_since(asked.at) < motion::ANSWERS);
        self.seconds = match self.asked {
            Some(asked) => asked.seconds + track.rate * now.duration_since(asked.at).as_secs_f64(),
            None => track.place,
        };
        self.seconds = self.seconds.clamp(0.0, track.length);
        let share = self.seconds / track.length;
        let step = (share - self.line.target()).abs() * f64::from(width);
        if step < motion::CREEPS && !self.line.moving() {
            self.line.jump(share);
        } else {
            self.to(spring::glide(), share, reduce);
        }
    }

    /// A hand is at `share` of a track this long.
    fn pull(&mut self, share: f64, length: f64, reduce: bool, now: Instant) {
        let since = *self.hold.get_or_insert(now);
        let spring = if now.duration_since(since) < slider::GLIDES { spring::glide() } else { spring::keep_up() };
        self.seconds = share * length;
        self.to(spring, share, reduce);
    }

    /// It is let go, or a key moved it `by` so many seconds: the place the
    /// sound goes to.
    fn wind(&mut self, by: f64, track: &Track, reduce: bool, now: Instant) -> f64 {
        self.hold = None;
        self.seconds = (self.seconds + by).clamp(0.0, track.length);
        self.asked = Some(Asked { seconds: self.seconds, at: now, said: track.said });
        self.to(spring::glide(), self.seconds / track.length, reduce);
        self.seconds
    }

    /// How long until something it shows has changed: a second in its words,
    /// or half a point of its line.
    fn next(&self, track: &Track, width: f32, timed: bool) -> Option<Duration> {
        let left = track.length - self.seconds;
        if track.rate <= 0.0 || left <= 0.0 || self.hold.is_some() {
            return None;
        }
        let second = self.seconds.floor() + 1.0 - self.seconds;
        let half_point = track.length / f64::from(width.max(1.0)) / 2.0;
        let wait = if timed { second } else { half_point };
        Some(Duration::from_secs_f64((wait / track.rate).clamp(motion::SOONEST, motion::LATEST)))
    }
}

/// The line of a player `id`, `width` wide, for `track`; nothing when its
/// page doesn't say where it is. `seen` is false while nobody can see the
/// window, and then it stands still. `on_wind` gets the place to go to.
pub fn scrubber(
    id: impl Into<ElementId>,
    track: Option<Track>,
    seen: bool,
    on_wind: impl Fn(f64, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Option<Scrubber> {
    let (id, theme, now) = (id.into(), theme(cx), Instant::now());
    let reduce = theme.reduce_motion;
    let interaction = Interaction::of(&id, window, cx);
    let state = window.use_keyed_state((id.clone(), "scrub"), cx, |_, _| Scrub::default());
    let track = track.filter(|track| track.length > 0.0 && track.length.is_finite() && track.place.is_finite());
    let last = crate::motion::use_latest((id.clone(), "track"), track, window, cx);
    let shown = use_spring((id.clone(), "shown"), spring::appear(), f64::from(u8::from(track.is_some())), reduce, window, cx);
    let track = last.filter(|_| shown > 0.0)?;
    let frame =
        window.use_keyed_state((id.clone(), "frame"), cx, |_, _| Rc::new(Cell::new(None::<Bounds<Pixels>>))).read(cx).clone();
    let sides = shape::SCRUB_SIDES;
    let width = frame.get().map_or(0.0, |frame| f32::from(frame.size.width) - sides * 2.0);

    let focused = window.last_input_was_keyboard() && interaction.focus.is_focused(window);
    let hovered = interaction.hovered(cx);
    let (share, seconds, held, near, moving) = state.update(cx, |scrub, _| {
        scrub.follow(&track, width, reduce, now);
        let held = scrub.hold.is_some();
        if held || focused || hovered {
            scrub.lingers = Some(now + motion::LINGERS);
        }
        let near = scrub.lingers.is_some_and(|until| until > now);
        (scrub.line.tick(now).clamp(0.0, 1.0) as f32, scrub.seconds, held, near, scrub.line.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    let over = held || focused || hovered;
    let lingers = state.read(cx).lingers.filter(|until| near && !over && *until > now);
    let next = state.read(cx).next(&track, width, near).filter(|_| seen && !moving).map(|wait| now + wait);
    use_wake((id.clone(), "wake"), [lingers, next].into_iter().flatten().min(), window, cx);
    let grown = use_spring((id.clone(), "grown"), spring::hint(), f64::from(u8::from(near)), reduce, window, cx) as f32;

    let on_wind: OnWind = Rc::new(on_wind);
    let at = {
        let frame = frame.clone();
        move |x: Pixels| {
            let frame = frame.get()?;
            let wide = (f32::from(frame.size.width) - sides * 2.0).max(1.0);
            Some(f64::from(((f32::from(x - frame.left()) - sides) / wide).clamp(0.0, 1.0)))
        }
    };
    let follow = {
        let (state, at, on_wind) = (state.clone(), at.clone(), on_wind.clone());
        canvas(
            move |bounds, _, _| frame.set(Some(bounds)),
            move |_, _, window, cx| {
                if state.read(cx).hold.is_none() {
                    return;
                }
                window.set_window_cursor_style(CursorStyle::PointingHand);
                let (moving, to) = (state.clone(), at.clone());
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture
                        && event.dragging()
                        && let Some(share) = to(event.position.x)
                    {
                        moving.update(cx, |scrub, _| scrub.pull(share, track.length, reduce, Instant::now()));
                        window.refresh();
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left && state.read(cx).hold.is_some() {
                        let seconds = state.update(cx, |scrub, _| scrub.wind(0.0, &track, reduce, Instant::now()));
                        on_wind(seconds, window, cx);
                        window.refresh();
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    };
    let words = time_words(seconds, track.length);
    let step = {
        let (state, on_wind) = (state.clone(), on_wind);
        move |on: bool, window: &mut Window, cx: &mut App| {
            let by = if on { motion::STEP } else { -motion::STEP };
            let seconds = state.update(cx, |scrub, _| scrub.wind(by, &track, reduce, Instant::now()));
            on_wind(seconds, window, cx);
            window.refresh();
        }
    };
    let (on_more, on_less) = (step.clone(), step.clone());
    let pressed = state.clone();
    let strip = div()
        .id(id)
        .role(gpui::Role::Slider)
        .aria_label("Position")
        .aria_value(words.clone())
        .aria_numeric_value(seconds.round())
        .aria_numeric_value_step(motion::STEP)
        .aria_min_numeric_value(0.0)
        .aria_max_numeric_value(track.length.round())
        .aria_disabled(!track.winds)
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(pt(shape::SCRUB_REACH))
        .opacity(shown.clamp(0.0, 1.0) as f32)
        .child(follow)
        .children(drawn(share, if track.winds { grown } else { 0.0 }, grown, &theme));
    let strip = if track.winds {
        strip
            .cursor(CursorStyle::PointingHand)
            .on_a11y_action(Action::Increment, move |_, window, cx| on_more(true, window, cx))
            .on_a11y_action(Action::Decrement, move |_, window, cx| on_less(false, window, cx))
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                cx.stop_propagation();
                window.prevent_default();
                if let Some(share) = at(event.position.x) {
                    pressed.update(cx, |scrub, _| scrub.pull(share, track.length, reduce, Instant::now()));
                }
                window.refresh();
            })
            .on_key_down(move |event, window, cx| {
                let on = match event.keystroke.key.as_str() {
                    "right" | "up" => true,
                    "left" | "down" => false,
                    _ => return,
                };
                cx.stop_propagation();
                step(on, window, cx);
            })
            .track_focus(&interaction.focus)
    } else {
        strip
    };
    let line = interaction.watch_hover(strip).into_any_element();
    Some(Scrubber { line, shown: shown as f32, time: near.then_some(words), held })
}

/// The line with the track `share` of the way, and its knob.
fn drawn(share: f32, knob: f32, grown: f32, theme: &Theme) -> [AnyElement; 2] {
    let (thin, thick) = shape::SCRUB_LINE;
    let round = shape::SCRUB_KNOB;
    let middle = shape::SCRUB_FOOT + thin / 2.0;
    let tall = thin + (thick - thin) * grown.max(0.0);
    let (rail, lit) = (color(theme.colors.get(Role::FillTrack)), color(theme.colors.get(Role::Accent)));
    let line = canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let (left, width) = (bounds.left() + pt(shape::SCRUB_SIDES), bounds.size.width - pt(shape::SCRUB_SIDES * 2.0));
            let (at, half) = (bounds.bottom() - pt(middle), pt(tall / 2.0));
            for (along, ink) in [(1.0, rail), (share, lit)] {
                let end = (width * along).max(half * 2.0);
                if along > 0.0
                    && let Some(capsule) = capsule(left, left + end, at, half)
                {
                    window.paint_path(capsule, ink);
                }
            }
        },
    )
    .absolute()
    .inset_0();
    let knob = div()
        .absolute()
        .left(pt(shape::SCRUB_SIDES))
        .right(pt(shape::SCRUB_SIDES))
        .bottom(pt(middle - round / 2.0))
        .h(pt(round))
        .when(knob > 0.0, |room| {
            room.child(
                div()
                    .absolute()
                    .left(gpui::relative(share))
                    .ml(pt(-round / 2.0))
                    .size(pt(round))
                    .radius(Radius::Pill)
                    .fill(Role::FillThumb, theme)
                    .border(pt(geometry::HAIRLINE))
                    .border_color(color(theme.colors.get(Role::BorderStrong)))
                    .scale(knob),
            )
        });
    [line.into_any_element(), knob.into_any_element()]
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: f32 = 184.0;

    fn track(place: f64, said: f64) -> Track {
        Track { place, length: 2640.0, rate: 1.0, winds: true, said: (said, 0.0) }
    }

    fn settle(scrub: &mut Scrub, from: Instant) -> Instant {
        let frame = Duration::from_micros(16_667);
        (0..120).for_each(|step| _ = scrub.line.tick(from + frame * step));
        from + frame * 120
    }

    #[test]
    fn the_line_creeps_with_the_track_and_glides_when_it_is_moved() {
        let (mut scrub, now) = (Scrub::default(), Instant::now());
        scrub.follow(&track(724.0, 1.0), WIDE, false, now);
        let now = settle(&mut scrub, now);
        assert!((scrub.line.value() - 724.0 / 2640.0).abs() < 1e-3);
        scrub.follow(&track(725.0, 1.0), WIDE, false, now);
        assert!(!scrub.line.moving(), "a second of it is less than a point");
        scrub.follow(&track(1900.0, 2.0), WIDE, false, now);
        assert!(scrub.line.moving());
    }

    #[test]
    fn the_sound_follows_once_it_is_let_go_and_the_line_waits_for_the_page() {
        let (mut scrub, now) = (Scrub::default(), Instant::now());
        scrub.follow(&track(100.0, 1.0), WIDE, false, now);
        scrub.pull(0.25, 2640.0, false, now);
        scrub.pull(0.5, 2640.0, false, now + Duration::from_millis(300));
        scrub.follow(&track(101.0, 1.0), WIDE, false, now);
        assert_eq!(scrub.seconds, 1320.0, "the hand has it");
        assert_eq!(scrub.wind(0.0, &track(101.0, 1.0), false, now), 1320.0);
        // The page hasn't moved yet, and the line doesn't go back to it.
        scrub.follow(&track(102.0, 1.0), WIDE, false, now + Duration::from_millis(500));
        assert!((scrub.seconds - 1320.5).abs() < 1e-6);
        scrub.follow(&track(1321.0, 2.0), WIDE, false, now + Duration::from_millis(600));
        assert_eq!(scrub.seconds, 1321.0);
        // One that never answers has it back where it says.
        scrub.wind(10.0, &track(1321.0, 2.0), false, now);
        scrub.follow(&track(1330.0, 2.0), WIDE, false, now + motion::ANSWERS);
        assert_eq!(scrub.seconds, 1330.0);
    }

    #[test]
    fn keys_wind_it_ten_seconds_and_never_past_an_end() {
        let (mut scrub, now) = (Scrub::default(), Instant::now());
        scrub.follow(&track(4.0, 1.0), WIDE, true, now);
        assert_eq!(scrub.wind(-motion::STEP, &track(4.0, 1.0), true, now), 0.0);
        assert_eq!(scrub.wind(motion::STEP, &track(4.0, 1.0), true, now), 10.0);
        assert_eq!(scrub.wind(9000.0, &track(4.0, 1.0), true, now), 2640.0);
    }

    #[test]
    fn it_wakes_only_for_what_it_shows() {
        let (mut scrub, now) = (Scrub::default(), Instant::now());
        scrub.follow(&track(10.25, 1.0), WIDE, true, now);
        assert_eq!(scrub.next(&track(10.25, 1.0), WIDE, true), Some(Duration::from_millis(750)));
        let line = scrub.next(&track(10.25, 1.0), WIDE, false).unwrap();
        assert!(line > Duration::from_secs(7) && line < Duration::from_secs(8), "{line:?}");
        assert_eq!(scrub.next(&Track { rate: 0.0, ..track(10.25, 1.0) }, WIDE, true), None);
    }
}

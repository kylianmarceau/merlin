//! A glass pill that drops from the window's top edge, for what nothing on
//! the page may cover: that it has the whole screen, and how to quit.

use std::time::Instant;

use gpui::{AnyElement, App, ElementId, MouseButton, SharedString, Window, div, prelude::*};
use merlin_theme::chrome::{GlassRole, panel_theme};
use merlin_theme::motion::{curve, telling::dropped as motion};
use merlin_theme::tokens::{geometry, shadow::Shadow, telling as shape};
use merlin_theme::{Role, Theme};

use crate::motion::{SpringValue, use_wake};
use crate::play::{Way, rolled};
use crate::style::{Radius, Space, TextVariant, ThemeScope, Tokens, Weight, color, pt, text, text_width, theme};
use crate::surface::{Elevation, Panel, shadow_of};

/// What a pill says, and where it is on its way.
struct Drop<T> {
    what: Option<T>,
    y: SpringValue,
    since: Instant,
}

/// Drops a pill with `what` it says, which it keeps until it has gone back
/// up, `lower` than usual when something else is at the edge. `draw` gets
/// what it says and when it came.
pub fn dropping<T: Clone + 'static>(
    id: impl Into<ElementId>,
    what: Option<T>,
    lower: f32,
    draw: impl FnOnce(&T, Instant, &mut Window, &mut App) -> AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let (reduce, now) = (theme(cx).reduce_motion, Instant::now());
    let state = window.use_keyed_state(id, cx, |_, _| Drop {
        what: None::<T>,
        y: SpringValue::at(motion::drops(), motion::FROM).resting_within(motion::STILL.0, motion::STILL.1),
        since: now,
    });
    let (what, y, since, moving) = state.update(cx, |drop, _| {
        let open = what.is_some();
        if open {
            if drop.what.is_none() {
                drop.since = now;
            }
            drop.what = what;
        }
        let (spring, to) = if open { (motion::drops(), 0.0) } else { (motion::leaves(), motion::GONE) };
        if drop.what.is_some() {
            if reduce {
                drop.y.jump(to);
            } else {
                drop.y.aim_on(spring, to);
            }
        }
        let y = drop.y.tick(now);
        if !open && !drop.y.moving() {
            drop.what = None;
        }
        (drop.what.clone(), y, drop.since, drop.y.moving())
    });
    if moving {
        window.request_animation_frame();
    }
    let what = what?;
    let pill = draw(&what, since, window, cx);
    Some(
        div()
            .absolute()
            .top(pt(shape::DROPPED_TOP + lower + y as f32))
            .left(pt(Space::Md.value()))
            .right(pt(Space::Md.value()))
            .flex()
            .justify_center()
            // Its shadow reaches into the window from above the edge.
            .opacity(((y - motion::GONE) / motion::FADES).clamp(0.0, 1.0) as f32)
            .child(pill)
            .into_any_element(),
    )
}

/// The colours of what is in a pill.
pub fn inks(cx: &App) -> Theme {
    panel_theme(&theme(cx))
}

/// The pill itself, `full` of the way filled. `spoken` is all of it for
/// VoiceOver, and `after` the room at its end.
pub fn pill(
    id: impl Into<ElementId>,
    spoken: impl Into<SharedString>,
    full: f32,
    content: Vec<AnyElement>,
    after: f32,
    theme: Theme,
) -> AnyElement {
    let round = pt(shape::DROPPED / 2.0);
    // As wide as the pill, and shown only as far as it has come: its round
    // ends stay where the pill's are.
    let fill = (full > 0.0).then(|| {
        div().absolute().left_0().top_0().bottom_0().w(gpui::relative(full)).overflow_hidden().child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(gpui::relative(1.0 / full))
                .rounded(round)
                .bg(color(theme.colors.get(Role::Accent).with_alpha(shape::DROPPED_FILL))),
        )
    });
    let row = div().relative().h(pt(shape::DROPPED)).children(fill).child(
        div()
            .relative()
            .h_full()
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(shape::DROPPED_GAP))
            .pl(pt(shape::DROPPED_BEFORE))
            .pr(pt(after))
            .children(content),
    );
    div()
        .id(id)
        .role(gpui::Role::Status)
        .aria_label(spoken)
        .min_w_0()
        .occlude()
        .child(
            Panel::new()
                .glass(GlassRole::Command)
                .radius(Radius::Pill)
                .elevation(Elevation::Popover)
                .child(ThemeScope::new(theme, row)),
        )
        .into_any_element()
}

/// Words in a pill.
pub fn words(words: impl Into<SharedString>, theme: &Theme) -> AnyElement {
    text(words, TextVariant::Body, None, theme).flex_none().whitespace_nowrap().into_any_element()
}

/// Who it is about. Without room for all of it, it loses its start.
pub fn name(name: impl Into<SharedString>, theme: &Theme) -> AnyElement {
    text(name, TextVariant::Body, None, theme)
        .weight(Weight::Semibold)
        .min_w_0()
        .overflow_hidden()
        .text_ellipsis_start()
        .whitespace_nowrap()
        .into_any_element()
}

/// One of two sentences, `second` or the first, in the room the longer of
/// them takes. They roll past each other.
pub fn either(
    id: impl Into<ElementId>,
    sentences: [&'static str; 2],
    second: bool,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let wide = sentences.map(|words| text_width(&words.into(), TextVariant::Body, window)).into_iter().fold(0.0, f32::max);
    let way = if second { Way::On } else { Way::Back };
    let line = TextVariant::Body.style().line;
    let said = SharedString::from(sentences[usize::from(second)]);
    let draw = |words: &SharedString| {
        text(words.clone(), TextVariant::Body, None, theme).w_full().text_center().whitespace_nowrap().into_any_element()
    };
    div().flex_none().w(pt(wide.ceil())).child(rolled(id, said, way, line, theme, window, cx, draw)).into_any_element()
}

/// How far down a key is that goes down by itself, 0 to 1, so long after its
/// pill came.
fn pressed_by_itself(since: f64) -> f64 {
    let t = (since - motion::KEY_AFTER.as_secs_f64()) / motion::KEY_GOES.as_secs_f64();
    if !(0.0..1.0).contains(&t) {
        0.0
    } else if t < motion::KEY_DOWN {
        curve::SLIDE.ease(t / motion::KEY_DOWN)
    } else if t < motion::KEY_UP {
        1.0
    } else {
        1.0 - curve::SINE_IN_OUT.ease((t - motion::KEY_UP) / (1.0 - motion::KEY_UP))
    }
}

/// The key that ends it, by what is written on it and what it does, in a pill
/// that came at `since`. It goes down once by itself, to show what it is,
/// and can be pressed.
pub fn key(
    id: impl Into<ElementId>,
    (name, label): (&'static str, &'static str),
    since: Instant,
    on_press: impl Fn(&mut Window, &mut App) + 'static,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = id.into();
    let held = window.use_keyed_state((id.clone(), "held"), cx, |_, _| false);
    let passed = since.elapsed();
    let ends = motion::KEY_AFTER + motion::KEY_GOES;
    let shows = !theme.reduce_motion && passed < ends;
    if shows && passed >= motion::KEY_AFTER {
        window.request_animation_frame();
    }
    use_wake((id.clone(), "goes"), (shows && passed < motion::KEY_AFTER).then(|| since + motion::KEY_AFTER), window, cx);
    let down = if *held.read(cx) {
        1.0
    } else if shows {
        pressed_by_itself(passed.as_secs_f64())
    } else {
        0.0
    } as f32;
    let ink = theme.colors.get(Role::TextPrimary);
    let ((across, along), (face, side)) = (shape::DROPPED_KEY, shape::DROPPED_KEY_INK);
    let under = Shadow { opacity: 1.0, radius: 0.0, offset_y: shape::DROPPED_KEY_SINKS * (1.0 - down) };
    let (press, release) = (held.clone(), held);
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label)
        .flex_none()
        .relative()
        .top(pt(shape::DROPPED_KEY_SINKS * down))
        .ml(pt(shape::DROPPED_KEY_AWAY))
        .px(pt(across))
        .py(pt(along))
        .rounded(pt(shape::DROPPED_KEY_ROUND))
        .bg(color(ink.with_alpha(face)))
        .border(pt(geometry::HAIRLINE / 2.0))
        .border_color(color(theme.colors.get(Role::BorderDefault)))
        .shadow(shadow_of(under, ink.with_alpha(side), false))
        .shadow_outside_only()
        .child(text(name, TextVariant::Label, None, theme).weight(Weight::Semibold).whitespace_nowrap())
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            window.prevent_default();
            press.update(cx, |held, cx| {
                *held = true;
                cx.notify();
            });
        })
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
            release.update(cx, |held, cx| {
                if std::mem::take(held) {
                    cx.notify();
                }
            });
        })
        .on_click(move |_, window, cx| on_press(window, cx))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_key_goes_down_once_and_comes_back_up() {
        let after = motion::KEY_AFTER.as_secs_f64();
        let at = |share: f64| pressed_by_itself(after + share * motion::KEY_GOES.as_secs_f64());
        assert_eq!([pressed_by_itself(0.0), at(-0.1), at(0.0)], [0.0; 3]);
        assert!(at(0.1) > 0.3 && at(0.1) < 1.0);
        assert_eq!(at(0.4), 1.0);
        assert!(at(0.75) > 0.0 && at(0.75) < 1.0);
        assert!(at(0.99) < 0.05);
        assert_eq!([at(1.0), at(5.0)], [0.0; 2]);
    }
}

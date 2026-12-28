//! Signal's 70 × 17 dot display. The first 22 columns belong to the tulip.
//! The remaining columns alternate between the wordmark and the query's waveform.

use gpui::{AnyElement, App, Bounds, Entity, Focusable, Pixels, Window, canvas, div, fill, point, prelude::*, rgb, size};
use merlin_theme::motion::new_tab as motion;
use merlin_theme::space_tint::SpaceTint;
use merlin_theme::tokens::{
    font,
    new_tab::{COMPACT_WIDTH, signal as token},
    space,
};
use merlin_ui::field::TextField;
use merlin_ui::motion::use_tween;
use merlin_ui::style::{pt, theme};
use merlin_ui::tulip::{DOTS_WIDE, dotted};

use crate::address_field::OnEdit;

// One mask per row, low bit on the right, two columns between letters.
const LETTERS: [(usize, [u16; 11]); 6] = [
    (11, [1539, 1799, 1935, 2015, 1783, 1635, 1539, 1539, 1539, 1539, 1539]),
    (8, [0, 0, 0, 126, 195, 195, 255, 192, 192, 195, 126]),
    (6, [0, 0, 0, 55, 59, 48, 48, 48, 48, 48, 48]),
    (3, [6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 3]),
    (2, [3, 3, 0, 3, 3, 3, 3, 3, 3, 3, 3]),
    (8, [0, 0, 0, 222, 243, 195, 195, 195, 195, 195, 195]),
];

fn display_width(width: f32) -> f32 {
    (width * 0.92).min(token::DISPLAY_WIDTH)
}

pub(super) fn baseline(width: f32) -> f32 {
    display_width(width) * token::ROWS / token::COLUMNS + space::LG + token::HEIGHT / 2.
}

fn display(width: f32, progress: f32, (open, grown): (f32, f32), tail: Vec<char>, accent: u32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, (), window, _| {
            let unit = width / token::COLUMNS * (1. - 0.17 * progress);
            let d = pt(token::DOT_DIAMETER * unit);
            let inset = (1. - token::DOT_DIAMETER) / 2.;
            let origin =
                bounds.center() - point(pt(token::COLUMNS * unit / 2.), pt(token::ROWS * unit / 2. - token::LIFT * progress));
            let mut dot = |x: usize, y: usize, alpha: f32| {
                let at = origin + point(pt((x as f32 + inset) * unit), pt((y as f32 + inset) * unit));
                let mut ink: gpui::Hsla = rgb(accent).into();
                ink.a = alpha;
                window.paint_quad(fill(Bounds::new(at, size(d, d)), ink).corner_radii(d / 2.));
            };
            // It comes on from the foot of its stem.
            let up = grown * (token::ROWS + 2.);
            for y in 0..token::ROWS as usize {
                let on = (up - (token::ROWS - 1. - y as f32)).clamp(0., 1.);
                for x in 0..DOTS_WIDE {
                    let bright = dotted(x, y, open) * on;
                    if bright > 0.02 {
                        dot(x + 2, y, bright);
                    }
                }
            }
            if progress < 1. {
                let mut left = 22;
                for (width, rows) in LETTERS {
                    for (y, mask) in rows.into_iter().enumerate() {
                        for x in 0..width {
                            if mask & (1 << (width - 1 - x)) != 0 {
                                dot(left + x, y + 3, 1. - progress);
                            }
                        }
                    }
                    left += width + 2;
                }
            }
            if progress > 0. {
                for i in 0..48 {
                    let ch = tail.get(i);
                    let height = ch.filter(|c| !c.is_whitespace()).map_or(0, |c| 1 + (*c as usize * 7 % 13) % 6);
                    for y in 8 - height..=8 + height {
                        dot(69 - i, y, if ch.is_some() { progress } else { progress * 0.24 });
                    }
                }
            }
        },
    )
    .w(pt(width))
    .h(pt(width * token::ROWS / token::COLUMNS))
}

#[allow(clippy::too_many_arguments, reason = "the design's facts, each read once")]
pub(super) fn render(
    field: &Entity<TextField>,
    ready: bool,
    on_go: OnEdit,
    tint: SpaceTint,
    width: f32,
    still: bool,
    tulip: (f32, f32),
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let mode = theme(cx).mode;
    let accent = token::colors(mode, tint).page.caret;
    let tail = field.read(cx).text().chars().rev().take(48).collect();
    let progress = use_tween("signal-query", if ready { 1. } else { 0. }, motion::SIGNAL, motion::GLIDE, still, window, cx);
    let focus = field.focus_handle(cx);
    let size = match (width < COMPACT_WIDTH, ready) {
        (true, _) => font::size::CALLOUT,
        (_, false) => font::size::TITLE,
        (_, true) => token::SIZE,
    };
    div()
        .id("start-signal")
        .flex()
        .flex_col()
        .items_center()
        .w_full()
        .flex_none()
        .on_click(move |_, window, cx| window.focus(&focus, cx))
        .child(display(display_width(width), progress as f32, tulip, tail, accent))
        .child(
            div()
                .relative()
                .flex()
                .flex_row()
                .items_center()
                .w_full()
                .max_w(pt(token::RESULT_WIDTH))
                .h(pt(token::HEIGHT))
                .mt(pt(space::LG))
                .when(ready, |row| row.px(pt(token::INSET)))
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .overflow_hidden()
                        .text_center()
                        .text_size(pt(size))
                        .font_family(font::MONO)
                        .line_height(pt(font::line::HEADLINE))
                        .child(field.clone()),
                )
                .when(ready, |row| row.child(super::submit("→", accent, mode, on_go).absolute().right_0())),
        )
        .into_any_element()
}

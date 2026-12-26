//! Echo's six feathers pivot around the shoulder of the original Merlin mark.
//! Draw the curves in the same 24 × 30 coordinate system at any backing scale.

use gpui::{
    AnyElement, App, Bounds, Entity, Focusable, PathBuilder, Pixels, Window, canvas, div, linear_color_stop, linear_gradient,
    point, prelude::*, rgb, rgba,
};
use merlin_theme::motion::new_tab as motion;
use merlin_theme::space_tint::SpaceTint;
use merlin_theme::tokens::{
    font,
    new_tab::{echo as token, field_center},
    space,
};
use merlin_ui::field::TextField;
use merlin_ui::motion::use_tween;
use merlin_ui::press::Interaction;
use merlin_ui::style::{pt, theme};
use merlin_ui::surface::shadow_of;

use crate::address_field::OnEdit;

pub(super) fn mark_width(page_height: f32) -> f32 {
    // Even in a very short window, leave the input on its usual centerline.
    let available = (field_center(page_height) - space::SM - baseline(0.)) / 1.25;
    (page_height * 0.12).clamp(token::MARK_MIN, token::MARK_MAX).min(available)
}

pub(super) fn baseline(mark: f32) -> f32 {
    mark * 1.25 + token::MARK_GAP + token::HEIGHT / 2.
}

fn falcon(mark: f32, spread: f32, fold: f32, top: Entity<Pixels>, colors: token::Colors) -> impl IntoElement {
    canvas(
        move |bounds, _, cx| top.update(cx, |y, _| *y = bounds.top()),
        move |bounds: Bounds<Pixels>, (), window, _| {
            let unit = mark / 24. * (1. - 0.2 * fold);
            let center = bounds.center();
            let at = |x: f32, y: f32| point(center.x + pt((x - 11.) * unit), center.y + pt((y - 6.) * unit + 14. * fold));
            let inks = colors.feathers;
            for (i, ink) in inks.into_iter().enumerate().rev() {
                if spread < 0.01 {
                    break;
                }
                let (s, c) = ((i + 1) as f32 * spread).to_radians().sin_cos();
                let p = |x: f32, y: f32| {
                    let (dx, dy) = (x - 16.85, y - 8.58);
                    at(16.85 + c * dx - s * dy, 8.58 + s * dx + c * dy)
                };
                let mut wing = PathBuilder::fill();
                wing.move_to(p(0.55, 2.46));
                wing.cubic_bezier_to(p(14.6, 5.77), p(4.57, 5.86), p(11.57, 3.45));
                wing.cubic_bezier_to(p(17., 8.55), p(16.45, 7.), p(15.92, 8.95));
                wing.line_to(p(16.66, 9.85));
                wing.line_to(p(13., 10.71));
                wing.cubic_bezier_to(p(0.55, 2.46), p(8.14, 10.66), p(2.18, 6.72));
                wing.close();
                if let Ok(path) = wing.build() {
                    window.paint_path(path, rgb(ink));
                }
            }
            let mut bird = PathBuilder::fill();
            bird.move_to(at(0.55, 2.46));
            bird.cubic_bezier_to(at(14.6, 5.77), at(4.57, 5.86), at(11.57, 3.45));
            bird.cubic_bezier_to(at(16.86, 8.58), at(16.45, 7.), at(15.92, 8.95));
            bird.cubic_bezier_to(at(19.29, 8.05), at(17.52, 8.34), at(18.21, 7.89));
            bird.cubic_bezier_to(at(20.97, 8.69), at(20.16, 8.03), at(20.36, 8.49));
            bird.curve_to(at(21.36, 9.63), at(21.6, 8.93));
            bird.cubic_bezier_to(at(20.19, 9.41), at(21.16, 9.23), at(20.8, 9.12));
            bird.cubic_bezier_to(at(18.33, 11.63), at(19.2, 9.96), at(18.88, 10.34));
            bird.cubic_bezier_to(at(12.45, 16.06), at(16.92, 14.84), at(14.83, 15.48));
            bird.cubic_bezier_to(at(5., 19.54), at(9.15, 16.94), at(6.7, 17.57));
            bird.cubic_bezier_to(at(13., 10.71), at(6.33, 16.38), at(9.08, 12.92));
            bird.cubic_bezier_to(at(0.55, 2.46), at(8.14, 10.66), at(2.18, 6.72));
            bird.close();
            if let Ok(path) = bird.build() {
                window.paint_path(
                    path,
                    linear_gradient(
                        159.,
                        linear_color_stop(rgb(colors.plume[0]), 0.14),
                        linear_color_stop(rgb(colors.plume[1]), 0.96),
                    ),
                );
            }
        },
    )
    .size_full()
}

fn prompt(ink: u32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, (), window, _| {
            let p = |x, y| bounds.origin + point(pt(x), pt(y));
            let mut path = PathBuilder::stroke(pt(token::STROKE));
            if let gpui::PathStyle::Stroke(style) = &mut path.style {
                style.line_cap = gpui::LineCap::Round;
                style.line_join = gpui::LineJoin::Round;
            }
            path.move_to(p(3., 5.));
            path.line_to(p(9., 11.));
            path.line_to(p(3., 17.));
            path.move_to(p(11., 17.));
            path.line_to(p(19., 17.));
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(ink));
            }
        },
    )
    .size(pt(token::PROMPT))
    .flex_none()
}

#[allow(clippy::too_many_arguments, reason = "the editor and results share one continuous surface")]
pub(super) fn render(
    field: &Entity<TextField>,
    ready: bool,
    on_go: OnEdit,
    tint: SpaceTint,
    mark: f32,
    suggestions: Option<AnyElement>,
    still: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let mode = theme(cx).mode;
    let colors = token::colors(mode, tint);
    let id = gpui::ElementId::from("echo-falcon");
    let interaction = Interaction::of(&id, window, cx);
    let top = window.use_keyed_state("echo-top", cx, |_, _| Pixels::default());
    let track = !still && !ready;
    let angle = if ready {
        0.
    } else if track && interaction.hovered(cx) {
        let fraction = f32::from(window.mouse_position().y - *top.read(cx)) / (mark * 1.25);
        11. - 7. * f64::from(fraction.clamp(0., 1.))
    } else {
        8.
    };
    let curve = motion::GLIDE;
    let spread = use_tween("echo-spread", angle, motion::FEATHERS, curve, still, window, cx) as f32;
    let fold = use_tween("echo-fold", if ready { 1. } else { 0. }, motion::FOLD, curve, still, window, cx) as f32;
    let focus = field.focus_handle(cx);
    let bird = div()
        .id(id)
        .w(pt(mark))
        .h(pt(mark * 1.25))
        .mb(pt(token::MARK_GAP))
        .flex_none()
        .child(falcon(mark, spread, fold, top, colors))
        .when(track, |bird| bird.on_mouse_move(|_, window, _| window.request_animation_frame()))
        .on_click(move |_, window, cx| window.focus(&focus, cx));
    let focus = field.focus_handle(cx);
    let edge = if focus.is_focused(window) { colors.focused } else { colors.border };
    let bar = div()
        .id("echo-search")
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .h(pt(token::HEIGHT - 2. * token::EDGE))
        .flex_none()
        .pl(pt(token::INSET))
        .pr(pt(token::TRAILING))
        .gap(pt(token::GAP))
        .on_click(move |_, window, cx| window.focus(&focus, cx))
        .child(prompt(colors.page.caret))
        .child(
            div()
                .min_w_0()
                .flex_1()
                .overflow_hidden()
                .text_size(pt(font::size::INPUT))
                .line_height(pt(token::LINE))
                .child(field.clone()),
        )
        .when(ready, |bar| bar.child(super::submit("↵", colors.arrow, mode, on_go).bg(rgba(colors.button))));
    let surface = div()
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .rounded(pt(token::RADIUS))
        .border(pt(token::EDGE))
        .border_color(rgb(edge))
        .bg(rgb(colors.field))
        .shadow(shadow_of(token::SHADOW, colors.shadow, false))
        .child(bar)
        .children(suggestions);
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .flex_none()
        .child(interaction.watch_hover(bird))
        .child(surface)
        .into_any_element()
}

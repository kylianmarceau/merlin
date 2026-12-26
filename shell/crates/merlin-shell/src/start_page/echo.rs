//! Echo: Merlin's falcon in all the Space's colours over a field that lets
//! the page's own through.

use gpui::{AnyElement, App, Bounds, Entity, Focusable, PathBuilder, Pixels, Window, canvas, div, point, prelude::*, rgb, rgba};
use merlin_theme::motion::new_tab as motion;
use merlin_theme::tokens::{
    font,
    new_tab::{self as design, echo as token, field_center},
    space,
};
use merlin_ui::falcon::{Stance, falcon};
use merlin_ui::field::TextField;
use merlin_ui::field_light::field_light;
use merlin_ui::motion::use_tween;
use merlin_ui::press::Interaction;
use merlin_ui::quills::Quills;
use merlin_ui::style::{color, pt, theme};
use merlin_ui::surface::shadow_of;
use merlin_ui::worn::Dress;

use super::Lit;
use crate::address_field::OnEdit;

pub(super) fn mark_width(page_height: f32) -> f32 {
    // Even in a very short window, leave the input on its usual centerline.
    let available = (field_center(page_height) - space::SM - baseline(0.)) / 1.25;
    (page_height * 0.12).clamp(token::MARK_MIN, token::MARK_MAX).min(available)
}

pub(super) fn baseline(mark: f32) -> f32 {
    mark * 1.25 + token::MARK_GAP + token::HEIGHT / 2.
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
    dress: &Dress,
    quills: &mut Quills,
    lit: Lit,
    mark: f32,
    suggestions: Option<AnyElement>,
    still: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let mode = theme(cx).mode;
    let colors = token::colors(mode, dress.tint);
    let id = gpui::ElementId::from("echo-falcon");
    let interaction = Interaction::of(&id, window, cx);
    let top = window.use_keyed_state("echo-top", cx, |_, _| Pixels::default());
    let track = !still && !ready;
    // The bird looks at the pointer, so it is drawn again as the pointer
    // moves. A mouse event has no current view to ask a frame of.
    let page = window.current_view();
    let spread = if ready {
        0.
    } else if track && interaction.hovered(cx) {
        let fraction = f32::from(window.mouse_position().y - *top.read(cx)) / (mark * 1.25);
        11. - 7. * f64::from(fraction.clamp(0., 1.))
    } else {
        8.
    };
    let pose = quills.step(&dress.ramp, spread, still, std::time::Instant::now());
    if pose.moving {
        window.request_animation_frame();
    }
    let inks = design::falcon(mode, pose.feathers, pose.body);
    let fold = use_tween("echo-fold", if ready { 1. } else { 0. }, motion::FOLD, motion::GLIDE, still, window, cx) as f32;
    let focus = field.focus_handle(cx);
    let bird = div()
        .id(id)
        .relative()
        .w(pt(mark))
        .h(pt(mark * 1.25))
        .mb(pt(token::MARK_GAP))
        .flex_none()
        .child(
            canvas(move |bounds: Bounds<Pixels>, _, cx| top.update(cx, |y, _| *y = bounds.top()), |_, _, _, _| {})
                .absolute()
                .size_full(),
        )
        .child(falcon(mark, Stance { turns: pose.turns, fold, down: design::FALCON_RISE * pose.rise }, inks))
        .when(track, |bird| bird.on_mouse_move(move |_, _, cx| cx.notify(page)))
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
        .border_color(color(edge))
        .bg(color(colors.field))
        .shadow(shadow_of(token::SHADOW, colors.shadow, false))
        // The page's colours show through it, but not its own shadow.
        .shadow_outside_only()
        .child(bar)
        .children(suggestions)
        .children(lit.light.map(|light| field_light(light, dress.ramp, mode, token::RADIUS)));
    let surface = lit.arriving(div().relative().w_full().flex_none().child(surface));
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

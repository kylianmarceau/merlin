//! Echo: Merlin's tulip in all the Space's colours, coming out of a field
//! that lets the page's own through.

use gpui::{AnyElement, App, Bounds, Entity, Focusable, PathBuilder, Pixels, Window, canvas, div, point, prelude::*, rgb, rgba};
use merlin_theme::Mode;
use merlin_theme::tokens::{
    font,
    new_tab::{echo as token, tulip},
};
use merlin_ui::bloom::Pose;
use merlin_ui::field::TextField;
use merlin_ui::field_light::field_light;
use merlin_ui::painted_tulip::{Canvas, Flower};
use merlin_ui::press::Interaction;
use merlin_ui::style::{color, pt, theme};
use merlin_ui::surface::shadow_of;
use merlin_ui::worn::Dress;

use super::Lit;
use crate::address_field::OnEdit;

const MARK: &str = "echo-tulip";

/// The field's middle, from the top of the page's column: the flower is over it.
pub(super) const BASELINE: f32 = token::HEIGHT / 2.;

/// The flower on a page `height` tall, as it stands this frame.
fn flower(height: f32, pose: &Pose, dress: &Dress, lit: Lit, mode: Mode) -> Flower {
    let mark = (height * 0.12).clamp(token::MARK_MIN, token::MARK_MAX);
    let tall = mark * token::MARK_SIZE;
    let shown = (tall * (1. - token::MARK_TUCK) + token::MARK_ROOM).round();
    // The light under it is the one round the field, where it starts.
    let glow = lit.light.map_or(0., |light| light.at(0.).clamp(0., 1.));
    Flower {
        tall,
        width: mark.round() * 2.,
        height: shown,
        foot: shown + tall * (token::MARK_TUCK + token::MARK_SINK * pose.sunk),
        open: pose.open,
        below: pose.below,
        lean: pose.lean,
        paints: std::array::from_fn(|i| tulip::paint(mode, i, pose.hues[i])),
        lamp: tulip::lamp(dress.ramp[0]),
        lit: glow * tulip::lit(mode),
        cast: tulip::cast(mode, dress.ramp[0]),
    }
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
    (tulip, pose): (&mut Canvas, &Pose),
    lit: Lit,
    height: f32,
    suggestions: Option<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let mode = theme(cx).mode;
    let colors = token::colors(mode, dress.tint);
    let flower = flower(height, pose, dress, lit, mode);
    let focus = field.focus_handle(cx);
    // It opens to the pointer and leans that way, so the page is drawn again
    // as the pointer moves. A mouse event has no current view to ask a frame of.
    let page = window.current_view();
    let place = place(window, cx);
    let (press, tall) = ((flower.width / 2. * token::MARK_PRESS).round(), flower.height - token::MARK_ROOM);
    let mark = div()
        .id(MARK)
        .relative()
        .flex_none()
        .w(pt(press))
        .h(pt(tall))
        .on_mouse_move(move |_, _, cx| cx.notify(page))
        .on_click(move |_, window, cx| window.focus(&focus, cx))
        .child(
            canvas(move |bounds: Bounds<Pixels>, _, cx| place.update(cx, |place, _| *place = Some(bounds)), |_, _, _, _| {})
                .absolute()
                .size_full(),
        )
        .child(tulip.flower(flower, cx).absolute().bottom_0().left(pt((press - flower.width) / 2.)));
    let mark = Interaction::of(&MARK.into(), window, cx).watch_hover(mark);
    // The field's edge cuts it off: it comes out from behind.
    let mark = div().absolute().bottom(gpui::relative(1.)).left_0().right_0().flex().justify_center().child(mark);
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
    // The flower comes up with the field it is behind.
    lit.arriving(div().relative().w_full().flex_none().child(surface).child(mark)).into_any_element()
}

/// Where the flower was last drawn.
fn place(window: &mut Window, cx: &mut App) -> Entity<Option<Bounds<Pixels>>> {
    window.use_keyed_state("echo-place", cx, |_, _| None)
}

/// Where the pointer is across the flower, -1 to 1, while it is over it.
pub(super) fn pointer(window: &mut Window, cx: &mut App) -> Option<f32> {
    let hovered = Interaction::of(&MARK.into(), window, cx).hovered(cx);
    let bounds = place(window, cx).read(cx).filter(|bounds| hovered && bounds.size.width > Pixels::ZERO)?;
    Some((window.mouse_position().x - bounds.center().x) / (bounds.size.width / 2.))
}

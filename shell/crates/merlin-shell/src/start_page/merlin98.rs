//! A beveled search dialog on a desktop in the Space's colour. All edits, suggestions and
//! navigation still go through the start page's native field.

use std::{borrow::Cow, rc::Rc};

use gpui::{
    AnyElement, App, Div, Entity, Focusable, FontWeight, Global, Role, Stateful, Window, div, linear_color_stop, linear_gradient,
    prelude::*,
};
use merlin_protocol::SuggestionKind;
use merlin_theme::{
    Rgba,
    space_tint::SpaceTint,
    tokens::{font, geometry, merlin98::*, space},
};
use merlin_ui::artwork::{picture, picture_element};
use merlin_ui::dismiss;
use merlin_ui::field::{FieldEvent, TextField};
use merlin_ui::press::Interaction;
use merlin_ui::style::{color, pt, theme};

use crate::address_field::OnEdit;

struct Fonts;
impl Global for Fonts {}

fn load_fonts(cx: &mut App) {
    if !cx.has_global::<Fonts>() {
        let regular = include_bytes!("art/merlin98/PixelatedMSSansSerif-Regular.ttf");
        let bold = include_bytes!("art/merlin98/PixelatedMSSansSerif-Bold.ttf");
        if let Err(error) = cx.text_system().add_fonts(vec![Cow::Borrowed(regular.as_slice()), Cow::Borrowed(bold.as_slice())]) {
            log::error!("Merlin 98 typeface failed to load: {error:#}");
        }
        cx.set_global(Fonts);
    }
}

// Alternating two-point ledges highlight the top and left of a raised
// surface. Reversing them sinks the text field into the dialog.
pub(super) fn bevel([outer, shadow, inner, edge]: [Rgba; 4], face: Rgba) -> Div {
    let layer = |start, end, ink| div().absolute().left(pt(start)).top(pt(start)).right(pt(end)).bottom(pt(end)).bg(color(ink));
    div()
        .absolute()
        .inset_0()
        .bg(color(outer))
        .child(layer(space::HAIR, 0., shadow))
        .child(layer(space::HAIR, space::HAIR, inner))
        .child(layer(space::XS, space::HAIR, edge))
        .child(layer(space::XS, space::XS, face))
}

fn button(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    paint: Colors,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let interaction = Interaction::of(&id.into(), window, cx);
    let pressed = interaction.pressed(cx);
    let button = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .aria_disabled(!enabled)
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(bevel(paint.button(pressed), paint.face))
        .when(enabled, |b| b.cursor_pointer())
        .when(pressed, |b| b.pt(pt(space::XS)).pl(pt(space::XS)));
    interaction.wire(button, enabled)
}

fn icon(name: &'static str, bytes: &'static [u8], width: f32, height: f32, tint: Option<Rgba>, cx: &mut App) -> Div {
    div()
        .flex_none()
        .w(pt(width))
        .h(pt(height))
        .children(picture(name, bytes, tint, cx).map(|image| picture_element(image).size_full()))
}

// The three 16-pixel glyphs from the prototype, rendered at 2× their
// full-size point dimensions. Repeated results share the decoded picture.
#[derive(gpui::IntoElement)]
struct SuggestionIcon {
    kind: SuggestionKind,
    compact: bool,
}

impl RenderOnce for SuggestionIcon {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (name, bytes): (_, &[u8]) = match self.kind {
            SuggestionKind::Search => ("merlin98-search", include_bytes!("art/merlin98/suggest-search.png")),
            SuggestionKind::Url => ("merlin98-site", include_bytes!("art/merlin98/suggest-site.png")),
            SuggestionKind::Tab => ("merlin98-tab", include_bytes!("art/merlin98/suggest-tab.png")),
        };
        let side = if self.compact { GLYPH } else { space::XL };
        icon(name, bytes, side, side, None, cx)
    }
}

pub(super) fn suggestion_icon(kind: SuggestionKind, compact: bool) -> AnyElement {
    SuggestionIcon { kind, compact }.into_any_element()
}

// 23 frames from the prototype's pixel globe. Clip the strip to the
// current longitude so an edit doesn't require decoding a new picture.
fn globe(step: usize, scale: f32, cx: &mut App) -> Div {
    const FRAMES: usize = 23;
    let (w, h) = (GLOBE.0 * scale, GLOBE.1 * scale);
    div().relative().flex_none().overflow_hidden().w(pt(w)).h(pt(h)).child(
        icon("merlin98-globe", include_bytes!("art/merlin98/globe.png"), w * FRAMES as f32, h, None, cx)
            .absolute()
            .left(pt(-((step % FRAMES) as f32) * w))
            .top_0(),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Open,
    Help,
    Shortcut,
}

fn title_bar(
    field: &Entity<TextField>,
    state: &Entity<Mode>,
    paint: Colors,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let focus = field.focus_handle(cx);
    let help = state.clone();
    let help_open = *state.read(cx) == Mode::Help;
    let help_button = button("merlin98-help", "Help", true, paint, window, cx)
        .aria_expanded(help_open)
        .w(pt(BUTTON_WIDTH))
        .h(pt(BUTTON_HEIGHT))
        .child(icon("merlin98-help", include_bytes!("art/merlin98/help.png"), GLYPH, GLYPH, Some(paint.ink), cx))
        .when(help_open, |button| {
            let outside = state.clone();
            button.on_mouse_down_out(move |_, _, cx| outside.write(cx, Mode::Open))
        })
        .on_click(move |_, window, cx| {
            help.write(cx, if help_open { Mode::Open } else { Mode::Help });
            window.focus(&focus, cx);
        });
    let focus = field.focus_handle(cx);
    let close = state.clone();
    let input = field.clone();
    let close_button = button("merlin98-close", "Close search", true, paint, window, cx)
        .w(pt(BUTTON_WIDTH))
        .h(pt(BUTTON_HEIGHT))
        .ml(pt(space::XS))
        .child(icon("merlin98-close", include_bytes!("art/merlin98/close.png"), GLYPH, GLYPH, Some(paint.ink), cx))
        .on_click(move |_, window, cx| {
            input.update(cx, |input, cx| {
                input.reset(window, cx);
                cx.emit(FieldEvent::Changed);
            });
            close.write(cx, Mode::Shortcut);
            window.focus(&focus, cx);
        });
    let focus = field.focus_handle(cx);
    div()
        .flex()
        .items_center()
        .h(pt(HEADER))
        .flex_none()
        .pl(pt(FRAME))
        .pr(pt(space::XS))
        .bg(linear_gradient(90., linear_color_stop(color(paint.title_start), 0.), linear_color_stop(color(paint.title_end), 1.)))
        .child(
            div()
                .id("merlin98-caption")
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .flex()
                .items_center()
                .gap(pt(space::SM))
                .child(icon("merlin98-falcon", include_bytes!("art/merlin98/falcon.png"), LOGO.0, LOGO.1, None, cx))
                .child(
                    div()
                        .text_color(color(WHITE))
                        .font_weight(FontWeight(font::weight::BOLD))
                        .whitespace_nowrap()
                        .child("Merlin 98"),
                )
                .on_click(move |_, window, cx| window.focus(&focus, cx)),
        )
        .child(help_button)
        .child(close_button)
}

#[allow(clippy::too_many_arguments, reason = "the dialog and its suggestions share one native field")]
pub(super) fn render(
    field: &Entity<TextField>,
    ready: bool,
    on_go: OnEdit,
    tint: SpaceTint,
    width: f32,
    suggestions: Option<AnyElement>,
    still: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    load_fonts(cx);
    let appearance = theme(cx).mode;
    let paint = colors(appearance, tint);
    let state = window.use_keyed_state("merlin98-dialog", cx, |_, _| Mode::Open);
    let mode = *state.read(cx);
    let focus = field.focus_handle(cx);
    let layout = layout(width);
    let small = layout.globe_scale == 0.;
    let wide = layout.globe_scale == 1.;
    let panel = div()
        .relative()
        .flex_none()
        .w(pt(width))
        .flex()
        .flex_col()
        .font_family(FONT)
        .text_size(pt(TYPE))
        .line_height(pt(font::line::HEADLINE));

    if mode == Mode::Shortcut {
        // Keep the native field focused so typing, pasting and composing
        // text reopen the dialog without losing the first character.
        if field.read(cx).text().is_empty() {
            return panel
                .h(pt(layout.height))
                .items_center()
                .justify_center()
                .child(div().absolute().size(pt(geometry::HAIRLINE)).overflow_hidden().opacity(0.).child(field.clone()))
                .child(
                    div()
                        .id("merlin98-shortcut")
                        .role(Role::Button)
                        .aria_label("Open Merlin 98")
                        .cursor_pointer()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(pt(SHORTCUT_GAP))
                        .text_color(color(WHITE))
                        .child(globe(0, 1., cx))
                        .child("Merlin 98")
                        .on_click(move |_, window, cx| {
                            state.write(cx, Mode::Open);
                            window.focus(&focus, cx);
                        }),
                )
                .into_any_element();
        }
        state.write(cx, Mode::Open);
    }

    let step = if still { 0 } else { field.read(cx).text().chars().count() };
    let input = div()
        .id("merlin98-well")
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .h(pt(ENTRY))
        .relative()
        .flex()
        .items_center()
        .px(pt(if small { space::SM } else { space::MD }))
        .text_size(pt(layout.font_size))
        .child(bevel(paint.inset(), paint.field))
        .child(div().w_full().overflow_hidden().child(field.clone()))
        .on_click(move |_, window, cx| window.focus(&focus, cx));

    let go = button("start-go", "Go", ready, paint, window, cx)
        .size_full()
        .gap(pt(if wide { space::SM } else { space::XS }))
        .when(!small, |b| {
            let arrow = if ready {
                ("merlin98-go", include_bytes!("art/merlin98/go.png").as_slice())
            } else {
                ("merlin98-disabled", include_bytes!("art/merlin98/disabled.png").as_slice())
            };
            let tint = (!ready && appearance.is_dark()).then_some(paint.ink);
            b.child(icon(arrow.0, arrow.1, if wide { ARROW.0 } else { GLYPH }, ARROW.1, tint, cx))
        })
        .text_color(color(if ready { paint.ink } else { paint.disabled }))
        .child("Go")
        .when(ready, |b| b.on_click(move |_, window, cx| on_go(window, cx)));

    let focus = field.focus_handle(cx);
    // Let only the frame grow. The title bar and search field stay at
    // their idle positions even when Chromium changes the result count.
    let row = div()
        .flex()
        .items_center()
        .flex_none()
        .h(pt(layout.height - HEADER - 2. * FRAME))
        .gap(pt(layout.gap))
        .px(pt(layout.padding))
        .pb(pt(BOTTOM))
        .when(!small, |row| {
            row.child(
                globe(step, layout.globe_scale, cx).id("merlin98-globe").on_click(move |_, window, cx| window.focus(&focus, cx)),
            )
        })
        .child(input)
        .child(
            div()
                .flex_none()
                .w(pt(layout.go_width))
                .h(pt(ENTRY))
                .relative()
                .child(div().absolute().inset(pt(-space::HAIR)).bg(color(paint.outline)))
                .child(go),
        );

    panel
        .p(pt(FRAME))
        .child(bevel(paint.frame(), paint.face))
        .child(title_bar(field, &state, paint, window, cx))
        .child(row)
        .when_some(suggestions, |panel, results| {
            let bottom = if wide { space::LG + geometry::HAIRLINE } else { space::MD };
            panel.child(div().flex_none().mt(pt(-space::SM)).px(pt(layout.padding)).pb(pt(bottom)).child(results))
        })
        .when(mode == Mode::Help, |panel| {
            let dismiss = state.clone();
            dismiss::register("merlin98-tip", true, Rc::new(move |_, _, cx| dismiss.write(cx, Mode::Open)), window, cx);
            panel.capture_key_down(move |_, _, cx| state.write(cx, Mode::Open)).child(
                div()
                    .occlude()
                    .absolute()
                    .top(pt(FRAME + HEADER))
                    .left(pt(space::MD))
                    .right(pt(space::MD))
                    .p(pt(space::SM))
                    .border(pt(space::HAIR))
                    .border_color(color(paint.outline))
                    .bg(color(paint.tip))
                    .text_color(color(paint.ink))
                    .text_size(pt(layout.font_size))
                    .line_height(pt(if small { font::line::TITLE } else { font::line::HEADLINE }))
                    .child("Enter opens a search or web address. Esc clears the field."),
            )
        })
        .into_any_element()
}

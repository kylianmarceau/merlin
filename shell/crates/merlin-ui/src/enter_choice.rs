//! What Return does to a row that is already open as a tab, and what
//! Command-Return does: each with its key, the one the keys held now would do
//! lit. The second is a button of its own. Which does which is the person's
//! choice.

use gpui::{AnyElement, App, ClickEvent, FontWeight, SharedString, Window, accesskit::Role as AxRole, div, prelude::*};
use merlin_theme::tokens::{font, space};
use merlin_theme::{Rgba, Theme};

use crate::motion::use_eased;
use crate::style::{Radius, TextVariant, Tokens, color, pt, text};

/// How much of the row's ink the lit choice and its key are filled with.
const LIT: f32 = 0.16;
const KEY: f32 = 0.18;
/// How the choice the keys wouldn't make shows.
const OTHER: f32 = 0.7;

/// How the two choices are drawn.
#[derive(Clone, Copy, Debug)]
pub struct ChoiceLook {
    /// The row's.
    pub ink: Rgba,
    /// Only what the keys held now would do, where both don't fit.
    pub narrow: bool,
    /// With square corners.
    pub square: bool,
    /// Return opens the page again, and Command-Return goes to its tab.
    pub opens: bool,
}

impl ChoiceLook {
    pub const fn new(ink: Rgba) -> Self {
        Self { ink, narrow: false, square: false, opens: false }
    }
    pub const fn narrow(self, narrow: bool) -> Self {
        Self { narrow, ..self }
    }
    pub const fn square(self, square: bool) -> Self {
        Self { square, ..self }
    }
    pub const fn opens(self, opens: bool) -> Self {
        Self { opens, ..self }
    }
}

/// The two choices of a highlighted row.
pub fn enter_choice(
    id: impl Into<SharedString>,
    look: ChoiceLook,
    other: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id: SharedString = id.into();
    let ChoiceLook { ink, narrow, square, opens } = look;
    let (switch, again) = (("Switch to tab", "Switch to its tab"), ("Open again", "Open again in a new tab"));
    let ((first, _), (second, spoken)) = if opens { (again, switch) } else { (switch, again) };
    let command = window.modifiers().platform;
    let lit = use_eased(gpui::ElementId::Name(format!("{id}-command").into()), command, theme.reduce_motion, window, cx) as f32;
    let choice = |label: &'static str, keys: &'static str, lit: f32| {
        div()
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(space::XS + space::HAIR))
            .pl(pt(space::SM))
            .pr(pt(space::XS))
            .py(pt(space::XS))
            .when(!square, |choice| choice.radius(Radius::Sm))
            .bg(color(ink.with_alpha(LIT * lit)))
            .opacity(OTHER + (1.0 - OTHER) * lit)
            .child(
                text(label, TextVariant::Label, None, theme)
                    .text_color(color(ink))
                    .font_weight(FontWeight(font::weight::REGULAR)),
            )
            .child(
                div().px(pt(space::XS)).when(!square, |key| key.radius(Radius::Xs)).bg(color(ink.with_alpha(KEY))).child(
                    text(keys, TextVariant::Caption, None, theme)
                        .text_color(color(ink))
                        .font_weight(FontWeight(font::weight::SEMIBOLD)),
                ),
            )
    };
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::HAIR))
        .when(!narrow || !command, |row| row.child(choice(first, "↩", if narrow { 1.0 } else { 1.0 - lit })))
        .when(!narrow || command, |row| {
            row.child(
                choice(second, "⌘↩", if narrow { 1.0 } else { lit })
                    .id(gpui::ElementId::Name(format!("{id}-again").into()))
                    .role(AxRole::Button)
                    .aria_label(spoken)
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        other(event, window, cx);
                    }),
            )
        })
        .into_any_element()
}

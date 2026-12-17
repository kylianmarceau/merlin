//! Setup's controls (`onboarding/SetupParts.tsx`, `SetupMarks.tsx`), after
//! Ardia's onboarding: pill buttons, frosted answer cards, round radios and
//! checks, drawn in setup's own ink. One size for every pill, one card for
//! every answer, so the column reads as one piece.
//!
//! Adapted from Ardia's onboarding Buttons.tsx, OptionCard.tsx,
//! ChoiceCard.tsx and Parts.tsx.
//! Copyright 2026 Mantra Patel. Licensed under Apache-2.0 (see NOTICE).

use std::rc::Rc;

use gpui::{AnyElement, App, Div, ElementId, FontWeight, SharedString, Window, div, prelude::*};
use merlin_theme::Rgba;
use merlin_theme::motion::{press_scale, spring};
use merlin_theme::tokens::setup_ink::SetupInk;
use merlin_theme::tokens::{font, geometry, opacity, radius, setup_layout as l, space};
use merlin_ui::icon::{IconWeight, icon_ink};
use merlin_ui::motion::use_spring;
use merlin_ui::press::Interaction;
use merlin_ui::style::{TextVariant, Tokens, color, pt, theme};

/// What a press does.
/// A segment's choice.
pub type OnChoose = Rc<dyn Fn(&'static str, &mut App)>;

pub type OnPress = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn on_press(f: impl Fn(&mut Window, &mut App) + 'static) -> OnPress {
    Rc::new(f)
}

/// Text in a type style and an ink.
pub fn ink_text(content: impl Into<SharedString>, variant: TextVariant, ink: Rgba) -> Div {
    div().type_style(variant).text_color(color(ink)).child(content.into())
}

/// How a pressable reads to VoiceOver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Button,
    Link,
    /// A radio, chosen or not.
    Radio(bool),
    /// A checkbox, on or off.
    Check(bool),
}

/// A control's state while it draws.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub hovered: bool,
    pub focused: bool,
}

/// A pressable control (`Press`): it shrinks a little while held, fades when
/// disabled, and stays at full strength when `locked` (settled, so it takes
/// no press).
#[allow(clippy::too_many_arguments)]
pub fn press(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: Kind,
    disabled: bool,
    locked: bool,
    depth: f64,
    stretch: bool,
    action: Option<OnPress>,
    window: &mut Window,
    cx: &mut App,
    body: impl FnOnce(Look, &mut Window, &mut App) -> Div,
) -> AnyElement {
    let id: ElementId = id.into();
    let reduce = theme(cx).reduce_motion;
    let interaction = Interaction::of(&id, window, cx);
    let off = disabled || locked;
    let held = interaction.pressed(cx) && !off;
    let scale = use_spring((id.clone(), "scale"), spring::press(), if held { depth } else { 1.0 }, reduce, window, cx);
    let look = Look { hovered: interaction.hovered(cx) && !off, focused: interaction.focus.is_focused(window) };
    let inner = body(look, window, cx).scale(scale as f32);
    let role = match kind {
        Kind::Button => gpui::Role::Button,
        Kind::Link => gpui::Role::Link,
        Kind::Radio(_) => gpui::Role::RadioButton,
        Kind::Check(_) => gpui::Role::CheckBox,
    };
    let mut element = div().id(id).role(role).aria_label(label.into()).aria_disabled(off);
    element = match kind {
        Kind::Radio(on) => element.aria_selected(on),
        Kind::Check(on) => {
            element.aria_toggled(if on { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
        }
        _ => element,
    };
    let element = element
        .when(stretch, |d| d.flex_1().min_w_0())
        .when(disabled, |d| d.opacity(opacity::DISABLED))
        .when(!off, |d| d.cursor_pointer())
        .child(inner);
    let element = interaction.wire(element, !off);
    match (action, off) {
        (Some(action), false) => element.on_click(move |_, window, cx| action(window, cx)).into_any_element(),
        _ => element.into_any_element(),
    }
}

fn pill(ink_fill: Rgba, pad: f32) -> Div {
    div()
        .h(pt(l::BUTTON))
        .px(pt(pad))
        .rounded(pt(l::BUTTON / 2.0))
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(pt(space::XS + space::HAIR))
        .bg(color(ink_fill))
}

fn focus_ring(d: Div, focused: bool, otherwise: Option<(Rgba, f32)>, cx: &App) -> Div {
    let ring = theme(cx).colors.get(merlin_theme::Role::FocusRing);
    match (focused, otherwise) {
        (true, _) => d.border(pt(geometry::FOCUS_RING)).border_color(color(ring)),
        (false, Some((edge, width))) => d.border(pt(width)).border_color(color(edge)),
        (false, None) => d,
    }
}

fn id_for(kind: &str, label: &str) -> ElementId {
    ElementId::Name(format!("setup-{kind}-{label}").into())
}

/// The dark pill for a question's main action.
pub fn primary(
    label: impl Into<SharedString>,
    disabled: bool,
    ink: &SetupInk,
    action: OnPress,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let label: SharedString = label.into();
    let ink = *ink;
    let words = label.clone();
    press(
        id_for("primary", &label),
        label,
        Kind::Button,
        disabled,
        false,
        press_scale::CONTROL,
        false,
        Some(action),
        window,
        cx,
        move |look, _, cx| {
            focus_ring(pill(if look.hovered { ink.primary_hover } else { ink.primary }, l::BUTTON_PAD), look.focused, None, cx)
                .child(
                    ink_text(words, TextVariant::CalloutStrong, ink.primary_text).font_weight(FontWeight(font::weight::SEMIBOLD)),
                )
        },
    )
}

/// An outlined pill for a second action that still matters.
#[allow(clippy::too_many_arguments)]
pub fn secondary(
    label: impl Into<SharedString>,
    symbol: Option<&'static str>,
    disabled: bool,
    ink: &SetupInk,
    action: OnPress,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let label: SharedString = label.into();
    let ink = *ink;
    let words = label.clone();
    press(
        id_for("secondary", &label),
        label,
        Kind::Button,
        disabled,
        false,
        press_scale::CONTROL,
        false,
        Some(action),
        window,
        cx,
        move |look, window, cx| {
            let body = focus_ring(
                pill(if look.hovered { ink.tile_lit } else { ink.tile }, l::BUTTON_PAD - space::XS),
                look.focused,
                Some((ink.tile_border, geometry::HAIRLINE)),
                cx,
            );
            body.when_some(symbol, |d, symbol| {
                d.child(icon_ink(symbol, ink.outline_text, geometry::ICON_SMALL, IconWeight::Semibold, window, cx))
            })
            .child(ink_text(words, TextVariant::CalloutStrong, ink.title))
        },
    )
}

/// No outline until the pointer comes: Skip, and other ways out.
pub fn quiet(
    label: impl Into<SharedString>,
    disabled: bool,
    ink: &SetupInk,
    action: OnPress,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let label: SharedString = label.into();
    let ink = *ink;
    let words = label.clone();
    press(
        id_for("quiet", &label),
        label,
        Kind::Button,
        disabled,
        false,
        press_scale::CONTROL,
        false,
        Some(action),
        window,
        cx,
        move |look, _, cx| {
            let body = div()
                .h(pt(l::BUTTON))
                .px(pt(l::QUIET_PAD))
                .rounded(pt(l::BUTTON / 2.0))
                .flex()
                .items_center()
                .justify_center()
                .when(look.hovered, |d| d.bg(color(ink.tile)));
            focus_ring(body, look.focused, None, cx).child(ink_text(
                words,
                TextVariant::CalloutStrong,
                if look.hovered { ink.title } else { ink.subtitle },
            ))
        },
    )
}

/// A round icon button, such as Back.
#[allow(clippy::too_many_arguments)]
pub fn circle(
    label: impl Into<SharedString>,
    symbol: &'static str,
    disabled: bool,
    ink: &SetupInk,
    action: OnPress,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let label: SharedString = label.into();
    let ink = *ink;
    press(
        id_for("circle", &label),
        label,
        Kind::Button,
        disabled,
        false,
        press_scale::ICON,
        false,
        Some(action),
        window,
        cx,
        move |look, window, cx| {
            let body = div()
                .size(pt(l::BUTTON))
                .rounded(pt(l::BUTTON / 2.0))
                .flex()
                .items_center()
                .justify_center()
                .bg(color(if look.hovered { ink.tile_lit } else { ink.tile }));
            focus_ring(body, look.focused, Some((ink.tile_border, geometry::HAIRLINE)), cx).child(icon_ink(
                symbol,
                ink.outline_text,
                geometry::ICON_SMALL,
                IconWeight::Semibold,
                window,
                cx,
            ))
        },
    )
}

/// A quiet text action, such as "Use a setup code".
#[allow(clippy::too_many_arguments)]
pub fn text_button(
    label: impl Into<SharedString>,
    symbol: Option<&'static str>,
    disabled: bool,
    ink: &SetupInk,
    action: OnPress,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let label: SharedString = label.into();
    let ink = *ink;
    let words = label.clone();
    press(
        id_for("link", &label),
        label,
        Kind::Link,
        disabled,
        false,
        press_scale::CONTROL,
        false,
        Some(action),
        window,
        cx,
        move |look, window, cx| {
            let tone = if look.hovered { ink.title } else { ink.row_subtitle };
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(space::XS + space::HAIR))
                .min_h(pt(geometry::CONTROL_LARGE))
                .when_some(symbol, |d, symbol| {
                    d.child(icon_ink(symbol, tone, geometry::ICON_SMALL, IconWeight::Semibold, window, cx))
                })
                .child(ink_text(words, TextVariant::Label, tone).when(look.hovered, |d| d.underline()))
        },
    )
}

/// A small heading over a group of answers.
pub fn group_label(words: &str, ink: &SetupInk) -> Div {
    ink_text(SharedString::from(words.to_owned()), TextVariant::Label, ink.label).font_weight(FontWeight(font::weight::SEMIBOLD))
}

/// A frosted answer edged in light: brighter when chosen, a focus ring for the keyboard.
pub fn choice_card(selected: bool, look: Look, ink: &SetupInk, cx: &App) -> Div {
    let edge = if look.focused {
        theme(cx).colors.get(merlin_theme::Role::FocusRing)
    } else if selected {
        ink.tile_border_selected
    } else {
        ink.tile_border
    };
    div()
        .relative()
        .rounded(pt(radius::CARD))
        .bg(color(if selected {
            ink.chosen
        } else if look.hovered {
            ink.tile_lit
        } else {
            ink.tile
        }))
        .border(pt(if look.focused { geometry::FOCUS_RING } else { geometry::HAIRLINE }))
        .border_color(color(edge))
}

/// A radio as macOS draws it: an empty ring, or filled with a light dot.
pub fn radio(on: bool, ink: &SetupInk) -> Div {
    div()
        .flex_none()
        .size(pt(l::RADIO))
        .rounded(pt(l::RADIO / 2.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(color(if on { ink.radio_on } else { ink.radio_fill }))
        .when(!on, |d| d.border(pt(geometry::HAIRLINE * 1.5)).border_color(color(ink.radio_border)))
        .when(on, |d| d.child(div().size(pt(l::RADIO_DOT)).rounded(pt(l::RADIO_DOT / 2.0)).bg(color(ink.primary_text))))
}

/// A round check: an empty ring, or filled with a tick.
pub fn check_ring(on: bool, small: bool, ink: &SetupInk, window: &mut Window, cx: &mut App) -> Div {
    let side = if small { geometry::ICON_MEDIUM } else { l::CHECK };
    div()
        .flex_none()
        .size(pt(side))
        .rounded(pt(side / 2.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(color(if on { ink.radio_on } else { ink.radio_fill }))
        .when(!on, |d| d.border(pt(geometry::HAIRLINE * 1.5)).border_color(color(ink.radio_border)))
        .when(on, |d| d.child(icon_ink("checkmark", ink.primary_text, geometry::ROUND_GLYPH, IconWeight::Bold, window, cx)))
}

fn lines(title: SharedString, detail: Option<(SharedString, Rgba, bool)>, ink: &SetupInk) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(pt(space::HAIR))
        .child(ink_text(title, TextVariant::CalloutStrong, ink.title))
        .when_some(detail, |d, (words, tone, strong)| {
            d.child(
                ink_text(words, TextVariant::Label, tone)
                    .font_weight(FontWeight(if strong { font::weight::MEDIUM } else { font::weight::REGULAR }))
                    .line_clamp(2),
            )
        })
}

/// One of a question's answers.
pub fn option_card(
    title: &str,
    detail: Option<&str>,
    selected: bool,
    ink: &SetupInk,
    action: OnPress,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let label = merlin_state::setup::answer_label(title, detail);
    let ink = *ink;
    let (title, detail) = (SharedString::from(title.to_owned()), detail.map(|d| SharedString::from(d.to_owned())));
    press(
        id_for("option", &label),
        label,
        Kind::Radio(selected),
        false,
        false,
        press_scale::CONTROL,
        false,
        Some(action),
        window,
        cx,
        move |look, _, cx| {
            choice_card(selected, look, &ink, cx)
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(space::MD))
                .min_h(pt(if detail.is_some() { l::OPTION } else { l::TILE }))
                .py(pt(space::SM + space::HAIR))
                .px(pt(space::LG))
                .child(radio(selected, &ink))
                .child(lines(title, detail.map(|d| (d, ink.row_subtitle, false)), &ink))
        },
    )
}

/// How an outcome line reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Success,
    Danger,
    Quiet,
}

/// An answer that is on or off, with an optional icon tile. `status`
/// replaces the detail, coloured for the outcome.
#[allow(clippy::too_many_arguments)]
pub fn check_card(
    title: &str,
    detail: Option<&str>,
    symbol: Option<&'static str>,
    value: bool,
    disabled: bool,
    locked: bool,
    status: Option<(String, Tone)>,
    ink: &SetupInk,
    action: OnPress,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ink = *ink;
    let line = status.as_ref().map(|(text, tone)| {
        let shade = match tone {
            Tone::Success => ink.success,
            Tone::Danger => ink.danger,
            Tone::Quiet => ink.row_subtitle,
        };
        (SharedString::from(text.clone()), shade, *tone != Tone::Quiet)
    });
    let line = line.or_else(|| detail.map(|d| (SharedString::from(d.to_owned()), ink.row_subtitle, false)));
    let title_words = SharedString::from(title.to_owned());
    press(
        id_for("check", title),
        title.to_owned(),
        Kind::Check(value),
        disabled,
        locked,
        press_scale::CONTROL,
        false,
        Some(action),
        window,
        cx,
        move |look, window, cx| {
            let tall = line.is_some();
            choice_card(value, look, &ink, cx)
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(space::MD))
                .min_h(pt(if tall { l::OPTION } else { l::TILE }))
                .py(pt(space::SM + space::HAIR))
                .px(pt(space::MD + space::HAIR))
                .when_some(symbol, |d, symbol| {
                    d.child(
                        div()
                            .flex_none()
                            .size(pt(geometry::TILE))
                            .rounded(pt(radius::CONTROL))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(color(ink.icon_container))
                            .child(icon_ink(symbol, ink.glyph, geometry::ICON_SMALL, IconWeight::Semibold, window, cx)),
                    )
                })
                .child(lines(title_words, line, &ink))
                .child(check_ring(value, false, &ink, window, cx))
        },
    )
}

/// A row with a label and segmented choices, as Ardia's "Peek a link with".
#[allow(clippy::too_many_arguments)]
pub fn segment_row(
    title: &str,
    value: &str,
    options: &[(&'static str, &'static str)],
    ink: &SetupInk,
    choose: OnChoose,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ink = *ink;
    let segments = options.iter().map(|(id, label)| {
        let (id, on) = (*id, *id == value);
        let choose = choose.clone();
        press(
            id_for(&format!("segment-{title}"), id),
            *label,
            Kind::Radio(on),
            false,
            false,
            press_scale::CONTROL,
            false,
            Some(on_press(move |_, cx| choose(id, cx))),
            window,
            cx,
            move |look, _, _| {
                div()
                    .min_w(pt(geometry::CONTROL_LARGE))
                    .h(pt(geometry::CONTROL))
                    .px(pt(space::SM + space::HAIR))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(pt(radius::CONTROL))
                    .when(on, |d| d.bg(color(ink.card)))
                    .when(!on && look.hovered, |d| d.bg(color(ink.outlined_hover)))
                    .child(
                        ink_text(*label, TextVariant::Label, if on { ink.title } else { ink.subtitle })
                            .font_weight(FontWeight(if on { font::weight::SEMIBOLD } else { font::weight::MEDIUM })),
                    )
            },
        )
    });
    let group = div()
        .id(ElementId::Name(format!("setup-segments-{title}").into()))
        .role(gpui::Role::RadioGroup)
        .aria_label(SharedString::from(title.to_owned()))
        .flex()
        .flex_row()
        .gap(pt(space::HAIR))
        .p(pt(space::HAIR))
        .rounded(pt(radius::CONTROL + space::HAIR))
        .bg(color(ink.button))
        .children(segments);
    choice_card(false, Look { hovered: false, focused: false }, &ink, cx)
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::SM))
        .min_h(pt(l::TILE))
        .py(pt(space::XS + space::HAIR))
        .pl(pt(space::LG))
        .pr(pt(space::SM))
        .child(ink_text(SharedString::from(title.to_owned()), TextVariant::CalloutStrong, ink.title).flex_1())
        .child(group)
        .into_any_element()
}

/// A calm note in the column: a privacy block, or a hint about what happens next.
pub fn notice(
    symbol: &'static str,
    title: &str,
    body: Option<&str>,
    actions: Vec<AnyElement>,
    ink: &SetupInk,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    div()
        .rounded(pt(radius::CARD))
        .bg(color(ink.notice))
        .border(pt(geometry::HAIRLINE))
        .border_color(color(ink.notice_border))
        .p(pt(space::LG))
        .flex()
        .flex_col()
        .gap(pt(space::MD))
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(pt(space::MD))
                .child(icon_ink(symbol, ink.glyph, geometry::ICON_LARGE, IconWeight::Semibold, window, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(pt(space::XS))
                        .child(
                            ink_text(SharedString::from(title.to_owned()), TextVariant::CalloutStrong, ink.title)
                                .font_weight(FontWeight(font::weight::SEMIBOLD)),
                        )
                        .when_some(body, |d, body| {
                            d.child(
                                ink_text(SharedString::from(body.to_owned()), TextVariant::Label, ink.row_subtitle)
                                    .font_weight(FontWeight(font::weight::REGULAR))
                                    .line_height(pt(font::line::CALLOUT)),
                            )
                        }),
                ),
        )
        .when(!actions.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(pt(space::SM))
                    .pl(pt(geometry::ICON_LARGE + space::MD))
                    .children(actions),
            )
        })
        .into_any_element()
}

// Local product marks keep the catalog available offline and avoid
// requests to third parties during setup.
macro_rules! marks {
    ($($id:literal),* $(,)?) => {
        const MARKS: &[(&str, &[u8])] = &[
            $(($id, include_bytes!(concat!("../../../../apps/browser/src/components/onboarding/marks/", $id, ".png")))),*
        ];
    };
}

marks!(
    "arc",
    "bing",
    "brave",
    "calendar",
    "chrome",
    "dia",
    "docs",
    "drive",
    "duckduckgo",
    "ecosia",
    "edge",
    "figma",
    "firefox",
    "github",
    "gmail",
    "google",
    "helium",
    "kagi",
    "linear",
    "notion",
    "outlook",
    "safari",
    "slack",
    "spotify",
    "startpage",
    "youtube",
    "zen",
);

/// A product's mark, or a sparkle for one without.
pub fn mark(id: &str, size: f32, ink: &SetupInk, window: &mut Window, cx: &mut App) -> AnyElement {
    let found =
        MARKS.iter().find(|(name, _)| *name == id).and_then(|(name, bytes)| merlin_ui::artwork::picture(name, bytes, None, cx));
    match found {
        Some(image) => div()
            .flex_none()
            .size(pt(size))
            .rounded(pt(if id == "github" { size / 2.0 } else { size / 5.0 }))
            .overflow_hidden()
            .child(merlin_ui::artwork::picture_element(image).size(pt(size)))
            .into_any_element(),
        None => div()
            .flex_none()
            .size(pt(size))
            .flex()
            .items_center()
            .justify_center()
            .child(icon_ink("sparkles", ink.glyph, geometry::ICON, IconWeight::Medium, window, cx))
            .into_any_element(),
    }
}

/// A browser, search engine or site to pick, with its mark.
#[allow(clippy::too_many_arguments)]
pub fn catalog_tile(
    id: &str,
    label: &str,
    selected: bool,
    multiple: bool,
    ink: &SetupInk,
    action: OnPress,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ink = *ink;
    let (mark_id, words) = (id.to_owned(), SharedString::from(label.to_owned()));
    let kind = if multiple { Kind::Check(selected) } else { Kind::Radio(selected) };
    press(
        id_for("tile", id),
        label.to_owned(),
        kind,
        false,
        false,
        press_scale::TILE,
        true,
        Some(action),
        window,
        cx,
        move |look, window, cx| {
            choice_card(selected, look, &ink, cx)
                .min_h(pt(l::TILE))
                .flex()
                .flex_row()
                .items_center()
                .pl(pt(space::MD))
                .pr(pt(space::SM + space::HAIR))
                .gap(pt(space::SM + space::HAIR))
                .child(mark(&mark_id, l::TILE_ICON, &ink, window, cx))
                .child(ink_text(words, TextVariant::CalloutStrong, ink.title).flex_1().min_w_0().truncate())
                .when(selected, |d| d.child(check_ring(true, true, &ink, window, cx)))
        },
    )
}

/// Tiles two to a row with even gaps; an odd last tile keeps its column's width.
pub fn tile_grid(label: Option<&str>, tiles: Vec<AnyElement>) -> AnyElement {
    let mut rows: Vec<Vec<AnyElement>> = Vec::new();
    for (index, tile) in tiles.into_iter().enumerate() {
        if index % 2 == 0 {
            rows.push(vec![tile]);
        } else if let Some(row) = rows.last_mut() {
            row.push(tile);
        }
    }
    let group = div().flex().flex_col().gap(pt(l::OPTION_GAP)).children(rows.into_iter().map(|mut row| {
        if row.len() == 1 {
            row.push(div().flex_1().into_any_element());
        }
        div().flex().flex_row().gap(pt(l::OPTION_GAP)).children(row)
    }));
    match label {
        Some(label) => group
            .id(ElementId::Name(format!("setup-grid-{label}").into()))
            .role(gpui::Role::RadioGroup)
            .aria_label(SharedString::from(label.to_owned()))
            .into_any_element(),
        None => group.into_any_element(),
    }
}

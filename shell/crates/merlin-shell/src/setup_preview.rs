//! Setup's preview stage (`onboarding/SetupPreview.tsx`): a small Merlin
//! window drawn on an 860 × 600 canvas and scaled to the stage, shaped as
//! setup has it so far, or the CLI in a terminal window of its own.
//!
//! React plays a short scene for each choice in this window
//! (`previews/Scenes.tsx`); here the window shows the choice at rest.
//!
//! Adapted from Ardia's onboarding previews (MockWindow.tsx, director.ts,
//! WindowState.tsx, Kit.tsx, Floating.tsx, StylePreview and scenes/).
//! Copyright 2026 Mantra Patel. Licensed under Apache-2.0 (see NOTICE).

use gpui::{AnyElement, App, Div, FontWeight, SharedString, Window, div, prelude::*};
use merlin_protocol::vocabulary::{AppearanceAccent, AppearanceMode};
use merlin_state::workspace_theme::WorkspaceTheme;
use merlin_theme::palette::{accent_swatch, palette, theme_preview};
use merlin_theme::tokens::setup_ink::SetupInk;
use merlin_theme::tokens::{TRAFFIC_LIGHT_COLORS, font, radius, setup_geometry as g, setup_layout as l, setup_mock as m, space};
use merlin_theme::{Mode, Rgba, Role};
use merlin_ui::style::{TextVariant, color, pt};

use crate::setup_parts::{ink_text, mark};

/// The window the preview draws.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub top: bool,
    pub address_in_sidebar: bool,
    pub dark: bool,
    pub site_color: bool,
    pub frame: f32,
    pub accent: AppearanceAccent,
    pub theme: Option<WorkspaceTheme>,
    pub favorites: Vec<String>,
}

/// The preview's spoken summary.
pub fn summary(shape: &Shape, mode: AppearanceMode) -> String {
    format!(
        "Preview of your Merlin setup, {}, {}, {} appearance",
        if shape.top { "tabs on top" } else { "tabs in the sidebar" },
        if shape.address_in_sidebar { "address in the sidebar" } else { "address in the toolbar" },
        mode.as_str()
    )
}

const ROWS: [(&str, Rgba); 6] = [
    ("Field notes", merlin_theme::tokens::setup_mock_ink::tabs::NOTES),
    ("Mail", merlin_theme::tokens::setup_mock_ink::tabs::MAIL),
    ("Trail map", merlin_theme::tokens::setup_mock_ink::tabs::MAPS),
    ("Docs", merlin_theme::tokens::setup_mock_ink::tabs::DOCS),
    ("Music", merlin_theme::tokens::setup_mock_ink::tabs::MUSIC),
    ("Cooking", merlin_theme::tokens::setup_mock_ink::tabs::COOKING),
];

fn at(d: Div, s: f32, x: f32, y: f32, w: f32, h: f32) -> Div {
    d.absolute().left(pt(x * s)).top(pt(y * s)).w(pt(w * s)).h(pt(h * s))
}

/// A tab: its favicon and a bar for its title.
#[allow(clippy::too_many_arguments)]
fn tab(s: f32, x: f32, y: f32, w: f32, h: f32, tint: Rgba, line: Rgba, fill: Option<Rgba>) -> Div {
    at(div(), s, x, y, w, h)
        .rounded(pt(radius::TAB * s))
        .when_some(fill, |d, fill| d.bg(color(fill)))
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(m::row::GAP * s))
        .px(pt(m::row::INSET * s))
        .child(div().flex_none().size(pt(m::row::FAVICON * s)).rounded(pt(m::sketch::MARK_RADIUS * s)).bg(color(tint)))
        .child(
            div()
                .h(pt(m::sketch::LINE * s))
                .w(pt((w * 0.45).min(m::sketch::TITLE_MAX) * s))
                .rounded(pt(m::sketch::LINE_RADIUS * s))
                .bg(color(line)),
        )
}

/// The still window for a shape, `width` wide.
pub fn mock_window(shape: &Shape, width: f32, ink: &SetupInk, window: &mut Window, cx: &mut App) -> AnyElement {
    let mode = if shape.dark { Mode::Dark } else { Mode::Light };
    let colors = palette(mode, shape.accent);
    let (mut shell, bar, card) = theme_preview(mode, shape.accent);
    if let Some(first) = shape.theme.as_ref().and_then(|t| t.stops.first()).and_then(|hex| Rgba::parse_opaque_hex(hex)) {
        shell = first;
    }
    let (_, accent) = accent_swatch(mode, shape.accent);
    let s = width / m::canvas::WIDTH;
    let height = m::canvas::HEIGHT;
    let line = colors.get(Role::TextTertiary).with_alpha(0.55);
    let strong = colors.get(Role::TextSecondary).with_alpha(0.7);
    let frame = shape.frame.clamp(0.0, 12.0);
    let mut canvas = div()
        .relative()
        .w(pt(width))
        .h(pt(height * s))
        .rounded(pt(m::WINDOW_RADIUS * s))
        .overflow_hidden()
        .bg(color(shell))
        .border(pt(m::sketch::EDGE))
        .border_color(color(if shape.dark {
            merlin_theme::tokens::setup_mock_ink::window_edge::DARK
        } else {
            merlin_theme::tokens::setup_mock_ink::window_edge::LIGHT
        }))
        .shadow(merlin_ui::surface::shadow_of(
            merlin_theme::tokens::shadow::Shadow {
                opacity: if shape.dark { m::shadow_window::DARK } else { m::shadow_window::LIGHT },
                radius: m::shadow_window::RADIUS,
                offset_y: m::shadow_window::OFFSET_Y,
            },
            ink.lift,
            false,
        ));
    let lights_y = if shape.top {
        m::lights::STRIP
    } else if shape.address_in_sidebar {
        m::lights::FIELD
    } else {
        m::lights::TOOLBAR
    };
    for (index, light) in TRAFFIC_LIGHT_COLORS.iter().enumerate() {
        let x = m::lights::X + index as f32 * m::lights::PITCH - m::lights::SIZE / 2.0;
        canvas = canvas.child(
            at(div(), s, x, lights_y - m::lights::SIZE / 2.0, m::lights::SIZE, m::lights::SIZE)
                .rounded(pt(m::lights::SIZE * s / 2.0))
                .bg(color(*light)),
        );
    }
    let page_left = if shape.top { frame } else { m::SIDEBAR };
    let page_top = if shape.top { m::STRIP } else { frame };
    let (page_w, page_h) = (m::canvas::WIDTH - page_left - frame, height - page_top - frame);
    if shape.top {
        for (index, (_, tint)) in ROWS.iter().take(3).enumerate() {
            let x = m::chip::X + index as f32 * (m::chip::W + m::chip::GAP);
            canvas = canvas.child(tab(s, x, m::chip::TOP, m::chip::W, m::chip::H, *tint, line, (index == 0).then_some(card)));
        }
    } else {
        let mut rows_top = if shape.address_in_sidebar { m::row::TOP_WITH_FIELD } else { m::row::TOP };
        if shape.address_in_sidebar {
            canvas = canvas.child(
                at(div(), s, m::field::X, m::field::Y, m::field::W, m::field::H)
                    .rounded(pt(radius::FIELD * s))
                    .bg(color(bar))
                    .flex()
                    .items_center()
                    .px(pt(m::field_crumb::X * s))
                    .child(
                        div()
                            .h(pt(m::sketch::LINE * s))
                            .w(pt(m::sketch::HEADING * s))
                            .rounded(pt(m::sketch::LINE_RADIUS * s))
                            .bg(color(strong)),
                    ),
            );
        }
        if !shape.favorites.is_empty() {
            let columns = m::pins::COLUMNS as usize;
            let tile_w = (m::row::W - m::pins::GAP * (m::pins::COLUMNS - 1.0)) / m::pins::COLUMNS;
            let shown: Vec<&String> = shape.favorites.iter().take(columns * 2).collect();
            for (index, id) in shown.iter().enumerate() {
                let (col, row) = ((index % columns) as f32, (index / columns) as f32);
                let x = m::row::X + col * (tile_w + m::pins::GAP);
                let y = rows_top + row * (m::pins::TILE_H + m::pins::GAP);
                canvas = canvas.child(
                    at(div(), s, x, y, tile_w, m::pins::TILE_H)
                        .rounded(pt(radius::TILE * s))
                        .bg(color(bar))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(mark(id, m::pins::ICON * s, ink, window, cx)),
                );
            }
            let used = shown.len().div_ceil(columns) as f32;
            rows_top += used * (m::pins::TILE_H + m::pins::GAP) + m::pins::RULE;
        }
        for (index, (_, tint)) in ROWS.iter().enumerate() {
            let y = rows_top + index as f32 * m::row::PITCH;
            if y + m::row::H > height - 12.0 {
                break;
            }
            canvas = canvas.child(tab(s, m::row::X, y, m::row::W, m::row::H, *tint, line, (index == 0).then_some(card)));
        }
    }
    // The page card, with the toolbar on it when the address is there.
    let toolbar = !shape.address_in_sidebar || shape.top;
    let band = if shape.site_color { accent.with_alpha(0.22) } else { colors.get(Role::FillControl) };
    let toolbar_fill = if shape.site_color { band } else { card };
    let mut page = at(div(), s, page_left, page_top, page_w, page_h)
        .rounded(pt(if frame > 0.0 { m::CARD_RADIUS * s } else { 0.0 }))
        .overflow_hidden()
        .bg(color(card))
        .flex()
        .flex_col();
    if toolbar {
        page = page.child(
            div()
                .flex_none()
                .h(pt(m::TOOLBAR * s))
                .bg(color(toolbar_fill))
                .flex()
                .flex_row()
                .items_center()
                .px(pt(space::LG * s))
                .gap(pt(space::MD * s))
                .children((0..3).map(|_| {
                    div().size(pt(m::glyph::NAV * s)).rounded(pt(m::sketch::MARK_RADIUS * s)).bg(color(strong.with_alpha(0.35)))
                }))
                .child(
                    div()
                        .flex_1()
                        .h(pt(m::CRUMB_H * s))
                        .rounded(pt(radius::FIELD * s))
                        .bg(color(colors.get(Role::FillControl)))
                        .flex()
                        .items_center()
                        .px(pt(space::SM * s))
                        .child(
                            div()
                                .h(pt(m::sketch::LINE * s))
                                .w(pt(m::sketch::ADDRESS * s))
                                .rounded(pt(m::sketch::LINE_RADIUS * s))
                                .bg(color(strong)),
                        ),
                ),
        );
    }
    let column = (page_w * m::page::COLUMN_SHARE).min(m::page::COLUMN);
    page = page.child(div().flex_none().h(pt(m::page::BAND * s)).bg(color(band))).child(
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .pt(pt(space::XL * s))
            .gap(pt(space::SM * s))
            .child(
                div()
                    .w(pt(column * 0.55 * s))
                    .h(pt(m::page::TITLE_SIZE * 0.6 * s))
                    .rounded(pt(m::sketch::MARK_RADIUS * s))
                    .bg(color(strong)),
            )
            .children((0..6).map(|i| {
                let share = [1.0, 0.94, 0.98, 0.7, 0.96, 0.82][i];
                div()
                    .w(pt(column * share * s))
                    .h(pt(m::page::BODY_SIZE * 0.5 * s))
                    .rounded(pt(m::sketch::LINE_RADIUS * s))
                    .bg(color(line))
            })),
    );
    canvas.child(page).into_any_element()
}

/// The CLI, in a terminal window of its own.
pub fn terminal(installed: bool, width: f32, ink: &SetupInk) -> AnyElement {
    let line = |prompt: bool, words: &'static str, dim: bool| {
        div()
            .flex()
            .flex_row()
            .text_size(pt(font::size::LABEL))
            .line_height(pt(font::line::LABEL))
            .font_family(font::MONO)
            .when(prompt, |d| d.child(div().text_color(color(ink.terminal_prompt)).child("~ % ")))
            .child(div().text_color(color(if dim { ink.terminal_dim } else { ink.terminal_text })).child(words))
    };
    div()
        .w(pt(width * l::TERMINAL))
        .rounded(pt(radius::WINDOW))
        .overflow_hidden()
        .bg(color(ink.terminal))
        .border(pt(m::sketch::EDGE))
        .border_color(color(ink.terminal_border))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(space::SM))
                .px(pt(space::MD))
                .h(pt(space::XXL))
                .children(
                    TRAFFIC_LIGHT_COLORS.iter().map(|c| div().size(pt(g::STEP_DOT * 2.0)).rounded(pt(g::STEP_DOT)).bg(color(*c))),
                )
                .child(
                    ink_text("zsh", TextVariant::Caption, ink.terminal_dim).flex_1().flex().justify_center().mr(pt(space::HUGE)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(pt(space::XS))
                .px(pt(space::LG))
                .pb(pt(space::LG))
                .pt(pt(space::XS))
                .child(line(true, "merlin open github.com", false))
                .child(line(true, "merlin tabs", false))
                .child(line(false, "1  Field notes — fieldnotes.blog", true))
                .child(line(false, "2  Trail map — maps.example", true))
                .child(line(true, if installed { "which merlin" } else { "merlin --help" }, false))
                .child(line(
                    false,
                    if installed { "~/.local/bin/merlin" } else { "Install the CLI to use these commands." },
                    true,
                ))
                .child(line(true, "▍", false).font_weight(FontWeight(font::weight::REGULAR))),
        )
        .into_any_element()
}

/// The preview's spoken label for the CLI.
pub const CLI_SUMMARY: &str = "Preview of the Merlin command line";

/// The stage's words for VoiceOver, around its picture.
pub fn stage(label: String, picture: AnyElement, width: f32, height: f32) -> AnyElement {
    div()
        .id("setup-preview")
        .role(gpui::Role::Image)
        .aria_label(SharedString::from(label))
        .w(pt(width))
        .h(pt(height))
        .flex()
        .items_center()
        .justify_center()
        .child(picture)
        .into_any_element()
}

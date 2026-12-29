//! Feedback (`Feedback.tsx`, `LoadingBar.tsx`, `Shake.tsx`): notices,
//! empty states, progress, badges, the equaliser, the area light, the
//! address field's loading bar and the shake of refused input.

use std::f32::consts::{FRAC_PI_2, TAU};

use gpui::{
    AnyElement, App, Bounds, ElementId, Hsla, PathBuilder, Pixels, Role as AxRole, SharedString, Window, canvas, div, fill,
    linear_color_stop, linear_gradient, point, prelude::*, px, relative,
};
use merlin_theme::chrome::address_loading_tint;
use merlin_theme::motion::{Curve, FLASH_OPACITY, duration};
use merlin_theme::tokens::{geometry, space};
use merlin_theme::{Role, Theme};

use crate::icon::{IconSize, IconWeight, icon};
use crate::motion::{area_light_at, equaliser_at, shake_at, use_loading_bar, use_since, use_tween};
use crate::style::{Radius, Space, TextVariant, Tokens, color, pt, text, theme};

/// What a notice is about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoticeTone {
    #[default]
    Info,
    Warning,
    Error,
}

/// An inline message in a panel: information or a failure to explain.
pub fn notice(
    id: impl Into<ElementId>,
    tone: NoticeTone,
    message: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let theme = theme(cx);
    let (fill, ink, symbol) = match tone {
        NoticeTone::Error => (Role::DangerSoft, Role::TextDanger, "exclamationmark.triangle"),
        NoticeTone::Warning => (Role::WarningSoft, Role::TextWarning, "exclamationmark.triangle"),
        NoticeTone::Info => (Role::InfoSoft, Role::AccentSoftText, "info.circle"),
    };
    let message: SharedString = message.into();
    div()
        .id(id)
        .role(AxRole::Status)
        .aria_label(message.clone())
        .flex()
        .flex_row()
        .items_start()
        .gap_t(Space::Sm)
        .pad(Space::Md)
        .radius(Radius::Field)
        .fill(fill, &theme)
        .child(icon(symbol, ink, IconSize::Small, IconWeight::Medium, &theme, window, cx))
        .child(div().flex_1().child(text(message, TextVariant::Body, Some(ink), &theme)))
}

/// What an empty list says, with an optional next step.
pub fn empty_state(
    symbol: impl Into<SharedString>,
    title: impl Into<SharedString>,
    detail: Option<SharedString>,
    action: Option<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let theme = theme(cx);
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_t(Space::Sm)
        .pad_y(Space::Xxl)
        .pad_x(Space::Xl)
        .child(icon(symbol, Role::IconSecondary, IconSize::Large, IconWeight::Regular, &theme, window, cx))
        .child(text(title, TextVariant::CalloutStrong, None, &theme).text_center())
        .children(detail.map(|detail| text(detail, TextVariant::Body, Some(Role::TextSecondary), &theme).text_center()))
        .children(action)
}

/// An icon on a soft rounded tile, for list leaders and empty states.
pub fn icon_tile(
    symbol: impl Into<SharedString>,
    tone: Role,
    fill: Role,
    large: bool,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let theme = theme(cx);
    let side = if large { geometry::TILE + space::MD } else { geometry::TILE };
    div()
        .size(pt(side))
        .flex_none()
        .radius(if large { Radius::Card } else { Radius::Control })
        .flex()
        .items_center()
        .justify_center()
        .fill(fill, &theme)
        .child(icon(symbol, tone, if large { IconSize::Large } else { IconSize::Small }, IconWeight::Medium, &theme, window, cx))
}

/// Download or loading progress; indeterminate when `value` (0 to 1) is
/// `None`.
pub fn progress_track(id: impl Into<ElementId>, value: Option<f64>, thin: bool, muted: bool, theme: &Theme) -> impl IntoElement {
    let height = pt(if thin { geometry::PROGRESS - geometry::HAIRLINE } else { geometry::PROGRESS });
    let share = (value.map_or(30.0, |v| v * 100.0)).max(3.0) / 100.0;
    div()
        .id(id)
        .role(AxRole::ProgressIndicator)
        .when_some(value, |track, v| track.aria_numeric_value(v * 100.0))
        .h(height)
        .rounded_full()
        .fill(Role::ProgressTrack, theme)
        .overflow_hidden()
        .child(
            div()
                .h(height)
                .w(relative(share.min(1.0) as f32))
                .rounded_full()
                .fill(if muted { Role::TextTertiary } else { Role::ProgressFill }, theme),
        )
}

/// A badge's colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeTone {
    #[default]
    Accent,
    Neutral,
    Danger,
}

/// A small count or status on a control.
pub fn badge(label: impl Into<SharedString>, tone: BadgeTone, theme: &Theme) -> impl IntoElement {
    let fill = match tone {
        BadgeTone::Accent => Role::Accent,
        BadgeTone::Danger => Role::Danger,
        BadgeTone::Neutral => Role::FillBadge,
    };
    let ink = if tone == BadgeTone::Neutral { Role::TextSecondary } else { Role::TextOnAccent };
    let side = pt(geometry::KEYCAP - space::XS);
    div()
        .min_w(side)
        .h(side)
        .pad_x(Space::Xs)
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .fill(fill, theme)
        .child(text(label, TextVariant::Micro, Some(ink), theme))
}

/// Progress as a ring `side` across, filling clockwise from the top; it
/// circles while `value` is `None` (the total isn't known yet).
#[derive(IntoElement)]
pub struct ProgressRing {
    id: ElementId,
    value: Option<f64>,
    side: f32,
    muted: bool,
    tone: Option<Role>,
    track: bool,
}

debug_fields!(ProgressRing { id, value, side, muted });

impl ProgressRing {
    pub fn new(id: impl Into<ElementId>, value: Option<f64>, side: f32) -> Self {
        Self { id: id.into(), value, side, muted: false, tone: None, track: true }
    }
    pub fn muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }
    /// Only the ring, over a track drawn already.
    pub fn bare(mut self) -> Self {
        self.track = false;
        self
    }
}

/// A circle's arc from `start` turning `sweep` radians clockwise, as a
/// polyline fine enough to read as a curve.
pub(crate) fn arc(centre: gpui::Point<Pixels>, radius: f32, start: f32, sweep: f32) -> Vec<gpui::Point<Pixels>> {
    let steps = ((sweep.abs() / TAU) * 64.0).ceil().max(2.0) as usize;
    (0..=steps)
        .map(|i| {
            let a = start + sweep * i as f32 / steps as f32;
            point(centre.x + px(radius * a.cos()), centre.y + px(radius * a.sin()))
        })
        .collect()
}

impl RenderOnce for ProgressRing {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let reduce = theme.reduce_motion;
        // It flows from one report of it to the next.
        let known = self
            .value
            .map(|v| use_tween((self.id.clone(), "flow"), v.clamp(0.0, 1.0), duration::FLOW, Curve::Linear, reduce, window, cx));
        // Circles once a second while the total is unknown.
        let turn = if known.is_none() && !reduce {
            let since = use_since((self.id.clone(), "turn"), (), false, window, cx).unwrap_or_default();
            window.request_animation_frame();
            (since.as_secs_f32() % 1.0) * TAU
        } else {
            0.0
        };
        let share = known.map_or(0.28, |v| v.max(0.02)) as f32;
        let ink = color(theme.colors.get(self.tone.unwrap_or(if self.muted { Role::TextTertiary } else { Role::ProgressFill })));
        let track = self.track.then(|| color(theme.colors.get(Role::ProgressTrack)));
        let stroke = geometry::RING_STROKE;
        let side = self.side;
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let centre = bounds.center();
                let radius = side / 2.0 - stroke / 2.0;
                if let Some(track) = track {
                    let mut ring = PathBuilder::stroke(pt(stroke));
                    ring.add_polygon(&arc(centre, radius, 0.0, TAU), true);
                    if let Ok(path) = ring.build() {
                        window.paint_path(path, track);
                    }
                }
                let mut fill = PathBuilder::stroke(pt(stroke));
                fill.add_polygon(&arc(centre, radius, -FRAC_PI_2 + turn, TAU * share), false);
                if let Ok(path) = fill.build() {
                    window.paint_path(path, ink);
                }
            },
        )
        .size(pt(side))
        .flex_none()
    }
}

/// The system's small or large busy indicator, drawn as a circling ring.
pub fn spinner(id: impl Into<ElementId>, small: bool) -> impl IntoElement {
    let mut ring = ProgressRing::new(id, None, if small { geometry::ICON } else { geometry::ICON * 2.0 });
    ring.tone = Some(Role::TextSecondary);
    ring.track = false;
    ring
}

/// A playing tab's sound: three bars rising and falling out of step.
pub fn equaliser(id: impl Into<ElementId>, playing: bool, tone: Role, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let theme = theme(cx);
    let moving = playing && !theme.reduce_motion;
    let since = use_since(id, moving, false, window, cx);
    if moving {
        window.request_animation_frame();
    }
    let bars = equaliser_at(if moving { since } else { None });
    let side = geometry::ICON_SMALL;
    div()
        .size(pt(side))
        .flex_none()
        .flex()
        .flex_row()
        .items_end()
        .justify_center()
        .gap(pt(geometry::EQUALISER_GAP))
        .children(bars.map(|bar| div().w(pt(geometry::EQUALISER_BAR)).h(pt(side * bar as f32)).rounded_full().fill(tone, &theme)))
}

/// Filled ellipses from the edge in, each adding a little colour, so the
/// centre is `ink` and the edge clear: a radial wash.
fn paint_glow(bounds: Bounds<Pixels>, ink: Hsla, window: &mut Window) {
    const RINGS: usize = 24;
    let centre = bounds.center();
    let (rx, ry) = (f32::from(bounds.size.width) / 2.0, f32::from(bounds.size.height) / 2.0);
    // Layers whose alphas compound to `ink.a` at the centre.
    let step = 1.0 - (1.0 - ink.a.clamp(0.0, 0.999)).powf(1.0 / RINGS as f32);
    for ring in 0..RINGS {
        let scale = 1.0 - ring as f32 / RINGS as f32;
        let points: Vec<_> = (0..48)
            .map(|i| {
                let a = TAU * i as f32 / 48.0;
                point(centre.x + px(rx * scale * a.cos()), centre.y + px(ry * scale * a.sin()))
            })
            .collect();
        let mut shape = PathBuilder::fill();
        shape.add_polygon(&points, true);
        if let Ok(path) = shape.build() {
            window.paint_path(path, Hsla { a: step, ..ink });
        }
    }
}

/// A radial wash of `ink` filling its box, clear at the edge (the
/// `glow` gradient kind). Never takes a click.
pub fn glow(ink: Hsla) -> impl IntoElement + Styled {
    canvas(|_, _, _| {}, move |bounds, (), window, _| paint_glow(bounds, ink, window))
}

/// A soft light behind the new tab page's search card in the workspace
/// colour, dimming slowly once, as Dia's area light does. Never takes a
/// click.
pub fn area_light(id: impl Into<ElementId>, still: bool, tint: Option<Hsla>, window: &mut Window, cx: &mut App) -> gpui::Div {
    let theme = theme(cx);
    let since = use_since(id, still, false, window, cx).unwrap_or_default();
    let (breath, done) = if still { (1.0, true) } else { area_light_at(since) };
    if !done {
        window.request_animation_frame();
    }
    let ink = tint.unwrap_or_else(|| color(theme.colors.get(Role::AreaLight)));
    div()
        .opacity(breath as f32)
        .child(canvas(|_, _, _| {}, move |bounds, (), window, _| paint_glow(bounds, ink, window)).size_full())
}

// Gradient geometry adapted from Ardia's fieldLoadDrive.ts and toolbar
// tokens. Copyright 2026 Mantra Patel. Licensed under Apache-2.0 (see NOTICE).
const LINE: f32 = 1.5;

/// Leave room for the glow ahead of the underline until the load finishes.
fn loading_front(width: f32, progress: f32) -> (f32, f32) {
    let tail = (width * 0.4).min(120.0);
    let reach = (width - tail).min(width * 0.9);
    let front = reach * progress.min(1.0) + (width - reach) * (progress - 1.0).max(0.0);
    (front, tail)
}

/// Paint continuous horizontal gradients, softened vertically with GPUI's
/// device-pixel fade. Every layer shares the rounded outline of the field,
/// including the bright line at the bottom.
fn paint_loading(bounds: Bounds<Pixels>, radius: Radius, bar: crate::motion::LoadingBar, window: &mut Window) {
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    if width <= 0.0 || height <= 0.0 || bar.opacity <= 0.0 {
        return;
    }
    let (front, tail) = loading_front(width, bar.fill as f32);
    let crest = front / width;
    let left = bounds.left();
    let right = bounds.right();
    // Adjacent masks must meet at a device pixel. GPUI rounds a fractional
    // clip outwards, which would otherwise double the ink along the join.
    let scale = window.scale_factor();
    let split = px(((f32::from(left) + front) * scale).round() / scale).clamp(left, right);
    let ink = color(address_loading_tint(bar.opacity));
    let radius = pt(radius.value() - geometry::HAIRLINE).min(bounds.size.height / 2.).min(bounds.size.width / 2.);
    let layer = |window: &mut Window, strength: f32, length: f32| {
        let color = ink.opacity(strength);
        let draw = |window: &mut Window, from, to| {
            window.paint_quad(fill(bounds, linear_gradient(90., from, to)).corner_radii(radius));
        };
        // As the page settles, the light recedes from the left. Only this
        // finishing sweep needs a second gradient behind the front.
        let sweep = bar.comet as f32 * crest;
        if sweep > 0.0 && split > left {
            let leading = Bounds::from_corners(bounds.origin, point(split, bounds.bottom()));
            window.with_content_mask(Some(gpui::ContentMask { bounds: leading }), |window| {
                draw(window, linear_color_stop(color.opacity(1.0 - sweep), 0.0), linear_color_stop(color, crest));
            });
        }
        let start = if sweep > 0.0 { split } else { left };
        if start < right {
            let trailing = Bounds::from_corners(point(start, bounds.top()), bounds.bottom_right());
            let end_alpha = (1.0 - (width - front) / length).max(0.);
            window.with_content_mask(Some(gpui::ContentMask { bounds: trailing }), |window| {
                draw(
                    window,
                    linear_color_stop(color, crest),
                    linear_color_stop(color.opacity(end_alpha), ((front + length) / width).min(1.0)),
                );
            });
        }
    };
    for (rise, strength, length) in [(height * 1.5, 0.21, tail), (height * 0.36, 0.50, tail * 0.5)] {
        let mask = gpui::FadeMask {
            bounds: Bounds::from_corners(point(left, bounds.bottom() - pt(rise)), bounds.bottom_right()),
            edge: gpui::FadeEdge::Top,
            length: pt(rise),
        };
        window.with_fade_mask(mask, |window| layer(window, strength, length));
    }
    let line = Bounds::from_corners(point(left, bounds.bottom() - pt(LINE)), bounds.bottom_right());
    window.with_content_mask(Some(gpui::ContentMask { bounds: line }), |window| layer(window, 1.0, tail * 0.3));
}

/// A wash in the address field, whose corners are `radius`, with a bright
/// underline and a tapered front.
pub fn loading_bar(
    id: impl Into<ElementId>,
    loading: bool,
    radius: Radius,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let bar = use_loading_bar(id, loading, theme(cx).reduce_motion, window, cx);
    canvas(|_, _, _| {}, move |bounds, (), window, _| paint_loading(bounds, radius, bar, window)).absolute().inset_0()
}

/// Wraps input that can be refused (`Shake.tsx`): each time `count`
/// changes it shakes, or with reduced motion flashes red behind its
/// content (`radius` rounds the flash).
pub fn shake(
    id: impl Into<ElementId>,
    count: usize,
    radius: f32,
    child: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Div {
    let theme = theme(cx);
    let since = use_since(id, count, true, window, cx);
    let (x, flash, done) = since.map_or((0.0, 0.0, true), |elapsed| shake_at(elapsed, theme.reduce_motion));
    if !done {
        window.request_animation_frame();
    }
    div()
        .relative()
        .left(px(x as f32))
        .child(child)
        .child(div().absolute().inset_0().rounded(pt(radius)).fill(Role::Danger, &theme).opacity((flash * FLASH_OPACITY) as f32))
}

/// Counts refusals for [`shake`]: grows each time `reason` turns to a new
/// non-empty value, and again on [`Refusals::again`] (`useRefusal`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refusals {
    pub count: usize,
    last: String,
}

impl Refusals {
    /// Sees the latest reason.
    pub fn see(&mut self, reason: Option<&str>) {
        let now = reason.unwrap_or_default();
        if !now.is_empty() && now != self.last {
            self.count += 1;
        }
        self.last = now.to_string();
    }

    /// The same refused input was submitted again.
    pub fn again(&mut self) {
        self.count += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusals_count_new_reasons_and_repeats() {
        let mut refusals = Refusals::default();
        refusals.see(Some("No matches"));
        refusals.see(Some("No matches"));
        assert_eq!(refusals.count, 1);
        refusals.again();
        refusals.see(None);
        refusals.see(Some("No matches"));
        assert_eq!(refusals.count, 3);
    }

    #[test]
    fn loading_front_moves_continuously_across_sidebar_and_toolbar_widths() {
        for width in [72., 200., 400., 1600., 2800.] {
            let mut last = 0.;
            for step in 0..=200 {
                let (front, tail) = loading_front(width, step as f32 / 100.);
                assert!(front >= last && front - last <= width * 0.01);
                if step <= 100 {
                    assert!(front + tail <= width);
                }
                last = front;
            }
            assert_eq!(last, width);
        }
        assert_eq!(loading_front(400., 1.), (280., 120.));
    }
}

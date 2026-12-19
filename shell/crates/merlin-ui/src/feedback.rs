//! Feedback (`Feedback.tsx`, `LoadingBar.tsx`, `Shake.tsx`): notices,
//! empty states, progress, badges, the equaliser, the area light, the
//! address field's loading bar and the shake of refused input.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, ElementId, Hsla, PathBuilder, Pixels, Role as AxRole, SharedString, Window, canvas, div, fill,
    linear_color_stop, linear_gradient, point, prelude::*, px, relative, size,
};
use merlin_theme::chrome::address_loading_tint;
use merlin_theme::motion::FLASH_OPACITY;
use merlin_theme::tokens::{geometry, space};
use merlin_theme::{Role, Theme};

use crate::icon::{IconSize, IconWeight, icon};
use crate::motion::{area_light_at, equaliser_at, shake_at, use_loading_bar, use_since};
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
}

/// A circle's arc from `start` turning `sweep` radians clockwise, as a
/// polyline fine enough to read as a curve.
fn arc(centre: gpui::Point<Pixels>, radius: f32, start: f32, sweep: f32) -> Vec<gpui::Point<Pixels>> {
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
        let known = self.value.map(|v| v.clamp(0.0, 1.0));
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
const GLOW: [(f32, f32); 8] =
    [(0.0, 0.08), (0.07, 0.13), (0.45, 0.17), (0.65, 0.2), (0.78, 0.28), (0.87, 0.4), (0.94, 0.6), (1.0, 0.7)];
const TAIL_FALLOFF: [f32; 6] = [1.0, 0.55, 0.38, 0.33, 0.3, 0.0];
const CAP_FALLOFF: [f32; 10] = [1.0, 0.78, 0.59, 0.43, 0.3, 0.19, 0.11, 0.05, 0.01, 0.0];
const TAIL_CEILING: f32 = 0.2;

/// One layer of the loading bar's glow: a vertical gradient over `stops`
/// (at, alpha), faded out horizontally past the field's width.
#[derive(Clone, Debug, PartialEq)]
struct GlowPlate {
    width: f32,
    stops: Vec<(f32, f32)>,
    /// (at, alpha) along the plate's width.
    fade: Vec<(f32, f32)>,
}

fn glow_plate(width: f32, extra: f32, stops: Vec<(f32, f32)>, falloff: &[f32], leading: f32) -> GlowPlate {
    let total = width + extra;
    let mut fade = vec![(0.0, leading)];
    for (i, alpha) in falloff.iter().enumerate() {
        fade.push(((width + extra * i as f32 / (falloff.len() - 1) as f32) / total, *alpha));
    }
    GlowPlate { width: total, stops, fade }
}

/// The tail, the bright cap and the finishing comet for a field.
fn glow_plates(width: f32, height: f32) -> (GlowPlate, GlowPlate, GlowPlate, f32) {
    let tail = (width * 0.4).min(120.0);
    let cap = tail * (72.0 / 120.0);
    let line_top = 1.0 - (LINE / height).min(1.0);
    let with_line = |stops: Vec<(f32, f32)>| {
        let mut out: Vec<(f32, f32)> = stops.into_iter().map(|(at, alpha)| (at * line_top, alpha)).collect();
        out.push((line_top, 1.0));
        out.push((1.0, 1.0));
        out
    };
    let tail_glow: Vec<_> = GLOW.iter().map(|&(at, alpha)| (at, alpha.min(TAIL_CEILING))).collect();
    let cap_glow: Vec<_> = GLOW.iter().map(|&(at, alpha)| (at, (alpha - TAIL_CEILING).max(0.0))).collect();
    (
        glow_plate(width, tail, tail_glow, &TAIL_FALLOFF, 1.0),
        glow_plate(width, cap, with_line(cap_glow), &CAP_FALLOFF, 1.0),
        glow_plate(width, cap, with_line(GLOW.to_vec()), &CAP_FALLOFF, 0.0),
        (1.0 - tail / width).min(0.9),
    )
}

fn piecewise(points: &[(f32, f32)], at: f32) -> f32 {
    let Some(first) = points.first() else { return 0.0 };
    if at <= first.0 {
        return first.1;
    }
    for pair in points.windows(2) {
        let ((a, va), (b, vb)) = (pair[0], pair[1]);
        if at <= b {
            return if b > a { va + (vb - va) * (at - a) / (b - a) } else { vb };
        }
    }
    points.last().map_or(0.0, |p| p.1)
}

/// Paints a plate at `left` in `bounds`: columns across its fade, each a
/// stack of vertical gradients between its stops.
fn paint_plate(plate: &GlowPlate, bounds: Bounds<Pixels>, left: f32, opacity: f32, window: &mut Window) {
    const COLUMNS: usize = 24;
    if opacity <= 0.0 {
        return;
    }
    let height = f32::from(bounds.size.height);
    let column = plate.width / COLUMNS as f32;
    for c in 0..COLUMNS {
        let x = left + column * c as f32;
        // The entire column is outside the field's content mask.
        if x + column + 0.5 <= 0.0 || x >= f32::from(bounds.size.width) {
            continue;
        }
        let fade = piecewise(&plate.fade, (c as f32 + 0.5) / COLUMNS as f32) * opacity;
        if fade <= 0.0 {
            continue;
        }
        for pair in plate.stops.windows(2) {
            let ((a, va), (b, vb)) = (pair[0], pair[1]);
            if b <= a || (va == 0.0 && vb == 0.0) {
                continue;
            }
            let top = color(address_loading_tint(f64::from(va * fade)));
            let bottom = color(address_loading_tint(f64::from(vb * fade)));
            let origin = point(bounds.origin.x + px(x), bounds.origin.y + px(height * a));
            let area = Bounds::new(origin, size(px(column + 0.5), px(height * (b - a))));
            window.paint_quad(fill(area, linear_gradient(180.0, linear_color_stop(top, 0.0), linear_color_stop(bottom, 1.0))));
        }
    }
}

/// A wash in the address field with a bright underline and a tapered
/// front, filling its parent (`LoadingBar.tsx`).
pub fn loading_bar(id: impl Into<ElementId>, loading: bool, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let theme = theme(cx);
    let (bar, geometry) = window.with_element_namespace(id, |window| {
        let bar = use_loading_bar("phase", loading, theme.reduce_motion, window, cx);
        // All three gradients move together. Their stops depend on the
        // field size only, and can be dropped as soon as the bar disappears.
        let geometry = (bar.opacity > 0.0).then(|| window.use_keyed_state("glow", cx, |_, _| None));
        (bar, geometry)
    });
    div().absolute().inset_0().radius(Radius::Field).overflow_hidden().child(
        canvas(
            |_, _, _| {},
            move |bounds, (), window, cx| {
                let Some(geometry) = geometry else { return };
                let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                if width <= 0.0 || height <= 0.0 {
                    return;
                }
                let invalid = geometry.read(cx).as_ref().is_none_or(|(size, _)| *size != bounds.size);
                if invalid {
                    geometry.update(cx, |cache, _| *cache = Some((bounds.size, glow_plates(width, height))));
                }
                let Some((_, (tail, cap, comet, reach))) = geometry.read(cx) else { return };
                // 0 → 1 → 2 runs the front from off the left to `reach`, then out.
                let f = bar.fill as f32;
                let shift = if f <= 1.0 { -width + width * reach * f } else { -width * (1.0 - reach) * (2.0 - f) };
                let opacity = bar.opacity as f32;
                let comet_share = bar.comet as f32;
                window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                    paint_plate(tail, bounds, shift, opacity * (1.0 - comet_share), window);
                    paint_plate(cap, bounds, shift, opacity * (1.0 - comet_share), window);
                    paint_plate(comet, bounds, shift, opacity * comet_share, window);
                });
            },
        )
        .size_full(),
    )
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

/// When a page turn started, so the new screen slides in (`PageTurn.tsx`).
pub fn page_turn(
    id: impl Into<ElementId>,
    page: SharedString,
    backwards: bool,
    child: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Div {
    use merlin_theme::motion::{curve, duration};
    let theme = theme(cx);
    let since = use_since(id, page, true, window, cx);
    let length = if theme.reduce_motion { Duration::ZERO } else { duration::SETUP };
    let t =
        since.map_or(1.0, |elapsed| if length.is_zero() { 1.0 } else { (elapsed.as_secs_f64() / length.as_secs_f64()).min(1.0) });
    if t < 1.0 {
        window.request_animation_frame();
    }
    let eased = curve::ENTER.ease(t) as f32;
    let offset = if backwards { -space::SM } else { space::SM } * (1.0 - eased);
    div().flex_1().overflow_hidden().child(div().size_full().relative().left(pt(offset)).opacity(eased).child(child))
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
    fn glow_plates_taper_past_the_field() {
        let (tail, cap, comet, reach) = glow_plates(400.0, 36.0);
        assert_eq!(tail.width, 400.0 + 120.0);
        assert_eq!(cap.width, 400.0 + 72.0);
        assert_eq!(comet.fade[0], (0.0, 0.0));
        assert!((reach - 0.7).abs() < 1e-6);
        // The underline is fully lit along the bottom.
        assert_eq!(cap.stops.last(), Some(&(1.0, 1.0)));
        assert_eq!(piecewise(&tail.fade, 1.0), 0.0);
        assert_eq!(piecewise(&tail.fade, 0.0), 1.0);
    }
}

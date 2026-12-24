//! Single-line titles fade only when they overflow. Apply GPUI's fade
//! after shaping so wide glyphs, emoji and ligatures fade continuously
//! without changing the last visible glyph or its position.

use gpui::{
    App, Bounds, ContentMask, Element, ElementId, FadeEdge, FadeMask, GlobalElementId, InspectorElementId, LayoutId, Pixels,
    ShapedLine, SharedString, Style, TextAlign, Window, relative,
};
use merlin_theme::tokens::space;
use std::time::{Duration, Instant};

/// How long the fade at the edge is (`Fade.tsx`'s `length`).
pub const FADE_LENGTH: f32 = space::LG + space::HAIR;

/// Text on one line that fades where it would be cut off.
#[derive(Debug)]
pub struct FadeText {
    text: SharedString,
    /// The fade's least and greatest length when it is a third of the room
    /// (a strip tab's title); `None`: always [`FADE_LENGTH`].
    scaled: Option<(f32, f32)>,
}

/// A line of `text` filling its container's width, faded at the end when
/// it doesn't fit.
pub fn fade_text(text: impl Into<SharedString>) -> FadeText {
    FadeText { text: text.into(), scaled: None }
}

impl FadeText {
    /// Fades over a third of the room, kept between `least` and `most`,
    /// as a strip tab's title does.
    pub fn scaled(mut self, least: f32, most: f32) -> Self {
        self.scaled = Some((least, most));
        self
    }
}

/// How far a title `over` points too long has scrolled `elapsed` after it
/// started, and whether it is back where it began: a wait, a slow pull to
/// its end, another wait, and back.
pub fn marquee_at(elapsed: Duration, over: f64) -> (f64, bool) {
    use merlin_theme::motion::{MARQUEE_SPEED, duration::MARQUEE_PAUSE};
    let (pause, run) = (MARQUEE_PAUSE.as_secs_f64(), over / MARQUEE_SPEED);
    let t = elapsed.as_secs_f64();
    let there = (t - pause).clamp(0.0, run);
    let back = (t - 2.0 * pause - run).clamp(0.0, run);
    ((there - back) * MARQUEE_SPEED, t >= 2.0 * (pause + run))
}

/// A title that scrolls to its end and back when it is too long for its
/// room: once when it changes, and for as long as `on`.
#[derive(Debug)]
pub struct Marquee {
    id: ElementId,
    text: SharedString,
    on: bool,
}

/// `text` on one line that scrolls while `on`, and once whenever it is new.
/// With reduced motion use [`fade_text`].
pub fn marquee(id: impl Into<ElementId>, text: impl Into<SharedString>, on: bool) -> Marquee {
    Marquee { id: id.into(), text: text.into(), on }
}

impl Element for Marquee {
    type RequestLayoutState = ();
    type PrepaintState = Option<ShapedLine>;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (line_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
        shape(&self.text, window)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        line: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (Some(line), Some(id)) = (line.as_ref(), id) else { return };
        let width = f32::from(bounds.size.width);
        let over = f32::from(line.width()) - width;
        let scrolled = window.with_element_state(id, |last: Option<(SharedString, Option<Instant>)>, _| {
            let (text, mut since) = last.unwrap_or_else(|| (self.text.clone(), Some(Instant::now())));
            if text != self.text || (self.on && since.is_none()) {
                since = Some(Instant::now());
            }
            let mut scrolled = 0.0;
            if let Some(from) = since.filter(|_| over > 0.0) {
                let (at, done) = marquee_at(from.elapsed(), f64::from(over));
                scrolled = at as f32;
                if done {
                    since = self.on.then(Instant::now);
                }
            } else if !self.on {
                since = None;
            }
            ((scrolled, over > 0.0 && since.is_some()), (self.text.clone(), since))
        });
        let (scrolled, moving) = scrolled;
        if moving {
            window.request_animation_frame();
        }
        let line_height = window.line_height();
        let origin = gpui::point(bounds.origin.x - crate::style::pt(scrolled), bounds.origin.y);
        let mut paint = |window: &mut Window| {
            let _ = line.paint(origin, line_height, TextAlign::Left, None, window, cx);
        };
        // Each end fades by as much as is hidden past it.
        let full = fade_length(width, None).min(width / 2.0);
        let fade = |edge, hidden: f32| FadeMask { bounds, edge, length: crate::style::pt(hidden.clamp(0.0, full)) };
        window.with_content_mask(Some(ContentMask { bounds }), |window| match over - scrolled {
            _ if over <= 0.0 => paint(window),
            ahead if ahead <= 0.0 => window.with_fade_mask(fade(FadeEdge::Leading, scrolled), paint),
            ahead if scrolled <= 0.0 => window.with_fade_mask(fade(FadeEdge::Trailing, ahead), paint),
            ahead => window.with_fade_mask(fade(FadeEdge::Leading, scrolled), |window| {
                window.with_fade_mask(fade(FadeEdge::Trailing, ahead), &mut paint);
            }),
        });
    }
}

fn line_layout(window: &mut Window, cx: &mut App) -> LayoutId {
    let mut style = Style::default();
    style.size.width = relative(1.).into();
    style.size.height = window.line_height().into();
    window.request_layout(style, [], cx)
}

fn shape(text: &SharedString, window: &mut Window) -> Option<ShapedLine> {
    if text.is_empty() {
        return None;
    }
    let style = window.text_style();
    let font_size = style.font_size.to_pixels(window.rem_size());
    let run = style.to_run(text.len());
    Some(window.text_system().shape_line(text.clone(), font_size, &[run], None))
}

/// How long the fade is in a line `width` wide.
pub fn fade_length(width: f32, scaled: Option<(f32, f32)>) -> f32 {
    match scaled {
        Some((least, most)) => (width / 3.0).clamp(least, most),
        None => FADE_LENGTH,
    }
}

impl Element for FadeText {
    type RequestLayoutState = ();
    type PrepaintState = Option<ShapedLine>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (line_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
        shape(&self.text, window)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        line: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(line) = line.as_ref() else { return };
        let line_height = window.line_height();
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let mut paint = |window: &mut Window| {
                let _ = line.paint(bounds.origin, line_height, TextAlign::Left, None, window, cx);
            };
            if line.width() <= bounds.size.width {
                paint(window);
            } else {
                let width = f32::from(bounds.size.width);
                let length = crate::style::pt(fade_length(width, self.scaled).min(width));
                window.with_fade_mask(FadeMask { bounds, edge: FadeEdge::Trailing, length }, paint);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_title_waits_scrolls_to_its_end_and_comes_back() {
        let at = |ms| marquee_at(Duration::from_millis(ms), 60.0);
        assert_eq!(at(0), (0.0, false));
        assert_eq!(at(1500), (0.0, false));
        assert!((at(2500).0 - 30.0).abs() < 1e-9, "a second at 30 points a second");
        assert!((at(3500).0 - 60.0).abs() < 1e-9 && (at(5000).0 - 60.0).abs() < 1e-9, "it waits at its end");
        assert!((at(6000).0 - 30.0).abs() < 1e-9);
        assert!(at(7000).0.abs() < 1e-9 && at(7000).1, "and it is done back at its start");
    }

    #[test]
    fn a_strip_title_fades_over_a_third_of_its_room_within_bounds() {
        assert_eq!(fade_length(45.0, Some((8.0, 24.0))), 15.0);
        assert_eq!(fade_length(12.0, Some((8.0, 24.0))), 8.0);
        assert_eq!(fade_length(300.0, Some((8.0, 24.0))), 24.0);
        assert_eq!(fade_length(300.0, None), FADE_LENGTH);
    }
}

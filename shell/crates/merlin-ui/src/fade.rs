//! Fade (`ui/Fade.tsx`): a line of text that fades out at its trailing
//! edge instead of being cut off. GPUI has no alpha mask, so the line is
//! shaped and the glyphs in the last stretch before the edge are drawn more
//! and more transparent, which reads the same over glass as over a fill.
//!
//! The text takes its font and colour from the element it sits in, as
//! GPUI's own text does.

use gpui::{
    App, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels, ShapedLine,
    SharedString, Style, TextAlign, TextRun, Window, relative,
};
use merlin_theme::tokens::space;

/// How long the fade at the edge is (`Fade.tsx`'s `length`).
pub const FADE_LENGTH: f32 = space::LG + space::HAIR;

/// Steps of opacity across the fade: glyphs in a step share a run.
const STEPS: f32 = 16.0;

/// How opaque a glyph is whose middle is `x` along a line cut at `width`,
/// fading over its last `length`.
pub fn fade_alpha(x: f32, width: f32, length: f32) -> f32 {
    if length <= 0.0 {
        return if x < width { 1.0 } else { 0.0 };
    }
    let alpha = ((width - x) / length).clamp(0.0, 1.0);
    (alpha * STEPS).round() / STEPS
}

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
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
        if self.text.is_empty() {
            return None;
        }
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let run = style.to_run(self.text.len());
        let line = window.text_system().shape_line(self.text.clone(), font_size, std::slice::from_ref(&run), None);
        let width = f32::from(bounds.size.width);
        if f32::from(line.width()) <= width {
            return Some(line);
        }
        // Each character's opacity by where its middle falls; neighbours
        // with the same opacity share a run.
        let length = fade_length(width, self.scaled);
        let mut runs: Vec<(usize, f32)> = Vec::new();
        for (start, ch) in self.text.char_indices() {
            let end = start + ch.len_utf8();
            let middle = (f32::from(line.x_for_index(start)) + f32::from(line.x_for_index(end))) / 2.0;
            let alpha = fade_alpha(middle, width, length);
            match runs.last_mut() {
                Some((len, last)) if *last == alpha => *len += end - start,
                _ => runs.push((end - start, alpha)),
            }
        }
        let runs: Vec<TextRun> = runs
            .into_iter()
            .map(|(len, alpha)| {
                let mut color = run.color;
                color.a *= alpha;
                TextRun { len, color, ..run.clone() }
            })
            .collect();
        Some(window.text_system().shape_line(self.text.clone(), font_size, &runs, None))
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
            let _ = line.paint(bounds.origin, line_height, TextAlign::Left, None, window, cx);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphs_well_before_the_edge_are_whole() {
        assert_eq!(fade_alpha(10.0, 100.0, 18.0), 1.0);
        assert_eq!(fade_alpha(82.0, 100.0, 18.0), 1.0);
    }

    #[test]
    fn the_fade_runs_down_to_nothing_at_the_edge() {
        assert_eq!(fade_alpha(91.0, 100.0, 18.0), 0.5);
        assert_eq!(fade_alpha(100.0, 100.0, 18.0), 0.0);
        assert_eq!(fade_alpha(130.0, 100.0, 18.0), 0.0);
        assert!(fade_alpha(85.0, 100.0, 18.0) > fade_alpha(95.0, 100.0, 18.0));
    }

    #[test]
    fn a_strip_title_fades_over_a_third_of_its_room_within_bounds() {
        assert_eq!(fade_length(45.0, Some((8.0, 24.0))), 15.0);
        assert_eq!(fade_length(12.0, Some((8.0, 24.0))), 8.0);
        assert_eq!(fade_length(300.0, Some((8.0, 24.0))), 24.0);
        assert_eq!(fade_length(300.0, None), FADE_LENGTH);
    }

    #[test]
    fn no_fade_is_a_plain_cut() {
        assert_eq!(fade_alpha(99.0, 100.0, 0.0), 1.0);
        assert_eq!(fade_alpha(101.0, 100.0, 0.0), 0.0);
    }
}

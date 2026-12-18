//! Single-line titles fade only when they overflow. Apply GPUI's fade
//! after shaping so wide glyphs, emoji and ligatures fade continuously
//! without changing the last visible glyph or its position.

use gpui::{
    App, Bounds, ContentMask, Element, ElementId, FadeEdge, FadeMask, GlobalElementId, InspectorElementId, LayoutId, Pixels,
    ShapedLine, SharedString, Style, TextAlign, Window, relative,
};
use merlin_theme::tokens::space;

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
        _bounds: Bounds<Pixels>,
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
        Some(window.text_system().shape_line(self.text.clone(), font_size, &[run], None))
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
    fn a_strip_title_fades_over_a_third_of_its_room_within_bounds() {
        assert_eq!(fade_length(45.0, Some((8.0, 24.0))), 15.0);
        assert_eq!(fade_length(12.0, Some((8.0, 24.0))), 8.0);
        assert_eq!(fade_length(300.0, Some((8.0, 24.0))), 24.0);
        assert_eq!(fade_length(300.0, None), FADE_LENGTH);
    }
}

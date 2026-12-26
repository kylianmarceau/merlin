//! The native New Tab dialog, sized on a two-point pixel grid.
use crate::space_tint::SpaceTint;
use crate::{Mode, Rgba};

pub const FONT: &str = "Pixelated MS Sans Serif";
pub const WHITE: Rgba = Rgba::WHITE;

#[derive(Clone, Copy, Debug)]
pub struct Colors {
    pub face: Rgba,
    pub field: Rgba,
    pub ink: Rgba,
    pub detail: Rgba,
    pub disabled: Rgba,
    pub outline: Rgba,
    pub title_start: Rgba,
    pub title_end: Rgba,
    pub selected: Rgba,
    pub tip: Rgba,
    highlight: Rgba,
    light: Rgba,
    shade: Rgba,
    shadow: Rgba,
}

// Keep the light source above the dialog in either mode. The search
// field and results use the same pair of recessed edges.
impl Colors {
    pub fn inset(self) -> [Rgba; 4] {
        [self.shade, self.highlight, self.shadow, self.light]
    }

    pub fn frame(self) -> [Rgba; 4] {
        [self.light, self.shadow, self.highlight, self.shade]
    }

    pub fn button(self, pressed: bool) -> [Rgba; 4] {
        if pressed {
            [self.shadow, self.shade, self.shade, self.shade]
        } else {
            [self.highlight, self.shadow, self.light, self.shade]
        }
    }
}

/// The dialog in a Space's hue: its title bar, its choice and whatever isn't
/// plain grey. A tip stays the yellow of its day.
pub fn colors(mode: Mode, tint: SpaceTint) -> Colors {
    let own = drawn(mode);
    Colors {
        face: tint.wear(own.face),
        field: tint.wear(own.field),
        ink: tint.wear(own.ink),
        detail: tint.wear(own.detail),
        disabled: tint.wear(own.disabled),
        outline: tint.wear(own.outline),
        title_start: tint.wear(own.title_start),
        title_end: tint.wear(own.title_end),
        selected: tint.wear(own.selected),
        tip: own.tip,
        highlight: tint.wear(own.highlight),
        light: tint.wear(own.light),
        shade: tint.wear(own.shade),
        shadow: tint.wear(own.shadow),
    }
}

const fn drawn(mode: Mode) -> Colors {
    match mode {
        Mode::Light => Colors {
            face: Rgba::hex(0xC0C0C0),
            field: WHITE,
            ink: Rgba::BLACK,
            detail: Rgba::hex(0x535353),
            disabled: Rgba::hex(0x808080),
            outline: Rgba::BLACK,
            title_start: Rgba::hex(0x000080),
            title_end: Rgba::hex(0x1084D0),
            selected: Rgba::hex(0x000080),
            tip: Rgba::hex(0xFFFFE1),
            highlight: WHITE,
            light: Rgba::hex(0xDFDFDF),
            shade: Rgba::hex(0x808080),
            shadow: Rgba::hex(0x0A0A0A),
        },
        Mode::Dark => Colors {
            face: Rgba::hex(0x394252),
            field: Rgba::hex(0x171C25),
            ink: Rgba::hex(0xF1F4FA),
            detail: Rgba::hex(0xAAB8CB),
            disabled: Rgba::hex(0xA0AEC1),
            outline: Rgba::hex(0x070B13),
            title_start: Rgba::hex(0x123C97),
            title_end: Rgba::hex(0x1474B8),
            selected: Rgba::hex(0x1B509E),
            tip: Rgba::hex(0x494435),
            highlight: Rgba::hex(0x8390A5),
            light: Rgba::hex(0x566175),
            shade: Rgba::hex(0x232B38),
            shadow: Rgba::hex(0x0E141E),
        },
    }
}

pub const TYPE: f32 = 22.;
pub const FRAME: f32 = 6.;
pub const HEADER: f32 = 38.;
pub const BUTTON_WIDTH: f32 = 32.;
pub const BUTTON_HEIGHT: f32 = 30.;
pub const GLYPH: f32 = 20.;
pub const LOGO: (f32, f32) = (32., 28.);
pub const ARROW: (f32, f32) = (26., 24.);
pub const GLOBE: (f32, f32) = (68., 64.);
pub const ENTRY: f32 = 46.;
pub const BOTTOM: f32 = 2.;
pub const SHORTCUT_GAP: f32 = 10.;

/// Keep the text and Go button usable on narrow split panes by dropping
/// the globe before reducing the width of the field further.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub height: f32,
    pub go_width: f32,
    pub font_size: f32,
    pub gap: f32,
    pub padding: f32,
    pub globe_scale: f32,
}

pub fn layout(width: f32) -> Layout {
    if width >= 580. {
        Layout { height: 156., go_width: 108., font_size: TYPE, gap: 18., padding: 20., globe_scale: 1. }
    } else if width >= 438. {
        Layout { height: 132., go_width: 80., font_size: 17., gap: 10., padding: 10., globe_scale: 0.75 }
    } else {
        Layout { height: 132., go_width: 68., font_size: 16., gap: 8., padding: 10., globe_scale: 0. }
    }
}

/// Centre of the entry row, below the title bar and above the bottom inset.
pub fn search_center(width: f32) -> f32 {
    (layout(width).height + HEADER - BOTTOM) / 2.
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::contrast_ratio;

    #[test]
    fn both_dialogs_keep_legible_controls_and_recessed_fields() {
        for space in [0x4691C3, 0xC1575C, 0xE3AC38, 0x3EB489, 0x8E8E93, 0xFFFF00, 0x0000FF, 0x000000] {
            let tint = SpaceTint::of(Rgba::hex(space));
            let light = colors(Mode::Light, tint);
            let dark = colors(Mode::Dark, tint);
            assert!(dark.field.luminance() < dark.face.luminance());
            assert!(light.field.luminance() > light.face.luminance());
            for paint in [light, dark] {
                assert!(contrast_ratio(paint.ink, paint.face) >= 4.5);
                assert!(contrast_ratio(paint.ink, paint.tip) >= 4.5);
                assert!(contrast_ratio(paint.detail, paint.field) >= 4.5);
                assert!(contrast_ratio(WHITE, paint.selected) >= 4.5);
                assert!(contrast_ratio(WHITE, paint.title_end) >= 3.);
                let [upper, lower, _, _] = paint.inset();
                assert!(upper.luminance() < paint.face.luminance());
                assert!(lower.luminance() > paint.face.luminance());
            }
        }
    }

    #[test]
    fn search_center_tracks_the_entry_row_across_widths() {
        for (width, center) in [(272., 84.), (438., 84.), (579., 84.), (580., 96.), (618., 96.)] {
            let frame = layout(width);
            let above = center - (ENTRY / 2. + HEADER + FRAME);
            let below = frame.height - (center + ENTRY / 2. + FRAME + BOTTOM);
            assert_eq!(search_center(width), center);
            assert_eq!(above, below);
            assert!(above >= 0.);
        }
    }
}

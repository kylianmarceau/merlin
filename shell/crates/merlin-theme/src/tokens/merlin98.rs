//! The native New Tab dialog, sized on a two-point pixel grid.
use crate::Rgba;

pub const FONT: &str = "Pixelated MS Sans Serif";
pub const FACE: Rgba = Rgba::hex(0xC0C0C0);
pub const WHITE: Rgba = Rgba::hex(0xFFFFFF);
pub const DARK: Rgba = Rgba::hex(0x0A0A0A);
pub const GRAY: Rgba = Rgba::hex(0x808080);
pub const LIGHT: Rgba = Rgba::hex(0xDFDFDF);
pub const NAVY: Rgba = Rgba::hex(0x000080);
pub const BLUE: Rgba = Rgba::hex(0x1084D0);
pub const TIP: Rgba = Rgba::hex(0xFFFFE1);
pub const BLACK: Rgba = Rgba::hex(0x000000);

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

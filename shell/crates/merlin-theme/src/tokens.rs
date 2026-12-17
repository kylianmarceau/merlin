//! Every size, radius, typeface value and fixed colour the shell draws with,
//! ported from `tokens.ts`. This and `palette.rs` are the only places
//! colour and size literals may appear in the shell (see
//! `tests/conventions.rs`); features name a token, never a value.
//! `DESIGN.md` describes how they are used.
//!
//! Setup's colours and sizes are adapted from Ardia's onboarding tokens.
//! Copyright 2026 Mantra Patel. Licensed under Apache-2.0 (see NOTICE).
#![allow(clippy::excessive_precision, clippy::approx_constant)]

use crate::color::Rgba;

pub mod font {
    pub const FAMILY: &str = "System";
    pub const MONO: &str = "Menlo";
    pub const SERIF: &str = "Georgia";
    pub mod size {
        pub const MICRO: f32 = 10.0;
        pub const CAPTION: f32 = 11.0;
        pub const LABEL: f32 = 12.0;
        pub const BODY: f32 = 13.0;
        pub const CALLOUT: f32 = 14.0;
        pub const TITLE: f32 = 15.0;
        pub const INPUT: f32 = 17.0;
        pub const HEADLINE: f32 = 20.0;
        pub const DISPLAY: f32 = 30.0;
        pub const GREETING: f32 = 52.0;
    }
    pub mod weight {
        pub const LIGHT: f32 = 300.0;
        pub const REGULAR: f32 = 400.0;
        pub const MEDIUM: f32 = 500.0;
        pub const SEMIBOLD: f32 = 600.0;
        pub const BOLD: f32 = 700.0;
    }
    pub mod line {
        pub const MICRO: f32 = 13.0;
        pub const CAPTION: f32 = 14.0;
        pub const LABEL: f32 = 16.0;
        pub const BODY: f32 = 18.0;
        pub const ROW: f32 = 16.0;
        pub const CALLOUT: f32 = 19.0;
        pub const TITLE: f32 = 20.0;
        pub const INPUT: f32 = 22.0;
        pub const HEADLINE: f32 = 26.0;
        pub const DISPLAY: f32 = 36.0;
        pub const GREETING: f32 = 56.0;
    }
    pub mod tracking {
        pub const TIGHT: f32 = -0.6;
        pub const SNUG: f32 = -0.2;
        pub const NORMAL: f32 = 0.0;
        pub const WIDE: f32 = 0.4;
        pub const LABEL: f32 = 0.8;
    }
}
pub mod geometry {
    pub const SIDEBAR: f32 = 252.0;
    pub const SIDEBAR_COLLAPSED_INSET: f32 = 84.0;
    pub const TITLEBAR: f32 = 40.0;
    pub const TOOLBAR: f32 = 46.0;
    pub const STRIP: f32 = 42.0;
    pub const STRIP_TAB_HEIGHT: f32 = 32.0;
    pub const STRIP_TAB: f32 = 173.0;
    pub const STRIP_TAB_TITLE_MIN: f32 = 80.0;
    pub const STRIP_TAB_CLOSE_MIN: f32 = 84.0;
    pub const STRIP_TAB_ICON: f32 = 34.0;
    pub const STRIP_GAP: f32 = 4.0;
    pub const STRIP_PIN_GAP: f32 = 2.0;
    pub const STRIP_DOCK_GAP: f32 = 5.0;
    pub const STRIP_PIN_INSET: f32 = 2.0;
    pub const STRIP_LABEL_GAP: f32 = 5.0;
    pub const STRIP_LABEL_INSET: f32 = 9.5;
    pub const STRIP_CLOSE_INSET: f32 = 6.0;
    pub const STRIP_DOCK_STROKE: f32 = 0.5;
    pub const STRIP_TITLE_FADE_MIN: f32 = 8.0;
    pub const STRIP_TITLE_FADE_MAX: f32 = 24.0;
    pub const STRIP_TAB_RIM_WIDTH: f32 = 0.5;
    pub const JOINED_TAB: f32 = 39.0;
    pub const JOINED_EAR: f32 = 15.0;
    pub const STRIP_TAB_FLOOR: f32 = 64.0;
    pub const STRIP_TAB_ACTIVE: f32 = 128.0;
    pub const TAB_DRAG_CARD_MAX: f32 = 188.0;
    pub const PAGE_LINK_MAX: f32 = 172.0;
    pub const UNREAD_BADGE: f32 = 15.0;
    pub const SWIPE_CHIP: f32 = 40.0;
    pub const SWIPE_REACH: f32 = 56.0;
    pub const CONTROL: f32 = 28.0;
    pub const CONTROL_LARGE: f32 = 34.0;
    pub const BUTTON: f32 = 30.0;
    pub const ROW: f32 = 30.0;
    pub const TAB_ROW: f32 = 38.0;
    pub const ADDRESS: f32 = 36.0;
    pub const FAVOURITE: f32 = 41.0;
    pub const FAVOURITE_SMALL: f32 = 28.0;
    pub const SPACE_BUTTON: f32 = 22.0;
    pub const SPACE_DOT: f32 = 6.0;
    pub const SPACE_HEADING: f32 = 30.0;
    pub const SPACE_SLIDE: f32 = 36.0;
    pub const SIDEBAR_INSET: f32 = 6.0;
    pub const TAB_ROW_GAP: f32 = 3.5;
    pub const TAB_ROW_INSET: f32 = 9.0;
    pub const TAB_ROW_TITLE_GAP: f32 = 7.5;
    pub const SIDEBAR_RULE_INSET: f32 = 5.0;
    pub const TILE_RING: f32 = 2.5;
    pub const AREA_LIGHT: f32 = 640.0;
    pub const RULE_DASH: f32 = 3.0;
    pub const RULE_GAP: f32 = 3.0;
    pub const EQUALISER_BAR: f32 = 2.5;
    pub const EQUALISER_GAP: f32 = 1.5;
    pub const ROW_TALL: f32 = 44.0;
    pub const POPOVER_ROW: f32 = 32.0;
    pub const ICON: f32 = 16.0;
    pub const ICON_SMALL: f32 = 13.0;
    pub const ICON_MEDIUM: f32 = 15.0;
    pub const ICON_LARGE: f32 = 20.0;
    pub const ICON_BUTTON: f32 = 22.0;
    pub const CARD_BUTTON: f32 = 24.0;
    pub const FAVICON: f32 = 16.0;
    pub const TILE: f32 = 28.0;
    pub const ROUND: f32 = 20.0;
    pub const ROUND_GLYPH: f32 = 9.0;
    pub const KEYCAP: f32 = 18.0;
    pub const TOGGLE_WIDTH: f32 = 28.0;
    pub const TOGGLE_HEIGHT: f32 = 16.0;
    pub const TOGGLE_THUMB: f32 = 12.0;
    pub const PROGRESS: f32 = 4.0;
    pub const FOCUS_RING: f32 = 2.0;
    pub const HAIRLINE: f32 = 1.0;
    /// The text caret's width. AppKit drew it for the React shell's fields.
    pub const CARET: f32 = 1.5;
    pub const SPLIT_GAP: f32 = 6.0;
    pub const DOT: f32 = 7.0;
    pub const POPOVER: f32 = 300.0;
    pub const POPOVER_WIDE: f32 = 340.0;
    pub const MENU: f32 = 240.0;
    pub const DIALOG: f32 = 380.0;
    pub const DIALOG_WIDE: f32 = 520.0;
    pub const PALETTE: f32 = 620.0;
    pub const PALETTE_INPUT: f32 = 60.0;
    pub const PALETTE_ROW: f32 = 42.0;
    pub const POPUP_LIST: f32 = 336.0;
    pub const POPUP_HEIGHT: f32 = 440.0;
    pub const SWITCHER_CARD: f32 = 176.0;
    pub const SWITCHER_THUMB: f32 = 110.0;
    pub const ARROW_WIDTH: f32 = 20.0;
    pub const ARROW_HEIGHT: f32 = 9.0;
    pub const ARROW_GAP: f32 = 1.0;
    pub const POPOVER_MARGIN: f32 = 8.0;
    pub const PANEL_ROW_INSET: f32 = 6.0;
    pub const PANEL_ROW_PADDING: f32 = 10.0;
    pub const PANEL_ICON_GAP: f32 = 10.0;
    pub const PANEL_ROW: f32 = 32.0;
    pub const PANEL_HEADER: f32 = 24.0;
    pub const PANEL_SEPARATOR_GAP: f32 = 5.0;
    pub const DOWNLOAD_ROW: f32 = 40.0;
    pub const FILE_ICON: f32 = 24.0;
    /// A file dragged out of a row, as Finder shows it.
    pub const FILE_DRAG: f32 = 32.0;
    pub const ROW_BUTTON: f32 = 22.0;
    pub const ROW_GLYPH: f32 = 13.0;
    pub const CHEVRON: f32 = 9.0;
    pub const SLIDER: f32 = 160.0;
    pub const SLIDER_TRACK: f32 = 4.0;
    pub const SLIDER_THUMB: f32 = 16.0;
    pub const PICTURE_CHOICE: f32 = 128.0;
    pub const PICTURE_CHOICE_HEIGHT: f32 = 80.0;
    pub const APP_ICON: f32 = 56.0;
    pub const POP_UP_MIN: f32 = 160.0;
    pub const BOOKMARKS_BAR: f32 = 28.0;
    pub const BOOKMARKS_BAR_LARGE: f32 = 34.0;
    pub const TOOLBAR_COMPACT: f32 = 32.0;
    pub const CONTROL_COMPACT: f32 = 24.0;
    pub const GROUP_CHIP: f32 = 22.0;
    pub const GROUP_CHIP_MAX: f32 = 132.0;
    pub const GROUP_CHIP_CHAR: f32 = 7.0;
    pub const GROUP_LINE: f32 = 2.0;
    pub const PEEK_HEADER: f32 = 44.0;
    pub const STRIP_PEEK_TOP: f32 = 4.0;
    pub const TOOLTIP: f32 = 280.0;
    pub const HOVER_CARD: f32 = 260.0;
    pub const EDGE_STRIP: f32 = 3.0;
    pub const EDGE_STRIP_WIDE: f32 = 8.0;
    pub const PEEK_SLACK: f32 = 40.0;
    pub const RESIZE_HANDLE: f32 = 6.0;
    pub const ENGINE_BADGE: f32 = 11.0;
    pub const TITLE_RUN: f32 = 640.0;
    pub const RING_STROKE: f32 = 2.0;
    pub const FLYING_ICON: f32 = 40.0;
    pub const TEAR_OFF: f32 = 24.0;
    pub const DROP_ZONE_INSET: f32 = 9.5;
    pub const DROP_ZONE_DASH: f32 = 2.0;
    pub const DROP_ZONE_DASH_ACTIVE: f32 = 2.33;
    pub const DROP_ZONE_EDGE: f32 = 0.5;
    pub const SHEET_WIDTH: f32 = 840.0;
    pub const SHEET_HEIGHT: f32 = 640.0;
    pub const SHEET_TALL: f32 = 780.0;
    pub const SHEET_NAV: f32 = 208.0;
    pub const SETTINGS_TAB: f32 = 56.0;
    pub const SETTINGS_TAB_HEIGHT: f32 = 56.0;
    pub const THEME_PREVIEW: f32 = 92.0;
    pub const PREVIEW_SIDEBAR: f32 = 42.0;
    pub const SWATCH: f32 = 30.0;
    pub const SUGGESTIONS: f32 = 8.0;
    pub const FILE_WIDTH: f32 = 26.0;
    pub const FILE_HEIGHT: f32 = 32.0;
    pub const FILE_FOLD: f32 = 8.0;
    pub const FIND_BAR: f32 = 300.0;
    pub const AVATAR: f32 = 30.0;
    pub const HISTORY_HOST: f32 = 170.0;
    pub const TIME_COLUMN: f32 = 54.0;
    pub const START_COLUMN: f32 = 600.0;
    pub const START_INPUT: f32 = 48.0;
    pub const SITE_CIRCLE: f32 = 44.0;
    pub const START_FALCON: f32 = 88.0;
    pub const START_FALCON_WIDTH: f32 = 108.0;
    pub const START_FALCON_TUCK: f32 = 9.0;
    pub const START_PROMPT: f32 = 18.0;
    pub const NEW_TAB_INPUT: f32 = 52.0;
    pub const SITE_WIDTH: f32 = 64.0;
}
pub mod guide_art {
    #[allow(unused_imports)]
    use crate::color::Rgba;
    pub const PAPER: Rgba = Rgba::hex(0xFAF7F0);
    pub const CHARCOAL: Rgba = Rgba::hex(0x142323);
    pub const WIDTH: f32 = 970.0;
    pub const HEIGHT: f32 = 560.0;
    pub const COMPACT: f32 = 730.0;
    pub const PREVIEW: f32 = 390.0;
    pub const TRACKING: f32 = -1.1;
    pub const TAB_WIDTH: f32 = 84.0;
    pub const TAB_HEIGHT: f32 = 22.0;
    pub const BROWSER_HEIGHT: f32 = 238.0;
}
pub const INACTIVE_TABS: f32 = 0.62;
pub mod layer {
    pub const CONTENT: f32 = 0.0;
    pub const CHROME: f32 = 1.0;
    pub const SHEET: f32 = 10.0;
    pub const DIALOG: f32 = 20.0;
    pub const POPOVER: f32 = 30.0;
    pub const ACTIVITY: f32 = 40.0;
}
pub mod opacity {
    pub const DISABLED: f32 = 0.4;
    pub const PRESSED: f32 = 0.75;
    pub const DIM: f32 = 0.6;
    pub const GROUP_WASH: f32 = 0.16;
    pub const SLEEPING: f32 = 0.5;
}
pub mod radius {
    pub const NONE: f32 = 0.0;
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 6.0;
    pub const CONTROL: f32 = 8.0;
    pub const ROW: f32 = 9.0;
    pub const FIELD: f32 = 10.0;
    pub const TILE: f32 = 10.0;
    pub const TAB: f32 = 10.0;
    pub const CARD: f32 = 12.0;
    pub const WINDOW: f32 = 12.0;
    pub const PANEL: f32 = 16.0;
    pub const POPOVER: f32 = 18.0;
    pub const DIALOG: f32 = 18.0;
    pub const BUBBLE: f32 = 12.0;
    pub const BUBBLE_ROW: f32 = 6.0;
    pub const PILL: f32 = 999.0;
}
pub mod settings_art {
    #[allow(unused_imports)]
    use crate::color::Rgba;
    pub const CLASSIC: Rgba = Rgba::hex(0x242322);
    pub const GLASS: Rgba = Rgba::hex(0x1D2531);
    pub const GLASS_EDGE: Rgba = Rgba::hex(0x4D5869);
    pub const PREVIEW_EDGE: Rgba = Rgba::new(209, 229, 255, 0.2);
    pub const CLOSE: Rgba = Rgba::hex(0xFF6059);
    pub const CLOSE_EDGE: Rgba = Rgba::hex(0xFF8E88);
    pub const CLOSE_GLYPH: Rgba = Rgba::hex(0x741D18);
}
pub mod settings_geometry {
    pub const WIDTH: f32 = 740.0;
    pub const HEIGHT: f32 = 572.0;
    pub const SIDEBAR: f32 = 214.0;
    pub const RAIL: f32 = 52.0;
    pub const COMPACT_WIDTH: f32 = 640.0;
    pub const BAR: f32 = 50.0;
    pub const CATEGORY: f32 = 32.0;
    pub const BADGE: f32 = 20.0;
    pub const INSET: f32 = 20.0;
    pub const GALLERY_WIDTH: f32 = 420.0;
    pub const PREVIEW: f32 = 82.0;
    pub const PREVIEW_HEIGHT: f32 = 60.0;
    pub const MINI_WINDOW: f32 = 45.0;
    pub const MINI_HEIGHT: f32 = 41.0;
    pub const MATERIAL: f32 = 41.0;
    pub const CLOSE: f32 = 14.0;
    pub const ARROW: f32 = 16.0;
    pub const ARROW_BUTTON: f32 = 35.0;
    pub const SWITCH_WIDTH: f32 = 36.0;
    pub const THUMB_WIDTH: f32 = 21.0;
    pub const THUMB_HEIGHT: f32 = 13.0;
}
pub mod settings_palette {
    #[allow(unused_imports)]
    use crate::color::Rgba;
    pub mod dark {
        #[allow(unused_imports)]
        use crate::color::Rgba;
        pub const SURFACE_SHEET: Rgba = Rgba::hex(0x1E1E1E);
        pub const SURFACE_SHEET_NAV: Rgba = Rgba::hex(0x282623);
        pub const SURFACE_CARD: Rgba = Rgba::hex(0x252525);
        pub const TEXT_PRIMARY: Rgba = Rgba::hex(0xDEDEDE);
        pub const TAB_TEXT: Rgba = Rgba::hex(0xEAE9E8);
        pub const TEXT_SECONDARY: Rgba = Rgba::hex(0x9D9D9D);
        pub const TEXT_TERTIARY: Rgba = Rgba::hex(0x868482);
        pub const GROUP_LABEL: Rgba = Rgba::hex(0xDDDDDD);
        pub const ICON_PRIMARY: Rgba = Rgba::hex(0xFFFFFF);
        pub const ICON_SECONDARY: Rgba = Rgba::hex(0xABAAA9);
        pub const ICON_DISABLED: Rgba = Rgba::hex(0x747474);
        pub const FILL_CONTROL: Rgba = Rgba::hex(0x333333);
        pub const FILL_SELECTED_STRONG: Rgba = Rgba::hex(0x515151);
        pub const FILL_TRACK: Rgba = Rgba::hex(0x393939);
        pub const FILL_THUMB: Rgba = Rgba::hex(0xFFFFFF);
        pub const FILL_FIELD: Rgba = Rgba::hex(0x383633);
        pub const FILL_FIELD_FOCUS: Rgba = Rgba::hex(0x403D39);
        pub const FILL_SELECTED: Rgba = Rgba::hex(0x302F2C);
        pub const FILL_HOVER: Rgba = Rgba::new(255, 255, 255, 0.025);
        pub const BORDER_SUBTLE: Rgba = Rgba::hex(0x363636);
        pub const SURFACE_BORDER: Rgba = Rgba::hex(0x43413F);
        pub const BORDER_DEFAULT: Rgba = Rgba::hex(0x545352);
        pub const ROUND_FILL: Rgba = Rgba::hex(0x3C3C3C);
        pub const FOCUS_RING: Rgba = Rgba::hex(0x0084FF);
        pub const ACCENT: Rgba = Rgba::hex(0x0084FF);
    }
    pub mod light {
        #[allow(unused_imports)]
        use crate::color::Rgba;
        pub const SURFACE_SHEET: Rgba = Rgba::hex(0xF4F3F2);
        pub const SURFACE_SHEET_NAV: Rgba = Rgba::hex(0xEAE8E5);
        pub const SURFACE_CARD: Rgba = Rgba::hex(0xFFFFFF);
        pub const TEXT_PRIMARY: Rgba = Rgba::hex(0x252527);
        pub const TAB_TEXT: Rgba = Rgba::hex(0x202022);
        pub const TEXT_SECONDARY: Rgba = Rgba::hex(0x626168);
        pub const TEXT_TERTIARY: Rgba = Rgba::hex(0x68676C);
        pub const GROUP_LABEL: Rgba = Rgba::hex(0x2C2C2E);
        pub const ICON_PRIMARY: Rgba = Rgba::hex(0x303033);
        pub const ICON_SECONDARY: Rgba = Rgba::hex(0x66656B);
        pub const ICON_DISABLED: Rgba = Rgba::hex(0x969598);
        pub const FILL_CONTROL: Rgba = Rgba::hex(0xE8E7E6);
        pub const FILL_SELECTED_STRONG: Rgba = Rgba::hex(0xFFFFFF);
        pub const FILL_TRACK: Rgba = Rgba::hex(0xC7C6C6);
        pub const FILL_THUMB: Rgba = Rgba::hex(0xFFFFFF);
        pub const FILL_FIELD: Rgba = Rgba::hex(0xDEDCDA);
        pub const FILL_FIELD_FOCUS: Rgba = Rgba::hex(0xFFFFFF);
        pub const FILL_SELECTED: Rgba = Rgba::hex(0xD8D5D1);
        pub const BORDER_SUBTLE: Rgba = Rgba::hex(0xDFDEDE);
        pub const SURFACE_BORDER: Rgba = Rgba::hex(0xC8C6C3);
        pub const BORDER_DEFAULT: Rgba = Rgba::hex(0xCBC9C7);
        pub const ROUND_FILL: Rgba = Rgba::hex(0xE6E4E2);
        pub const FOCUS_RING: Rgba = Rgba::hex(0x0075E8);
        pub const ACCENT: Rgba = Rgba::hex(0x0075E8);
    }
}
pub mod setup_geometry {
    pub const WIDTH: f32 = 880.0;
    pub const HEIGHT: f32 = 560.0;
    pub const COMPACT_WIDTH: f32 = 700.0;
    pub const COMPACT_CARD: f32 = 500.0;
    pub const COMPACT_PREVIEW: f32 = 150.0;
    pub const COMPACT_PINS_HEIGHT: f32 = 86.0;
    pub const COLOUR_WHEEL: f32 = 134.0;
    pub const HEADING_SIZE: f32 = 26.0;
    pub const HEADING_LINE: f32 = 32.0;
    pub const TRACKING: f32 = -0.4;
    pub const PROGRESS_WIDTH: f32 = 230.0;
    pub const STEP_DOT: f32 = 5.0;
    pub const STEP_HEIGHT: f32 = 3.0;
    pub const TILE_HEIGHT: f32 = 68.0;
    pub const CATALOG_ICON: f32 = 22.0;
    pub const CATALOG_PREVIEW: f32 = 42.0;
    pub const PREVIEW_TEXT: f32 = 8.0;
    pub const PREVIEW_LINE: f32 = 11.0;
    pub const PICTURE_HEIGHT: f32 = 82.0;
    pub const PREVIEW_CARD: f32 = 268.0;
    pub const CHOICE_HEIGHT: f32 = 56.0;
    pub const CODE_HEIGHT: f32 = 82.0;
    pub const FILM_NOTICE_BOTTOM: f32 = 82.0;
    pub const FILM_WORDMARK_WIDTH: f32 = 96.0;
    pub const FILM_WORDMARK_HEIGHT: f32 = 23.0;
    pub const PREVIEW_HEIGHT: f32 = 280.0;
    pub const SMALL_PREVIEW_HEIGHT: f32 = 120.0;
    pub const PREVIEW_SIDEBAR: f32 = 85.0;
    pub const PREVIEW_ICON: f32 = 105.0;
    pub const PREVIEW_FALCON: f32 = 50.0;
    pub const COLUMN_PAD: f32 = 24.0;
    pub const TITLE_GAP: f32 = 10.0;
    pub const SECTION_GAP: f32 = 24.0;
    pub const PANE_MARGIN: f32 = 13.0;
    pub const PANE_PAD: f32 = 28.0;
    pub const BUTTON: f32 = 36.0;
    pub const BUTTON_PAD: f32 = 20.0;
    pub const BUTTON_PAD_SECONDARY: f32 = 16.0;
    pub const RADIO_RING: f32 = 16.0;
    pub const RADIO_ON: f32 = 5.0;
    pub const RADIO_OFF: f32 = 1.5;
    pub const TAG_HEIGHT: f32 = 20.0;
    pub const MOCK_ASPECT: f32 = 1.42;
    pub const MOCK_MAX_WIDTH: f32 = 760.0;
    pub const MOCK_INSET_X: f32 = 8.0;
    pub const MOCK_INSET_TOP: f32 = 5.0;
    pub const MOCK_INSET_BOTTOM: f32 = 13.0;
}
pub mod setup_ink {
    use crate::color::Rgba;
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct SetupInk {
        pub canvas: Rgba,
        pub card: Rgba,
        pub card_border: Rgba,
        pub stage: Rgba,
        pub stage_border: Rgba,
        pub title: Rgba,
        pub subtitle: Rgba,
        pub steps: Rgba,
        pub label: Rgba,
        pub tile: Rgba,
        pub tile_lit: Rgba,
        pub tile_border: Rgba,
        pub tile_border_selected: Rgba,
        pub row: Rgba,
        pub row_subtitle: Rgba,
        pub primary: Rgba,
        pub primary_hover: Rgba,
        pub primary_text: Rgba,
        pub button: Rgba,
        pub button_hover: Rgba,
        pub outlined_hover: Rgba,
        pub outline_border: Rgba,
        pub outline_text: Rgba,
        pub icon_container: Rgba,
        pub progress_track: Rgba,
        pub progress_fill: Rgba,
        pub radio_on: Rgba,
        pub radio_border: Rgba,
        pub radio_fill: Rgba,
        pub glyph: Rgba,
        pub chosen: Rgba,
        pub success: Rgba,
        pub danger: Rgba,
        pub notice: Rgba,
        pub notice_border: Rgba,
        pub lift: Rgba,
        pub terminal: Rgba,
        pub terminal_border: Rgba,
        pub terminal_text: Rgba,
        pub terminal_dim: Rgba,
        pub terminal_prompt: Rgba,
    }
    pub const LIGHT: SetupInk = SetupInk {
        canvas: Rgba::hex(0xA0A5B1),
        card: Rgba::hex(0xF8FBFE),
        card_border: Rgba::hex(0xAFBFCF),
        stage: Rgba::hex(0xDFE8F1),
        stage_border: Rgba::hex(0xB1C0CF),
        title: Rgba::hex(0x101720),
        subtitle: Rgba::hex(0x151E29),
        steps: Rgba::hex(0x19212B),
        label: Rgba::hex(0x222D39),
        tile: Rgba::new(255, 255, 255, 0.2),
        tile_lit: Rgba::new(255, 255, 255, 0.32),
        tile_border: Rgba::new(255, 255, 255, 0.45),
        tile_border_selected: Rgba::new(255, 255, 255, 0.92),
        row: Rgba::hex(0xE2EAF2),
        row_subtitle: Rgba::new(23, 25, 29, 0.62),
        primary: Rgba::hex(0x17191D),
        primary_hover: Rgba::hex(0x2D3036),
        primary_text: Rgba::hex(0xFFFFFF),
        button: Rgba::new(23, 25, 29, 0.08),
        button_hover: Rgba::new(23, 25, 29, 0.12),
        outlined_hover: Rgba::new(255, 255, 255, 0.4),
        outline_border: Rgba::new(23, 25, 29, 0.22),
        outline_text: Rgba::new(23, 25, 29, 0.78),
        icon_container: Rgba::new(255, 255, 255, 0.42),
        progress_track: Rgba::new(16, 23, 32, 0.16),
        progress_fill: Rgba::hex(0x17191D),
        radio_on: Rgba::hex(0x17191D),
        radio_border: Rgba::new(23, 25, 29, 0.34),
        radio_fill: Rgba::new(255, 255, 255, 0.32),
        glyph: Rgba::new(23, 25, 29, 0.72),
        chosen: Rgba::new(255, 255, 255, 0.62),
        success: Rgba::hex(0x2B7A50),
        danger: Rgba::hex(0xA8232F),
        notice: Rgba::new(255, 251, 243, 0.9),
        notice_border: Rgba::hex(0xD9C39A),
        lift: Rgba::hex(0x0B1520),
        terminal: Rgba::hex(0x1C1D20),
        terminal_border: Rgba::hex(0x3A3C42),
        terminal_text: Rgba::hex(0xE8E9EC),
        terminal_dim: Rgba::hex(0x8D9099),
        terminal_prompt: Rgba::hex(0x9FD7B0),
    };
    pub const DARK: SetupInk = SetupInk {
        canvas: Rgba::hex(0x172434),
        card: Rgba::hex(0x253546),
        card_border: Rgba::hex(0x536679),
        stage: Rgba::hex(0x233345),
        stage_border: Rgba::hex(0x43586C),
        title: Rgba::hex(0xF4F8FC),
        subtitle: Rgba::hex(0xC2CFDA),
        steps: Rgba::hex(0xB9CEDF),
        label: Rgba::hex(0xCDDAE6),
        tile: Rgba::new(22, 38, 55, 0.78),
        tile_lit: Rgba::hex(0x344B62),
        tile_border: Rgba::hex(0x52657A),
        tile_border_selected: Rgba::hex(0xCBDFEF),
        row: Rgba::hex(0x28394A),
        row_subtitle: Rgba::hex(0xC2CFDA),
        primary: Rgba::hex(0xDFEBF5),
        primary_hover: Rgba::hex(0xFFFFFF),
        primary_text: Rgba::hex(0x17283A),
        button: Rgba::hex(0x324559),
        button_hover: Rgba::hex(0x40576B),
        outlined_hover: Rgba::hex(0x34485C),
        outline_border: Rgba::hex(0x677F93),
        outline_text: Rgba::hex(0xD8E3EC),
        icon_container: Rgba::hex(0x35495E),
        progress_track: Rgba::hex(0x54697C),
        progress_fill: Rgba::hex(0xD4E6F5),
        radio_on: Rgba::hex(0xE2EFF9),
        radio_border: Rgba::hex(0x8298AC),
        radio_fill: Rgba::hex(0x273A4C),
        glyph: Rgba::hex(0xCEDBE6),
        chosen: Rgba::hex(0x253546),
        success: Rgba::hex(0x86D9A5),
        danger: Rgba::hex(0xFF9AA5),
        notice: Rgba::new(22, 38, 55, 0.86),
        notice_border: Rgba::hex(0x6B5A3A),
        lift: Rgba::hex(0x000000),
        terminal: Rgba::hex(0x1C1D20),
        terminal_border: Rgba::hex(0x3A3C42),
        terminal_text: Rgba::hex(0xE8E9EC),
        terminal_dim: Rgba::hex(0x8D9099),
        terminal_prompt: Rgba::hex(0x9FD7B0),
    };
    /// The set for the appearance.
    pub const fn for_mode(dark: bool) -> &'static SetupInk {
        if dark { &DARK } else { &LIGHT }
    }
}
pub mod setup_layout {
    pub const FRAME: f32 = 1100.0;
    pub const COLUMN: f32 = 384.0;
    pub const COMPACT_COLUMN: f32 = 520.0;
    pub const GUTTER_MIN: f32 = 32.0;
    pub const GUTTER_MAX: f32 = 96.0;
    pub const GUTTER_SHARE: f32 = 0.065;
    pub const GAP_MIN: f32 = 44.0;
    pub const GAP_MAX: f32 = 104.0;
    pub const GAP_SHARE: f32 = 0.07;
    pub const TOP_MIN: f32 = 64.0;
    pub const BLOCK: f32 = 660.0;
    pub const BOTTOM: f32 = 48.0;
    pub const STAGE_MAX: f32 = 680.0;
    pub const COMPACT_STAGE: f32 = 190.0;
    pub const RAIL: f32 = 3.0;
    pub const RAIL_SEGMENT: f32 = 18.0;
    pub const RAIL_GAP: f32 = 4.0;
    pub const RAIL_LABEL_GAP: f32 = 12.0;
    pub const TITLE: f32 = 34.0;
    pub const TITLE_LINE: f32 = 40.0;
    pub const TITLE_TRACKING: f32 = -0.7;
    pub const COMPACT_TITLE: f32 = 28.0;
    pub const COMPACT_TITLE_LINE: f32 = 34.0;
    pub const COMPACT_TRACKING: f32 = -0.5;
    pub const BODY: f32 = 15.0;
    pub const BODY_LINE: f32 = 22.0;
    pub const HEADER_GAP: f32 = 22.0;
    pub const TITLE_GAP: f32 = 10.0;
    pub const ANSWERS_GAP: f32 = 26.0;
    pub const ACTIONS_GAP: f32 = 26.0;
    pub const OPTION_GAP: f32 = 8.0;
    pub const GROUP_GAP: f32 = 20.0;
    pub const LABEL_GAP: f32 = 8.0;
    pub const TILE: f32 = 44.0;
    pub const TILE_ICON: f32 = 20.0;
    pub const OPTION: f32 = 58.0;
    pub const CHECK: f32 = 18.0;
    pub const RADIO: f32 = 18.0;
    pub const RADIO_DOT: f32 = 7.0;
    pub const BUTTON: f32 = 38.0;
    pub const BUTTON_PAD: f32 = 22.0;
    pub const QUIET_PAD: f32 = 14.0;
    pub const FIELD: f32 = 96.0;
    pub const LINK_GAP: f32 = 18.0;
    pub const TERMINAL: f32 = 0.78;
    pub const SUMMARY_TITLE: f32 = 26.0;
    pub const SUMMARY_LINE: f32 = 32.0;
}
pub mod setup_mock {
    /// The still preview's placeholder shapes: a favicon's corner, a line
    /// of text drawn as a bar, the widths of a tab title, a heading and an
    /// address, and the window's edge.
    pub mod sketch {
        pub const MARK_RADIUS: f32 = 4.0;
        pub const LINE: f32 = 6.0;
        pub const LINE_RADIUS: f32 = 3.0;
        pub const TITLE_MAX: f32 = 90.0;
        pub const HEADING: f32 = 70.0;
        pub const ADDRESS: f32 = 110.0;
        pub const EDGE: f32 = 1.0;
    }
    pub mod canvas {
        pub const WIDTH: f32 = 860.0;
        pub const HEIGHT: f32 = 600.0;
    }
    pub const SIDEBAR: f32 = 196.0;
    pub mod row {
        pub const X: f32 = 6.0;
        pub const W: f32 = 184.0;
        pub const H: f32 = 38.0;
        pub const PITCH: f32 = 41.5;
        pub const TOP: f32 = 58.0;
        pub const TOP_WITH_FIELD: f32 = 98.0;
        pub const INSET: f32 = 9.0;
        pub const GAP: f32 = 7.5;
        pub const FAVICON: f32 = 16.0;
    }
    pub mod field {
        pub const X: f32 = 6.0;
        pub const Y: f32 = 46.0;
        pub const W: f32 = 184.0;
        pub const H: f32 = 36.0;
    }
    pub const TOOLBAR: f32 = 42.0;
    pub const CRUMB_X: f32 = 150.0;
    pub const CRUMB_X_TOP: f32 = 118.0;
    pub const CRUMB_TRAILING: f32 = 20.0;
    pub const CRUMB_H: f32 = 18.0;
    pub const CRUMB_TOP: f32 = 12.0;
    pub mod field_crumb {
        pub const X: f32 = 12.0;
        pub const Y: f32 = 9.0;
        pub const W: f32 = 160.0;
        pub const H: f32 = 18.0;
    }
    pub const STRIP: f32 = 42.0;
    pub mod chip {
        pub const X: f32 = 76.0;
        pub const W: f32 = 173.0;
        pub const GAP: f32 = 4.0;
        pub const TOP: f32 = 5.0;
        pub const H: f32 = 32.0;
    }
    pub mod lights {
        pub const X: f32 = 25.0;
        pub const TOOLBAR: f32 = 21.0;
        pub const FIELD: f32 = 24.0;
        pub const STRIP: f32 = 20.75;
        pub const SIZE: f32 = 12.0;
        pub const PITCH: f32 = 20.0;
    }
    pub const TOOLBAR_ICONS: [f32; 4] = [21.0, 56.0, 92.0, 127.0];
    pub const SIDEBAR_ICONS: [f32; 3] = [104.0, 139.0, 174.0];
    pub const TOP_ICONS: [f32; 3] = [21.0, 56.0, 92.0];
    pub const WINDOW_RADIUS: f32 = 14.0;
    pub const CARD_RADIUS: f32 = 10.0;
    pub const THIN_RADIUS: f32 = 6.0;
    pub const DEFAULT_FRAME: f32 = 8.0;
    pub mod page {
        pub const BAND: f32 = 58.0;
        pub const HERO: f32 = 150.0;
        pub const COLUMN: f32 = 600.0;
        pub const COLUMN_SHARE: f32 = 0.84;
        pub const SITE_SIZE: f32 = 17.0;
        pub const TITLE_SIZE: f32 = 22.0;
        pub const BODY_SIZE: f32 = 12.0;
        pub const CAPTION_SIZE: f32 = 11.0;
        pub const BODY_LINE: f32 = 17.0;
    }
    pub mod ntp {
        pub const BAR_TOP: f32 = 120.0;
        pub const BAR_MAX: f32 = 520.0;
        pub const BAR: f32 = 46.0;
        pub const BAR_RADIUS: f32 = 23.0;
        pub const TILE: f32 = 46.0;
        pub const TILE_RADIUS: f32 = 12.0;
        pub const FAVICON: f32 = 22.0;
    }
    pub mod suggestion {
        pub const HEIGHT: f32 = 36.0;
        pub const PAD_X: f32 = 10.0;
        pub const GAP: f32 = 10.0;
        pub const LIST_X: f32 = 8.0;
        pub const ICON: f32 = 13.0;
        pub const ICON_BOX: f32 = 18.0;
        pub const INPUT: f32 = 52.0;
        pub const INPUT_FIELD: f32 = 40.0;
    }
    pub mod panel {
        pub const RADIUS: f32 = 16.0;
        pub const FIELD_RADIUS: f32 = 12.0;
        pub const MAX_WIDTH: f32 = 560.0;
        pub const FIELD_MAX: f32 = 480.0;
    }
    pub mod keycap {
        pub const SIZE: f32 = 13.0;
        pub const PAD_X: f32 = 7.0;
        pub const HEIGHT: f32 = 22.0;
        pub const RADIUS: f32 = 6.0;
        pub const RIGHT: f32 = 22.0;
        pub const BOTTOM: f32 = 50.0;
    }
    pub mod pill {
        pub const HEIGHT: f32 = 32.0;
        pub const PAD_X: f32 = 12.0;
        pub const GAP: f32 = 8.0;
        pub const GLYPH: f32 = 14.0;
    }
    pub mod glyph {
        pub const NAV: f32 = 14.0;
        pub const NAV_BOX: f32 = 20.0;
    }
    pub mod pins {
        pub const TILE_H: f32 = 41.0;
        pub const GAP: f32 = 6.0;
        pub const COLUMNS: f32 = 4.0;
        pub const ICON: f32 = 18.0;
        pub const RULE: f32 = 9.0;
        pub const DASH: f32 = 3.0;
        pub const STRIP: f32 = 32.0;
        pub const STRIP_GAP: f32 = 2.0;
        pub const DOCK_PAD: f32 = 2.0;
        pub const STRIP_ICON: f32 = 15.0;
    }
    pub mod stage {
        pub const WIDTH: f32 = 420.0;
        pub const HEIGHT: f32 = 380.0;
        pub const PAD: f32 = 22.0;
        pub const TILES_TOP: f32 = 50.0;
        pub const TILE_H: f32 = 84.0;
        pub const TILE_GAP: f32 = 14.0;
        pub const TILE_COUNT: f32 = 3.0;
        pub const TILE_RADIUS: f32 = 18.0;
        pub const TILE_ICON: f32 = 30.0;
        pub const FIELD_TOP: f32 = 156.0;
        pub const FIELD_H: f32 = 52.0;
        pub const FIELD_RADIUS: f32 = 16.0;
        pub const BUTTONS_TOP: f32 = 232.0;
        pub const BUTTON: f32 = 50.0;
        pub const BUTTON_GAP: f32 = 12.0;
        pub const FAVICON: f32 = 20.0;
        pub const GLYPH: f32 = 17.0;
        pub const GLYPH_BOX: f32 = 22.0;
        pub const PAINT_ASPECT: f32 = 1.6;
        pub const PAINT_ZOOM: f32 = 1.25;
        pub const LABEL: f32 = 17.0;
        pub const LIGHTS_X: f32 = 29.0;
        pub const LIGHTS_Y: f32 = 24.0;
    }
    pub mod shadow_window {
        pub const RADIUS: f32 = 22.0;
        pub const OFFSET_Y: f32 = 10.0;
        pub const DARK: f32 = 0.55;
        pub const LIGHT: f32 = 0.22;
    }
    pub mod shadow_float {
        pub const RADIUS: f32 = 18.0;
        pub const OFFSET_Y: f32 = 6.0;
        pub const DARK: f32 = 0.5;
        pub const LIGHT: f32 = 0.18;
    }
}
pub mod setup_mock_ink {
    #[allow(unused_imports)]
    use crate::color::Rgba;
    pub mod tabs {
        #[allow(unused_imports)]
        use crate::color::Rgba;
        pub const NOTES: Rgba = Rgba::hex(0x4E8A5B);
        pub const MAIL: Rgba = Rgba::hex(0x3A7BEA);
        pub const MAPS: Rgba = Rgba::hex(0xE8664A);
        pub const DOCS: Rgba = Rgba::hex(0x7C6BD6);
        pub const MUSIC: Rgba = Rgba::hex(0xE0457B);
        pub const COOKING: Rgba = Rgba::hex(0xE3A21A);
        pub const CODE: Rgba = Rgba::hex(0x24292F);
        pub const NEW_TAB: Rgba = Rgba::hex(0x8E8E93);
        pub const BLANK: Rgba = Rgba::hex(0xA1A1A6);
    }
    pub const GLYPH_ON_TINT: Rgba = Rgba::hex(0xFFFFFF);
    pub const LIGHTS_RIM: Rgba = Rgba::new(0, 0, 0, 0.14);
    pub mod window_edge {
        #[allow(unused_imports)]
        use crate::color::Rgba;
        pub const DARK: Rgba = Rgba::new(255, 255, 255, 0.18);
        pub const LIGHT: Rgba = Rgba::new(0, 0, 0, 0.16);
    }
    pub const SHADOW: Rgba = Rgba::hex(0x000000);
    pub const MOON: Rgba = Rgba::hex(0xC7CCE6);
    pub const SUN: Rgba = Rgba::hex(0xE3A21A);
    pub const CURSOR: Rgba = Rgba::hex(0x111111);
    pub const CURSOR_RIM: Rgba = Rgba::hex(0xFFFFFF);
    pub mod desktop {
        #[allow(unused_imports)]
        use crate::color::Rgba;
        pub const LIGHT: [Rgba; 2] = [Rgba::hex(0xD9DCE4), Rgba::hex(0xC4C9D6)];
        pub const DARK: [Rgba; 2] = [Rgba::hex(0x1C1D22), Rgba::hex(0x2B2D35)];
    }
    pub mod band {
        #[allow(unused_imports)]
        use crate::color::Rgba;
        pub const NOTES: [Rgba; 2] = [Rgba::hex(0xE6EEE3), Rgba::hex(0x1E2722)];
        pub const TRIP: [Rgba; 2] = [Rgba::hex(0xE5ECF6), Rgba::hex(0x1C2330)];
    }
    pub mod stage {
        use crate::color::Rgba;
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Stage {
            pub ink: Rgba,
            pub classic: Rgba,
            pub classic_edge: Rgba,
        }
        pub const LIGHT: Stage =
            Stage { ink: Rgba::hex(0x1D1D1F), classic: Rgba::hex(0xF4F4F2), classic_edge: Rgba::new(0, 0, 0, 0.1) };
        pub const DARK: Stage =
            Stage { ink: Rgba::hex(0xFFFFFF), classic: Rgba::hex(0x2E2B2A), classic_edge: Rgba::new(255, 255, 255, 0.1) };
        /// The set for the appearance.
        pub const fn for_mode(dark: bool) -> &'static Stage {
            if dark { &DARK } else { &LIGHT }
        }
    }
}
pub mod setup_paper {
    use crate::color::Rgba;
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct SetupPaper {
        pub canvas: Rgba,
        pub stage: Rgba,
        pub card: Rgba,
        pub progress: Rgba,
        pub chrome: Rgba,
        pub stock: Rgba,
    }
    pub const LIGHT: SetupPaper = SetupPaper {
        canvas: Rgba::hex(0xA0A5B1),
        stage: Rgba::hex(0xDFE8F1),
        card: Rgba::hex(0xF8FBFE),
        progress: Rgba::hex(0x17191D),
        chrome: Rgba::hex(0xDCE7E6),
        stock: Rgba::hex(0xEFF3F2),
    };
    pub const DARK: SetupPaper = SetupPaper {
        canvas: Rgba::hex(0x172434),
        stage: Rgba::hex(0x233345),
        card: Rgba::hex(0x253546),
        progress: Rgba::hex(0xD4E6F5),
        chrome: Rgba::hex(0x344344),
        stock: Rgba::hex(0x2B3637),
    };
    /// The set for the appearance.
    pub const fn for_mode(dark: bool) -> &'static SetupPaper {
        if dark { &DARK } else { &LIGHT }
    }
}
pub mod setup_typeface {
    pub const FONT_FAMILY: &str = "IBM Plex Mono";
    pub const FONT_WEIGHT: f32 = 500.0;
}
/// Native layer shadows; the colour is the `shadow_color` role.
pub mod shadow {
    /// A shadow's strength, blur and drop.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Shadow {
        pub opacity: f32,
        pub radius: f32,
        pub offset_y: f32,
    }
    pub const NONE: Shadow = Shadow { opacity: 0.0, radius: 0.0, offset_y: 0.0 };
    pub const CARD: Shadow = Shadow { opacity: 0.1, radius: 12.0, offset_y: 4.0 };
    pub const TAB: Shadow = Shadow { opacity: 0.12, radius: 2.0, offset_y: 1.0 };
    pub const TAB_GLOW: Shadow = Shadow { opacity: 0.14, radius: 12.0, offset_y: 0.0 };
    pub const POPOVER: Shadow = Shadow { opacity: 0.17, radius: 22.0, offset_y: 12.0 };
    pub const MENU: Shadow = Shadow { opacity: 0.16, radius: 18.0, offset_y: 8.0 };
    pub const DIALOG: Shadow = Shadow { opacity: 0.3, radius: 36.0, offset_y: 20.0 };
}
pub mod snowfield_art {
    #[allow(unused_imports)]
    use crate::color::Rgba;
    pub const WORDMARK: Rgba = Rgba::hex(0xFFFFFF);
    pub const CUE: Rgba = Rgba::hex(0xFFF3E4);
    pub const CUE_LINE: Rgba = Rgba::hex(0xE9D3BA);
    pub const MEASURE: f32 = 1160.0;
    pub const COPY_WIDTH: f32 = 380.0;
    pub const SECTION_INSET: f32 = 58.0;
    pub const RULE: f32 = 35.0;
    pub const TITLE: f32 = 62.0;
    pub const TITLE_LINE: f32 = 68.0;
    pub const COMPACT_TITLE: f32 = 37.0;
    pub const COMPACT_LINE: f32 = 43.0;
    pub const TITLE_TRACKING: f32 = -2.2;
    pub const COMPACT_TRACKING: f32 = -1.4;
    pub const INTRO_TITLE: f32 = 56.0;
    pub const INTRO_LINE: f32 = 64.0;
    pub const BODY_LINE: f32 = 23.0;
}
pub mod space {
    pub const NONE: f32 = 0.0;
    pub const HAIR: f32 = 2.0;
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
    pub const HUGE: f32 = 48.0;
}
pub const TRAFFIC_LIGHT_COLORS: [Rgba; 3] = [Rgba::hex(0xFF605C), Rgba::hex(0xFFBD44), Rgba::hex(0x00CA4E)];

/// The new tab page's backdrop: two slow colour fields and a grain tile.
pub mod start_backdrop {
    /// Where a colour field's centre sits (a share of the page plus points),
    /// its size, and how far it drifts.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Field {
        pub x: f32,
        pub dx: f32,
        pub y: f32,
        pub dy: f32,
        pub width: f32,
        pub height: f32,
        pub drift_x: f32,
        pub drift_y: f32,
    }
    pub const FIELDS: [Field; 2] = [
        Field { x: 0.1, dx: 220.0, y: 0.14, dy: 160.0, width: 640.0, height: 520.0, drift_x: 50.0, drift_y: 24.0 },
        Field { x: 0.94, dx: -200.0, y: 0.4, dy: 180.0, width: 600.0, height: 560.0, drift_x: -40.0, drift_y: -30.0 },
    ];
    /// How much a field grows at the far end of its drift.
    pub const GROWTH: f32 = 1.05;
    pub const GRAIN_TILE: f32 = 256.0;
    pub const GRAIN_OPACITY: f32 = 0.05;
}

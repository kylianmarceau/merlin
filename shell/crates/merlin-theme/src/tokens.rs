//! Every size, radius, typeface value and fixed colour the shell draws with,
//! ported from `tokens.ts`. This and `palette.rs` are the only places
//! colour and size literals may appear in the shell (see
//! `tests/conventions.rs`); features name a token, never a value.
//! `DESIGN.md` describes how they are used.
#![allow(clippy::excessive_precision, clippy::approx_constant)]

use crate::color::Rgba;

pub mod address_panel;
pub mod colour_panel;
pub mod keycap;
pub mod merlin98;
pub mod new_tab;
pub mod page_controls;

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
    /// The sidebar folded to a column of icons, with room for the window's
    /// buttons.
    pub const RAIL: f32 = 78.0;
    /// A group's chip there, with its number of tabs in it.
    pub const RAIL_CHIP: f32 = 20.0;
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
    pub const STRIP_PIN_RING: f32 = 2.0;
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
    pub const UNREAD_BADGE: f32 = 13.0;
    pub const UNREAD_BADGE_TYPE: f32 = 9.0;
    pub const UNREAD_BADGE_INSET: f32 = 3.0;
    pub const SWIPE_CHIP: f32 = 40.0;
    pub const SWIPE_REACH: f32 = 56.0;
    pub const CONTROL: f32 = 28.0;
    pub const CONTROL_LARGE: f32 = 34.0;
    /// Where the toolbar's address field and the buttons over it at the end
    /// of the tabs stop, from the page card's edge.
    pub const TOOLBAR_END: f32 = 6.0;
    /// A button in the pill at the end of the tabs along the top.
    pub const PILL_BUTTON: f32 = 30.0;
    /// The Downloads arrow and the circle, or progress ring, around it.
    pub const DOWNLOAD_MARK: f32 = 17.0;
    /// The least the sidebar header leaves a Space's title beside its buttons.
    pub const SPACE_TITLE_MIN: f32 = 56.0;
    pub const BUTTON: f32 = 30.0;
    pub const ROW: f32 = 30.0;
    pub const TAB_ROW: f32 = 36.0;
    pub const TAB_ROW_RIM: f32 = 0.65;
    pub const ADDRESS: f32 = 36.0;
    pub const FAVOURITE: f32 = 45.0;
    pub const FAVOURITE_RIM: f32 = 0.85;
    pub const FAVOURITE_RING: f32 = 1.7;
    pub const FAVOURITE_SMALL: f32 = 28.0;
    pub const SPACE_BUTTON: f32 = 22.0;
    pub const SPACE_SLIDE: f32 = 36.0;
    pub const SIDEBAR_INSET: f32 = 6.0;
    pub const SIDEBAR_LIST_INSET: f32 = 9.0;
    pub const TAB_ROW_GAP: f32 = 4.0;
    pub const TAB_ROW_INSET: f32 = 9.0;
    pub const TAB_ROW_TITLE_GAP: f32 = 7.0;
    /// The pill that leads back to the selected tab, over the list's edge.
    /// A short message over the page.
    pub const MESSAGE: f32 = 36.0;
    /// A note over the page, or the bar for hiding parts of it.
    pub const NOTE: f32 = 40.0;
    /// The address of the link under the pointer: its most, and its height.
    pub const LINK_PILL: f32 = 460.0;
    pub const LINK_PILL_TALL: f32 = 28.0;
    /// Room for a page's size in per cent, between the steps either way.
    pub const ZOOM_SIZE: f32 = 48.0;
    /// The line where something dropped on a list would go.
    pub const INSERTION: f32 = 2.0;
    pub const TAB_PILL: f32 = 28.0;
    pub const TAB_PILL_WIDTH: f32 = 53.0;
    pub const TAB_PILL_INSET: f32 = 6.0;
    /// Room left past a row scrolled back into view.
    pub const REVEAL_MARGIN: f32 = 8.0;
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
    /// Keep the tip clear of the active control's border and hover fill.
    pub const ARROW_GAP: f32 = 5.0;
    pub const POPOVER_MARGIN: f32 = 8.0;
    pub const PANEL_ROW_INSET: f32 = 6.0;
    pub const PANEL_ROW_PADDING: f32 = 10.0;
    pub const PANEL_ICON_GAP: f32 = 10.0;
    pub const PANEL_ROW: f32 = 32.0;
    pub const PANEL_HEADER: f32 = 24.0;
    pub const PANEL_SEPARATOR_GAP: f32 = 5.0;
    pub const DOWNLOAD_ROW: f32 = 40.0;
    pub const FILE_ICON: f32 = 24.0;
    /// The tick on a file that has just arrived.
    pub const ARRIVED_MARK: f32 = 13.0;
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
    /// The row of controls the sidebar's player opens above its title.
    pub const PLAYER_CONTROLS: f32 = 36.0;
    /// The link a preview grows out of, about where it was clicked.
    pub const PEEK_LINK: (f32, f32) = (120.0, 20.0);
    pub const TOOLTIP: f32 = 280.0;
    pub const HOVER_CARD: f32 = 260.0;
    pub const EDGE_STRIP: f32 = 3.0;
    pub const EDGE_STRIP_WIDE: f32 = 8.0;
    /// How far the tabs out of the window's edge shade the page.
    pub const TABS_SHADE: f32 = 18.0;
    /// The room Keep Open needs to show its name.
    pub const KEEP_OPEN: f32 = 104.0;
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
    /// What the new tab page keeps free over its field for a mark.
    pub const START_MARK: f32 = 79.0;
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
    /// How much white the pointer brings to a chosen tile, and a tile that
    /// says something it can't change.
    pub const TILE_LIT: f32 = 0.08;
    pub const TILE_QUIET: f32 = 0.62;
    pub const GROUP_WASH: f32 = 0.16;
    pub const SLEEPING: f32 = 0.5;
    /// The greys a sleeping tab's icon keeps to, from its darkest to its
    /// lightest: never so near the tabs' own shade that it is lost there.
    pub const SLEEPING_GREYS: (f32, f32) = (0.15, 0.6);
    pub const SLEEPING_GREYS_DARK: (f32, f32) = (0.45, 0.95);
    /// The tabs out of the window's edge shading the page.
    pub const TABS_SHADE: f32 = 0.22;
    pub const TABS_SHADE_DARK: f32 = 0.55;
}
pub mod radius {
    pub const NONE: f32 = 0.0;
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 6.0;
    pub const CONTROL: f32 = 8.0;
    pub const ROW: f32 = 9.0;
    pub const FIELD: f32 = 10.0;
    /// The toolbar's address field: round at its ends.
    pub const ADDRESS: f32 = 17.0;
    pub const TILE: f32 = 10.0;
    pub const TAB: f32 = 10.0;
    pub const SIDEBAR_TAB: f32 = 13.0;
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
    /// The custom colour picker's wheel.
    pub const COLOUR_WHEEL: f32 = 134.0;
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
    pub const SAMPLE: f32 = 124.0;
    pub const SAMPLE_SIDEBAR: f32 = 92.0;
    pub const MINI_WINDOW: f32 = 45.0;
    pub const MINI_HEIGHT: f32 = 41.0;
    pub const MATERIAL: f32 = 41.0;
    pub const CLOSE: f32 = 14.0;
    pub const ARROW: f32 = 16.0;
    pub const ARROW_BUTTON: f32 = 35.0;
    pub const SWITCH_WIDTH: f32 = 36.0;
    pub const SWITCH_HEIGHT: f32 = 20.0;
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
    /// Soft ambient shadow followed by a tighter contact shadow.
    pub const GLASS: [Shadow; 2] =
        [Shadow { opacity: 0.10, radius: 8.0, offset_y: 2.0 }, Shadow { opacity: 0.08, radius: 2.0, offset_y: 1.0 }];
    pub const GLASS_PANEL_SCALE: f32 = 1.25;
    pub const GLASS_CONTROL_SCALE: f32 = 0.5;
    pub const CARD: Shadow = Shadow { opacity: 0.1, radius: 12.0, offset_y: 4.0 };
    pub const TAB: Shadow = Shadow { opacity: 0.12, radius: 2.0, offset_y: 1.0 };
    pub const SIDEBAR_TAB_GLOW: Shadow = Shadow { opacity: 0.15, radius: 15.0, offset_y: 0.5 };
    pub const TAB_GLOW: Shadow = Shadow { opacity: 0.14, radius: 12.0, offset_y: 0.0 };
    pub const FAVOURITE: Shadow = Shadow { opacity: 0.065, radius: 1.0, offset_y: 0.5 };
    pub const FAVOURITE_GLINT: Shadow = Shadow { opacity: 0.13, radius: 1.6, offset_y: 1.15 };
    pub const FAVOURITE_GLOW: Shadow = Shadow { opacity: 0.16, radius: 8.0, offset_y: 1.0 };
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

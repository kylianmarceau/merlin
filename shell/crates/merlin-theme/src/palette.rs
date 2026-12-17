//! The shell's colour roles (`tokens.ts`): features name a role, never a
//! value. Light keeps sage-tinted neutrals; dark uses an achromatic ramp.
//! Each workspace colour (accent) has its own shades for both.

use std::sync::OnceLock;

use merlin_protocol::vocabulary::AppearanceAccent as Accent;

use crate::color::{Rgba, c};

/// Light or dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Light,
    Dark,
}

impl Mode {
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

/// The light ramp, tinted towards sage.
pub fn ink(step: u16) -> Rgba {
    c(match step {
        0 => "#FFFFFF",
        25 => "#FBFCFB",
        50 => "#F6F8F6",
        75 => "#F1F3F1",
        100 => "#EAEEEB",
        150 => "#E1E6E2",
        300 => "#B8C0BA",
        400 => "#979F99",
        500 => "#767E78",
        600 => "#5A615C",
        700 => "#434944",
        800 => "#2E332F",
        900 => "#1F2421",
        1000 => "#000000",
        _ => panic!("no ink {step}"),
    })
}

/// The dark ramp, achromatic.
pub fn dark_ink(step: u16) -> Rgba {
    c(match step {
        0 => "#FFFFFF",
        25 => "#FCFCFC",
        50 => "#F7F7F7",
        100 => "#EDEDED",
        150 => "#E5E5E5",
        200 => "#D6D6D6",
        300 => "#BDBDBD",
        400 => "#9C9C9C",
        500 => "#828282",
        700 => "#474747",
        800 => "#303030",
        850 => "#262626",
        900 => "#202020",
        925 => "#181818",
        950 => "#131313",
        _ => panic!("no dark ink {step}"),
    })
}

/// One workspace colour in one appearance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shades {
    pub base: Rgba,
    pub hover: Rgba,
    pub pressed: Rgba,
    pub soft: Rgba,
    pub soft_text: Rgba,
    pub ring: Rgba,
    /// Light only: the shell's tint.
    pub shell: Option<Rgba>,
    pub swatch: Rgba,
}

/// A workspace colour: its name in Settings and its shades.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub label: &'static str,
    pub light: Shades,
    pub dark: Shades,
}

impl Scale {
    pub const fn shades(&self, mode: Mode) -> &Shades {
        match mode {
            Mode::Light => &self.light,
            Mode::Dark => &self.dark,
        }
    }
}

/// The workspace colours in the order Settings shows them. Saved
/// appearances keep the original IDs: Sage is `fern`, Ember is `iris`.
pub const ACCENTS: [Accent; 10] = [
    Accent::Graphite,
    Accent::Fern,
    Accent::Ocean,
    Accent::Iris,
    Accent::Gold,
    Accent::Teal,
    Accent::Indigo,
    Accent::Lavender,
    Accent::Rose,
    Accent::Ruby,
];

fn build_scale(accent: Accent) -> Scale {
    match accent {
        Accent::Graphite => Scale {
            label: "Graphite",
            light: Shades {
                base: c("#555555"),
                hover: c("#484848"),
                pressed: c("#3A3A3A"),
                soft: c("#E9E9E9"),
                soft_text: c("#414141"),
                ring: c("#818181"),
                shell: Some(c("rgba(228, 228, 228, 0.84)")),
                swatch: c("#C8C8C8"),
            },
            dark: Shades {
                base: c("#C3C3C3"),
                hover: c("#D5D5D5"),
                pressed: c("#AAAAAA"),
                soft: c("#333333"),
                soft_text: c("#E1E1E1"),
                ring: c("#8E8E8E"),
                shell: None,
                swatch: c("#575757"),
            },
        },
        Accent::Fern => Scale {
            label: "Sage",
            light: Shades {
                base: c("#2F6B58"),
                hover: c("#285D4C"),
                pressed: c("#214E40"),
                soft: c("#E2EEE8"),
                soft_text: c("#24544A"),
                ring: c("#7FB39E"),
                shell: Some(c("rgba(222, 232, 225, 0.84)")),
                swatch: c("#B8D4C3"),
            },
            dark: Shades {
                base: c("#86C5A9"),
                hover: c("#9DD3BA"),
                pressed: c("#72B497"),
                soft: c("#1C3329"),
                soft_text: c("#BFE3D1"),
                ring: c("#4F8F75"),
                shell: None,
                swatch: c("#3C5A4C"),
            },
        },
        Accent::Ocean => Scale {
            label: "Ocean",
            light: Shades {
                base: c("#1F6688"),
                hover: c("#1A5875"),
                pressed: c("#154A62"),
                soft: c("#DDEBF3"),
                soft_text: c("#164E69"),
                ring: c("#74AFCB"),
                shell: Some(c("rgba(219, 231, 239, 0.84)")),
                swatch: c("#9FD0EA"),
            },
            dark: Shades {
                base: c("#79BCDD"),
                hover: c("#93CAE5"),
                pressed: c("#62AACF"),
                soft: c("#16303D"),
                soft_text: c("#B5DDF0"),
                ring: c("#4A8AAA"),
                shell: None,
                swatch: c("#2F5266"),
            },
        },
        Accent::Iris => Scale {
            label: "Ember",
            light: Shades {
                base: c("#A4532E"),
                hover: c("#8F4727"),
                pressed: c("#7A3C21"),
                soft: c("#F5E4DA"),
                soft_text: c("#7E3E20"),
                ring: c("#D69A7B"),
                shell: Some(c("rgba(240, 229, 220, 0.84)")),
                swatch: c("#F6B49A"),
            },
            dark: Shades {
                base: c("#E59A72"),
                hover: c("#ECAD8B"),
                pressed: c("#D9875D"),
                soft: c("#3A2419"),
                soft_text: c("#F5CDB7"),
                ring: c("#B36D4B"),
                shell: None,
                swatch: c("#6B4232"),
            },
        },
        Accent::Gold => Scale {
            label: "Gold",
            light: Shades {
                base: c("#795400"),
                hover: c("#694800"),
                pressed: c("#593D00"),
                soft: c("#F6EBD1"),
                soft_text: c("#634600"),
                ring: c("#AE801B"),
                shell: Some(c("rgba(244, 235, 214, 0.84)")),
                swatch: c("#EDCF80"),
            },
            dark: Shades {
                base: c("#E9BE62"),
                hover: c("#F0CE82"),
                pressed: c("#D7AC4E"),
                soft: c("#392D17"),
                soft_text: c("#F6DEA5"),
                ring: c("#C0943D"),
                shell: None,
                swatch: c("#635022"),
            },
        },
        Accent::Teal => Scale {
            label: "Teal",
            light: Shades {
                base: c("#006765"),
                hover: c("#005856"),
                pressed: c("#004A48"),
                soft: c("#DCEFEB"),
                soft_text: c("#00504E"),
                ring: c("#45958F"),
                shell: Some(c("rgba(216, 235, 232, 0.84)")),
                swatch: c("#9DD8CF"),
            },
            dark: Shades {
                base: c("#68CDBF"),
                hover: c("#8FDACE"),
                pressed: c("#54B9AA"),
                soft: c("#163531"),
                soft_text: c("#AAE6DD"),
                ring: c("#52A69A"),
                shell: None,
                swatch: c("#2C6259"),
            },
        },
        Accent::Indigo => Scale {
            label: "Indigo",
            light: Shades {
                base: c("#414CA2"),
                hover: c("#37408C"),
                pressed: c("#2D3576"),
                soft: c("#E6E9F9"),
                soft_text: c("#353D83"),
                ring: c("#7F89CB"),
                shell: Some(c("rgba(224, 228, 245, 0.84)")),
                swatch: c("#B5BFF1"),
            },
            dark: Shades {
                base: c("#A5ADF8"),
                hover: c("#BDC3FC"),
                pressed: c("#8E99EC"),
                soft: c("#292D49"),
                soft_text: c("#D0D4FA"),
                ring: c("#828CD3"),
                shell: None,
                swatch: c("#424974"),
            },
        },
        Accent::Lavender => Scale {
            label: "Lavender",
            light: Shades {
                base: c("#70449B"),
                hover: c("#603985"),
                pressed: c("#502F70"),
                soft: c("#EFE6F7"),
                soft_text: c("#5C367F"),
                ring: c("#9D78BF"),
                shell: Some(c("rgba(234, 224, 242, 0.84)")),
                swatch: c("#D9BAED"),
            },
            dark: Shades {
                base: c("#C7A3EF"),
                hover: c("#D8BCF5"),
                pressed: c("#B68DDD"),
                soft: c("#362843"),
                soft_text: c("#E7D0F8"),
                ring: c("#A781CA"),
                shell: None,
                swatch: c("#584068"),
            },
        },
        Accent::Rose => Scale {
            label: "Rose",
            light: Shades {
                base: c("#98416C"),
                hover: c("#84365D"),
                pressed: c("#702C4E"),
                soft: c("#F7E5EE"),
                soft_text: c("#793255"),
                ring: c("#BB749B"),
                shell: Some(c("rgba(244, 224, 235, 0.84)")),
                swatch: c("#ECB2D2"),
            },
            dark: Shades {
                base: c("#E8A0CA"),
                hover: c("#F2B9DB"),
                pressed: c("#D78AB7"),
                soft: c("#402636"),
                soft_text: c("#F5CDE6"),
                ring: c("#C678A7"),
                shell: None,
                swatch: c("#633D55"),
            },
        },
        Accent::Ruby => Scale {
            label: "Ruby",
            light: Shades {
                base: c("#A13749"),
                hover: c("#8B2E3E"),
                pressed: c("#752633"),
                soft: c("#F8E5E8"),
                soft_text: c("#812C3A"),
                ring: c("#C86D7C"),
                shell: Some(c("rgba(245, 224, 226, 0.84)")),
                swatch: c("#EDADB5"),
            },
            dark: Shades {
                base: c("#F299A8"),
                hover: c("#F7B1BD"),
                pressed: c("#E78394"),
                soft: c("#43252C"),
                soft_text: c("#F9CBD3"),
                ring: c("#D07888"),
                shell: None,
                swatch: c("#6B3B45"),
            },
        },
    }
}

/// A workspace colour's shades.
pub fn scale(accent: Accent) -> &'static Scale {
    static SCALES: OnceLock<Vec<Scale>> = OnceLock::new();
    let scales = SCALES.get_or_init(|| ACCENTS.iter().map(|a| build_scale(*a)).collect());
    let index = ACCENTS.iter().position(|a| *a == accent).expect("every accent has a scale");
    &scales[index]
}

/// The name Settings shows.
pub fn accent_label(accent: Accent) -> &'static str {
    scale(accent).label
}

/// The colours a workspace swatch shows: (fill, accent).
pub fn accent_swatch(mode: Mode, accent: Accent) -> (Rgba, Rgba) {
    let a = scale(accent).shades(mode);
    (a.swatch, a.base)
}

/// The small window drawn on a colour-scheme choice: (shell, bar, card).
pub fn theme_preview(mode: Mode, accent: Accent) -> (Rgba, Rgba, Rgba) {
    match mode {
        Mode::Light => (scale(accent).light.soft, c("rgba(255, 255, 255, 0.75)"), ink(0)),
        Mode::Dark => (dark_ink(925), dark_ink(700), dark_ink(850)),
    }
}

pub(crate) fn with_alpha(color: Rgba, alpha: f64) -> Rgba {
    color.with_alpha(alpha as f32)
}

macro_rules! palette_roles {
    ($( $(#[$meta:meta])* $field:ident / $variant:ident = $name:literal, )*) => {
        /// Every colour role, for one appearance and workspace colour.
        #[derive(Clone, Debug, PartialEq)]
        pub struct Palette {
            $( $(#[$meta])* pub $field: Rgba, )*
        }

        /// A role, for patching a palette (site colours) and naming one in tests.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Role {
            $( $(#[$meta])* $variant, )*
        }

        impl Role {
            pub const ALL: &'static [Role] = &[$( Role::$variant, )*];

            /// The React shell's name for the role.
            pub const fn name(self) -> &'static str {
                match self {
                    $( Role::$variant => $name, )*
                }
            }

            pub fn parse(name: &str) -> Option<Self> {
                match name {
                    $( $name => Some(Role::$variant), )*
                    _ => None,
                }
            }
        }

        impl Palette {
            pub const fn get(&self, role: Role) -> Rgba {
                match role {
                    $( Role::$variant => self.$field, )*
                }
            }

            pub fn set(&mut self, role: Role, color: Rgba) {
                match role {
                    $( Role::$variant => self.$field = color, )*
                }
            }
        }
    };
}

palette_roles! {
    window_background / WindowBackground = "windowBackground",
    shell_tint / ShellTint = "shellTint",
    sidebar_tint / SidebarTint = "sidebarTint",
    sidebar_fallback / SidebarFallback = "sidebarFallback",
    /// Over the shell while the window isn't in front: it turns more opaque and a little lighter, as Dia's and macOS sidebars do.
    shell_inactive / ShellInactive = "shellInactive",
    sidebar_rule / SidebarRule = "sidebarRule",
    content_background / ContentBackground = "contentBackground",
    content_border / ContentBorder = "contentBorder",
    toolbar_background / ToolbarBackground = "toolbarBackground",
    toolbar_divider / ToolbarDivider = "toolbarDivider",
    titlebar_background / TitlebarBackground = "titlebarBackground",
    start_background / StartBackground = "startBackground",
    /// The new tab page's breathing area light.
    area_light / AreaLight = "areaLight",
    text_primary / TextPrimary = "textPrimary",
    text_secondary / TextSecondary = "textSecondary",
    text_tertiary / TextTertiary = "textTertiary",
    text_disabled / TextDisabled = "textDisabled",
    text_inverse / TextInverse = "textInverse",
    text_on_accent / TextOnAccent = "textOnAccent",
    text_accent / TextAccent = "textAccent",
    text_link / TextLink = "textLink",
    text_danger / TextDanger = "textDanger",
    text_warning / TextWarning = "textWarning",
    text_success / TextSuccess = "textSuccess",
    icon_primary / IconPrimary = "iconPrimary",
    icon_secondary / IconSecondary = "iconSecondary",
    icon_disabled / IconDisabled = "iconDisabled",
    fill_hover / FillHover = "fillHover",
    fill_pressed / FillPressed = "fillPressed",
    fill_selected / FillSelected = "fillSelected",
    fill_selected_strong / FillSelectedStrong = "fillSelectedStrong",
    fill_control / FillControl = "fillControl",
    fill_control_hover / FillControlHover = "fillControlHover",
    fill_control_pressed / FillControlPressed = "fillControlPressed",
    fill_field / FillField = "fillField",
    fill_field_hover / FillFieldHover = "fillFieldHover",
    fill_field_focus / FillFieldFocus = "fillFieldFocus",
    fill_track / FillTrack = "fillTrack",
    fill_thumb / FillThumb = "fillThumb",
    fill_badge / FillBadge = "fillBadge",
    fill_transparent / FillTransparent = "fillTransparent",
    fill_shell_hover / FillShellHover = "fillShellHover",
    fill_shell_control / FillShellControl = "fillShellControl",
    fill_shell_control_active / FillShellControlActive = "fillShellControlActive",
    fill_shell_group / FillShellGroup = "fillShellGroup",
    button_primary / ButtonPrimary = "buttonPrimary",
    button_primary_hover / ButtonPrimaryHover = "buttonPrimaryHover",
    button_primary_pressed / ButtonPrimaryPressed = "buttonPrimaryPressed",
    text_on_primary / TextOnPrimary = "textOnPrimary",
    round_fill / RoundFill = "roundFill",
    round_glyph / RoundGlyph = "roundGlyph",
    round_soft / RoundSoft = "roundSoft",
    round_soft_glyph / RoundSoftGlyph = "roundSoftGlyph",
    accent / Accent = "accent",
    accent_hover / AccentHover = "accentHover",
    accent_pressed / AccentPressed = "accentPressed",
    accent_soft / AccentSoft = "accentSoft",
    accent_soft_text / AccentSoftText = "accentSoftText",
    focus_ring / FocusRing = "focusRing",
    text_selection / TextSelection = "textSelection",
    border_subtle / BorderSubtle = "borderSubtle",
    border_default / BorderDefault = "borderDefault",
    border_strong / BorderStrong = "borderStrong",
    border_field / BorderField = "borderField",
    border_focus / BorderFocus = "borderFocus",
    border_glass / BorderGlass = "borderGlass",
    surface_popover / SurfacePopover = "surfacePopover",
    surface_menu / SurfaceMenu = "surfaceMenu",
    surface_solid / SurfaceSolid = "surfaceSolid",
    surface_popover_solid / SurfacePopoverSolid = "surfacePopoverSolid",
    row_hover / RowHover = "rowHover",
    row_pressed / RowPressed = "rowPressed",
    surface_dialog / SurfaceDialog = "surfaceDialog",
    surface_sheet / SurfaceSheet = "surfaceSheet",
    surface_sheet_nav / SurfaceSheetNav = "surfaceSheetNav",
    surface_sheet_body / SurfaceSheetBody = "surfaceSheetBody",
    surface_palette / SurfacePalette = "surfacePalette",
    /// The new tab page's frosted search card, over the blur of the colour behind it.
    surface_start_card / SurfaceStartCard = "surfaceStartCard",
    surface_card / SurfaceCard = "surfaceCard",
    surface_card_hover / SurfaceCardHover = "surfaceCardHover",
    surface_inset / SurfaceInset = "surfaceInset",
    surface_border / SurfaceBorder = "surfaceBorder",
    scrim / Scrim = "scrim",
    danger / Danger = "danger",
    danger_hover / DangerHover = "dangerHover",
    danger_soft / DangerSoft = "dangerSoft",
    warning / Warning = "warning",
    warning_soft / WarningSoft = "warningSoft",
    success / Success = "success",
    success_soft / SuccessSoft = "successSoft",
    unread_badge / UnreadBadge = "unreadBadge",
    text_on_unread / TextOnUnread = "textOnUnread",
    /// A muted or paused tab's badge on its icon: a chip in the opposite of the shell's tone, as a dock badge stands out.
    sound_badge / SoundBadge = "soundBadge",
    text_on_sound_badge / TextOnSoundBadge = "textOnSoundBadge",
    info / Info = "info",
    info_soft / InfoSoft = "infoSoft",
    tab_hover / TabHover = "tabHover",
    tab_hover_inset / TabHoverInset = "tabHoverInset",
    tab_divider / TabDivider = "tabDivider",
    tab_active / TabActive = "tabActive",
    tab_active_border / TabActiveBorder = "tabActiveBorder",
    strip_tab_rim / StripTabRim = "stripTabRim",
    tab_text / TabText = "tabText",
    tab_text_active / TabTextActive = "tabTextActive",
    tab_loading / TabLoading = "tabLoading",
    tile_pinned / TilePinned = "tilePinned",
    tile_pinned_hover / TilePinnedHover = "tilePinnedHover",
    tile_pinned_pressed / TilePinnedPressed = "tilePinnedPressed",
    tab_pressed / TabPressed = "tabPressed",
    engine_badge / EngineBadge = "engineBadge",
    tab_drop_line / TabDropLine = "tabDropLine",
    mode_insert / ModeInsert = "modeInsert",
    tile_pinned_active / TilePinnedActive = "tilePinnedActive",
    section_label / SectionLabel = "sectionLabel",
    group_label / GroupLabel = "groupLabel",
    omnibox_idle / OmniboxIdle = "omniboxIdle",
    omnibox_hover / OmniboxHover = "omniboxHover",
    omnibox_active / OmniboxActive = "omniboxActive",
    omnibox_completion / OmniboxCompletion = "omniboxCompletion",
    suggestion_hover / SuggestionHover = "suggestionHover",
    suggestion_selected / SuggestionSelected = "suggestionSelected",
    suggestion_selected_text / SuggestionSelectedText = "suggestionSelectedText",
    palette_selected / PaletteSelected = "paletteSelected",
    palette_selected_text / PaletteSelectedText = "paletteSelectedText",
    site_secure / SiteSecure = "siteSecure",
    site_insecure / SiteInsecure = "siteInsecure",
    site_dangerous / SiteDangerous = "siteDangerous",
    hint_fill / HintFill = "hintFill",
    hint_text / HintText = "hintText",
    hint_border / HintBorder = "hintBorder",
    split_focus / SplitFocus = "splitFocus",
    split_dim / SplitDim = "splitDim",
    split_chip / SplitChip = "splitChip",
    drop_zone_fill / DropZoneFill = "dropZoneFill",
    drop_zone_border / DropZoneBorder = "dropZoneBorder",
    drop_zone_dash / DropZoneDash = "dropZoneDash",
    drop_zone_text / DropZoneText = "dropZoneText",
    drop_zone_active / DropZoneActive = "dropZoneActive",
    drop_zone_active_text / DropZoneActiveText = "dropZoneActiveText",
    progress_track / ProgressTrack = "progressTrack",
    progress_fill / ProgressFill = "progressFill",
    keycap_fill / KeycapFill = "keycapFill",
    keycap_border / KeycapBorder = "keycapBorder",
    keycap_text / KeycapText = "keycapText",
    group_grey / GroupGrey = "groupGrey",
    group_blue / GroupBlue = "groupBlue",
    group_red / GroupRed = "groupRed",
    group_yellow / GroupYellow = "groupYellow",
    group_green / GroupGreen = "groupGreen",
    group_pink / GroupPink = "groupPink",
    group_purple / GroupPurple = "groupPurple",
    group_cyan / GroupCyan = "groupCyan",
    group_orange / GroupOrange = "groupOrange",
    shadow_color / ShadowColor = "shadowColor",
}

fn roles(mode: Mode, accent: Accent) -> Palette {
    let light = mode == Mode::Light;
    let a = *scale(accent).shades(mode);
    let pick = |l: Rgba, d: Rgba| if light { l } else { d };
    let shell =
        if light { scale(accent).light.shell.expect("light shades have a shell") } else { with_alpha(dark_ink(925), 0.86) };
    Palette {
        // Window structure. The shell is drawn over vibrancy, so it tints rather than fills.
        window_background: pick(ink(100), dark_ink(925)),
        shell_tint: shell,
        sidebar_tint: shell,
        sidebar_fallback: pick(ink(100), dark_ink(925)),
        shell_inactive: pick(c("rgba(246, 248, 246, 0.55)"), c("rgba(56, 56, 56, 0.55)")),
        sidebar_rule: pick(c("rgba(30, 55, 42, 0.12)"), c("rgba(255, 255, 255, 0.08)")),
        content_background: pick(ink(0), dark_ink(900)),
        content_border: pick(c("rgba(20, 40, 30, 0.12)"), c("rgba(255, 255, 255, 0.07)")),
        toolbar_background: pick(ink(0), dark_ink(900)),
        toolbar_divider: pick(c("rgba(20, 40, 30, 0.07)"), c("rgba(255, 255, 255, 0.06)")),
        titlebar_background: pick(ink(75), dark_ink(925)),
        start_background: pick(ink(25), dark_ink(850)),
        area_light: if light { with_alpha(a.ring, 0.22) } else { with_alpha(dark_ink(950), 0.38) },

        // Text.
        text_primary: pick(ink(900), dark_ink(50)),
        text_secondary: pick(c("#646A66"), dark_ink(300)),
        text_tertiary: pick(ink(500), dark_ink(500)),
        text_disabled: pick(ink(300), dark_ink(700)),
        text_inverse: pick(ink(0), dark_ink(950)),
        text_on_accent: pick(ink(0), dark_ink(950)),
        text_accent: a.base,
        text_link: a.soft_text,
        text_danger: pick(c("#B42335"), c("#FF8E9B")),
        text_warning: pick(c("#8A5A00"), c("#F2C26B")),
        text_success: pick(c("#2F7D55"), c("#86D9A5")),

        // Icons follow text roles but sit slightly lighter.
        icon_primary: pick(c("#474D49"), dark_ink(150)),
        icon_secondary: pick(ink(500), dark_ink(400)),
        icon_disabled: pick(ink(300), dark_ink(700)),

        // Interactive fills. On the tinted shell, hover and selection are white washes.
        fill_hover: pick(c("rgba(30, 45, 36, 0.06)"), c("rgba(255, 255, 255, 0.07)")),
        fill_pressed: pick(c("rgba(30, 45, 36, 0.10)"), c("rgba(255, 255, 255, 0.11)")),
        fill_selected: pick(c("rgba(30, 45, 36, 0.075)"), c("rgba(255, 255, 255, 0.10)")),
        fill_selected_strong: pick(ink(0), c("rgba(255, 255, 255, 0.14)")),
        fill_control: pick(c("rgba(30, 45, 36, 0.07)"), c("rgba(255, 255, 255, 0.08)")),
        fill_control_hover: pick(c("rgba(30, 45, 36, 0.11)"), c("rgba(255, 255, 255, 0.11)")),
        fill_control_pressed: pick(c("rgba(30, 45, 36, 0.15)"), c("rgba(255, 255, 255, 0.15)")),
        fill_field: pick(c("#F4F6F4"), c("rgba(255, 255, 255, 0.06)")),
        fill_field_hover: pick(ink(100), c("rgba(255, 255, 255, 0.08)")),
        fill_field_focus: pick(ink(0), dark_ink(850)),
        fill_track: pick(c("rgba(30, 45, 36, 0.18)"), dark_ink(700)),
        fill_thumb: pick(ink(0), dark_ink(50)),
        fill_badge: pick(ink(150), dark_ink(800)),
        fill_transparent: c("transparent"),
        fill_shell_hover: pick(c("rgba(255, 255, 255, 0.45)"), c("rgba(255, 255, 255, 0.06)")),
        fill_shell_control: pick(c("rgba(255, 255, 255, 0.55)"), c("rgba(255, 255, 255, 0.08)")),
        fill_shell_control_active: pick(c("rgba(255, 255, 255, 0.85)"), c("rgba(255, 255, 255, 0.13)")),
        fill_shell_group: pick(c("rgba(255, 255, 255, 0.38)"), c("rgba(255, 255, 255, 0.05)")),

        // Primary buttons are dark ink pills; the accent stays for focus and selection.
        button_primary: pick(ink(900), dark_ink(50)),
        button_primary_hover: pick(ink(800), dark_ink(0)),
        button_primary_pressed: pick(ink(1000), dark_ink(200)),
        text_on_primary: pick(ink(0), dark_ink(900)),
        round_fill: pick(ink(800), dark_ink(100)),
        round_glyph: pick(ink(0), dark_ink(900)),
        round_soft: pick(c("rgba(30, 45, 36, 0.10)"), c("rgba(255, 255, 255, 0.12)")),
        round_soft_glyph: pick(ink(800), dark_ink(100)),

        // Accent.
        accent: a.base,
        accent_hover: a.hover,
        accent_pressed: a.pressed,
        accent_soft: a.soft,
        accent_soft_text: a.soft_text,
        focus_ring: a.ring,
        // Selected text in fields: light enough that the text stays readable.
        text_selection: a.swatch,

        // Borders.
        border_subtle: pick(c("rgba(30, 45, 36, 0.09)"), c("rgba(255, 255, 255, 0.07)")),
        border_default: pick(c("rgba(30, 45, 36, 0.12)"), c("rgba(255, 255, 255, 0.10)")),
        border_strong: pick(c("rgba(30, 45, 36, 0.20)"), c("rgba(255, 255, 255, 0.18)")),
        border_field: pick(c("rgba(30, 45, 36, 0.10)"), c("rgba(255, 255, 255, 0.12)")),
        border_focus: a.base,
        border_glass: pick(c("rgba(255, 255, 255, 0.70)"), c("rgba(255, 255, 255, 0.10)")),

        // Raised surfaces. Popovers and menus are glass: vibrancy under this tint.
        surface_popover: pick(c("rgba(243, 247, 244, 0.78)"), with_alpha(dark_ink(850), 0.8)),
        surface_menu: pick(c("rgba(243, 247, 244, 0.82)"), with_alpha(dark_ink(850), 0.84)),
        surface_solid: pick(c("#F5F7F5"), dark_ink(850)),
        // Classic popovers: solid, with an edge and a shadow, nothing showing through.
        surface_popover_solid: pick(ink(0), dark_ink(850)),
        // Rows in popovers and menus, as in Ardia's panels.
        row_hover: pick(c("rgba(0, 0, 0, 0.06)"), c("rgba(255, 255, 255, 0.07)")),
        row_pressed: pick(c("rgba(0, 0, 0, 0.10)"), c("rgba(255, 255, 255, 0.12)")),
        surface_dialog: pick(c("rgba(246, 249, 247, 0.90)"), with_alpha(dark_ink(850), 0.92)),
        surface_sheet: pick(ink(0), dark_ink(900)),
        surface_sheet_nav: pick(ink(0), dark_ink(925)),
        surface_sheet_body: pick(c("#F9FAF9"), dark_ink(900)),
        surface_palette: pick(ink(0), dark_ink(850)),
        surface_start_card: pick(c("rgba(255, 255, 255, 0.45)"), c("rgba(44, 44, 44, 0.2)")),
        surface_card: pick(ink(0), c("rgba(255, 255, 255, 0.04)")),
        surface_card_hover: pick(ink(75), c("rgba(255, 255, 255, 0.07)")),
        surface_inset: pick(c("rgba(255, 255, 255, 0.55)"), c("rgba(255, 255, 255, 0.05)")),
        surface_border: pick(c("rgba(20, 40, 30, 0.13)"), c("rgba(255, 255, 255, 0.10)")),
        scrim: pick(c("rgba(0, 0, 0, 0.18)"), c("rgba(0, 0, 0, 0.50)")),

        // Status.
        danger: pick(c("#C42B3F"), c("#FF7A8A")),
        danger_hover: pick(c("#AD2437"), c("#FF95A2")),
        danger_soft: pick(c("#FBE5E8"), c("#3F1C22")),
        warning: pick(c("#B97A00"), c("#F2B84B")),
        warning_soft: pick(c("#FBF0D9"), c("#3A2D12")),
        success: pick(c("#2F7D55"), c("#6FCF97")),
        success_soft: pick(c("#DFF2E6"), c("#173322")),
        // A favourite's unread count, red as macOS's dock badges are, whatever the workspace colour.
        unread_badge: pick(c("#E5484D"), c("#E5484D")),
        text_on_unread: pick(ink(0), dark_ink(0)),
        sound_badge: pick(ink(700), dark_ink(200)),
        text_on_sound_badge: pick(ink(0), dark_ink(900)),
        info: a.base,
        info_soft: a.soft,

        // Tabs on the shell.
        tab_hover: pick(c("rgba(255, 255, 255, 0.45)"), c("rgba(255, 255, 255, 0.06)")),
        // The soft pill under an inactive tab on hover, inset from the joined tab's outline.
        tab_hover_inset: pick(c("rgba(255, 255, 255, 0.38)"), c("rgba(255, 255, 255, 0.07)")),
        tab_divider: pick(c("rgba(20, 40, 30, 0.13)"), c("rgba(255, 255, 255, 0.12)")),
        tab_active: pick(ink(0), c("rgba(255, 255, 255, 0.12)")),
        tab_active_border: pick(c("rgba(20, 40, 30, 0.06)"), c("rgba(255, 255, 255, 0.06)")),
        strip_tab_rim: pick(c("rgba(255, 255, 255, 0.78)"), c("rgba(255, 255, 255, 0.19)")),
        tab_text: pick(c("#2A2F2C"), dark_ink(200)),
        tab_text_active: pick(ink(900), dark_ink(25)),
        tab_loading: a.base,
        tile_pinned: pick(c("rgba(255, 255, 255, 0.40)"), c("rgba(255, 255, 255, 0.06)")),
        // A pinned tile lights almost to white under the pointer and a little more while pressed, as Dia's do.
        tile_pinned_hover: pick(c("rgba(255, 255, 255, 0.78)"), c("rgba(255, 255, 255, 0.15)")),
        tile_pinned_pressed: pick(c("rgba(255, 255, 255, 0.92)"), c("rgba(255, 255, 255, 0.24)")),
        // A sidebar row under a press: Dia's pressed fill, deeper than the hover wash.
        tab_pressed: pick(c("rgba(255, 255, 255, 0.70)"), c("rgba(255, 255, 255, 0.14)")),
        // The disc behind a WebKit tab's Safari badge, and the line where a dragged tab will land.
        engine_badge: pick(ink(0), dark_ink(800)),
        tab_drop_line: a.base,
        // The address pill's edge in Insert mode, with modal browsing on.
        mode_insert: a.ring,
        tile_pinned_active: pick(ink(0), c("rgba(255, 255, 255, 0.14)")),
        section_label: pick(c("#7F8681"), dark_ink(400)),
        group_label: pick(c("#565C58"), dark_ink(300)),

        // Address field and suggestions.
        omnibox_idle: pick(c("#F4F6F4"), c("rgba(255, 255, 255, 0.06)")),
        omnibox_hover: pick(ink(100), c("rgba(255, 255, 255, 0.08)")),
        omnibox_active: pick(ink(0), dark_ink(850)),
        omnibox_completion: pick(ink(400), dark_ink(500)),
        suggestion_hover: pick(c("rgba(30, 45, 36, 0.05)"), c("rgba(255, 255, 255, 0.06)")),
        suggestion_selected: pick(c("rgba(30, 45, 36, 0.075)"), c("rgba(255, 255, 255, 0.10)")),
        suggestion_selected_text: pick(ink(900), dark_ink(25)),
        palette_selected: a.base,
        palette_selected_text: pick(ink(0), dark_ink(950)),

        // Site security.
        site_secure: pick(ink(600), dark_ink(300)),
        site_insecure: pick(c("#B97A00"), c("#F2B84B")),
        site_dangerous: pick(c("#C42B3F"), c("#FF7A8A")),

        // Link hints and split view.
        hint_fill: pick(c("#FFD45C"), c("#FFD45C")),
        hint_text: pick(ink(900), dark_ink(900)),
        hint_border: pick(c("rgba(0, 0, 0, 0.18)"), c("rgba(0, 0, 0, 0.30)")),
        split_focus: a.base,
        split_dim: pick(c("rgba(255, 255, 255, 0.35)"), c("rgba(0, 0, 0, 0.35)")),
        // A split view's tabs across the top sit on one soft pill.
        split_chip: pick(c("rgba(255, 255, 255, 0.42)"), c("rgba(255, 255, 255, 0.07)")),
        // Drop zones over the page for a dragged tab, as in Ardia: a frosted card
        // with a dashed edge; the one under the tab takes the accent.
        drop_zone_fill: pick(c("rgba(255, 255, 255, 0.45)"), c("rgba(255, 255, 255, 0.04)")),
        drop_zone_border: pick(c("rgba(0, 0, 0, 0.08)"), c("rgba(255, 255, 255, 0.08)")),
        drop_zone_dash: pick(c("rgba(0, 0, 0, 0.1)"), c("rgba(255, 255, 255, 0.1)")),
        drop_zone_text: pick(c("rgba(0, 0, 0, 0.55)"), c("rgba(255, 255, 255, 0.6)")),
        drop_zone_active: with_alpha(a.base, if light { 0.12 } else { 0.16 }),
        drop_zone_active_text: a.base,

        // Progress and keycaps.
        progress_track: pick(c("rgba(30, 45, 36, 0.11)"), dark_ink(800)),
        progress_fill: a.base,
        keycap_fill: pick(c("#EFF1EF"), dark_ink(800)),
        keycap_border: pick(c("transparent"), c("transparent")),
        keycap_text: pick(c("#565C58"), dark_ink(300)),

        // Tab groups: Chromium's nine group colours, softened to sit on the shell.
        group_grey: pick(c("#7A817C"), c("#A6A6A6")),
        group_blue: pick(c("#3D7BD9"), c("#8DB5F2")),
        group_red: pick(c("#D2483D"), c("#F0928A")),
        group_yellow: pick(c("#D9A21B"), c("#F2D06B")),
        group_green: pick(c("#3E9258"), c("#8CCB9C")),
        group_pink: pick(c("#CC4A93"), c("#F19BCB")),
        group_purple: pick(c("#8A55D6"), c("#C7A9F5")),
        group_cyan: pick(c("#1F8F99"), c("#7DD3DE")),
        group_orange: pick(c("#E07A35"), c("#F5B07A")),

        // Shadows (colour only; geometry is in `shadow`).
        shadow_color: pick(c("#14281E"), c("#000000")),
    }
}

/// The palette for an appearance and workspace colour.
pub fn palette(mode: Mode, accent: Accent) -> &'static Palette {
    static PALETTES: OnceLock<Vec<Palette>> = OnceLock::new();
    let palettes = PALETTES
        .get_or_init(|| [Mode::Light, Mode::Dark].into_iter().flat_map(|m| ACCENTS.iter().map(move |a| roles(m, *a))).collect());
    let index = ACCENTS.iter().position(|a| *a == accent).expect("every accent has a palette");
    &palettes[if light_index(mode) { index } else { ACCENTS.len() + index }]
}

const fn light_index(mode: Mode) -> bool {
    matches!(mode, Mode::Light)
}

/// A tab group's colour, by the names Chromium and workspace files use.
pub fn group_color_role(name: &str) -> Option<Role> {
    Some(match name {
        "grey" => Role::GroupGrey,
        "blue" => Role::GroupBlue,
        "red" => Role::GroupRed,
        "yellow" => Role::GroupYellow,
        "green" => Role::GroupGreen,
        "pink" => Role::GroupPink,
        "purple" => Role::GroupPurple,
        "cyan" => Role::GroupCyan,
        "orange" => Role::GroupOrange,
        _ => return None,
    })
}

//! Colours worked out from a site, a workspace or the glass settings
//! (`tokens.ts`): the toolbar in a site's colour, the glass plates and the
//! pinned tiles.

use merlin_protocol::vocabulary::AppearanceAccent as Accent;

use crate::Theme;
use crate::color::{Rgba, c, contrast_ratio, thousandths};
use crate::palette::{Mode, Role, dark_ink, ink, scale, with_alpha};

fn white() -> Rgba {
    ink(0)
}
fn black() -> Rgba {
    ink(1000)
}

/// Whether light ink reads better on `color` than dark ink.
pub fn is_dark_surface(color: Rgba) -> bool {
    contrast_ratio(white(), color) >= contrast_ratio(ink(900), color)
}

/// `fg` moved towards `toward` until it reaches `min` contrast on `bg`.
fn readable(fg: Rgba, bg: Rgba, toward: Rgba, min: f64) -> Rgba {
    let mut colour = fg;
    let mut t = 0.05;
    while contrast_ratio(colour, bg) < min && t <= 1.0 {
        colour = fg.mix(toward, t);
        t += 0.05;
    }
    colour
}

/// The address field's glow while a page loads.
pub fn address_loading_tint(alpha: f64) -> Rgba {
    with_alpha(c("#80A8F7"), alpha)
}

/// How far the pointer lifts the toolbar's address field off a black bar,
/// off a dark one in a colour, where less shows as much, and off a light one.
const FIELD_LIFT: (f64, f64) = (0.05, 0.035);
const FIELD_DROP: f64 = -0.022;
/// How light those two dark bars are.
const FIELD_DARKS: (f64, f64) = (0.22, 0.35);

/// The toolbar's address field under the pointer: the toolbar's own colour,
/// a touch lighter, or darker on a light one. At rest it has no box.
pub fn field_tint(bar: Rgba) -> Rgba {
    if !is_dark_surface(bar) {
        return bar.lifted(FIELD_DROP);
    }
    let along = ((bar.lightness() - FIELD_DARKS.0) / (FIELD_DARKS.1 - FIELD_DARKS.0)).clamp(0.0, 1.0);
    bar.lifted(FIELD_LIFT.0 + (FIELD_LIFT.1 - FIELD_LIFT.0) * along)
}

/// A warning's colour in the toolbar, which is any colour a site likes:
/// `tone`, moved until its words read on `bar`. On a middling grey only
/// white or black itself does.
pub fn warning_ink(tone: Rgba, bar: Rgba) -> Rgba {
    let toward = if contrast_ratio(white(), bar) >= contrast_ratio(black(), bar) { white() } else { black() };
    let moved = readable(tone, bar, toward, 4.5);
    if contrast_ratio(moved, bar) < 4.5 { toward } else { moved }
}

/// The selected pinned tile, tinted with its site's colour, as Dia does;
/// `None` without one, for the plain white card.
pub fn pinned_tile_tint(site: Option<&str>, dark: bool) -> Option<Rgba> {
    let site = Rgba::parse_opaque_hex(site?)?;
    Some(with_alpha(site, if dark { 0.3 } else { 0.2 }))
}

const NEAR_BLACK: f64 = 0.02;
const NEAR_WHITE: f64 = 0.88;

/// The ring around the selected pinned tile, in its site's colour. A
/// near-black colour would vanish on the dark shell and a near-white one on
/// the light shell, so those get a neutral ring instead.
pub fn pinned_tile_ring(site: Option<&str>, dark: bool) -> Option<Rgba> {
    let site = Rgba::parse_opaque_hex(site?)?;
    let l = site.luminance();
    if dark && l < NEAR_BLACK {
        return Some(c("rgba(255, 255, 255, 0.3)"));
    }
    if !dark && l > NEAR_WHITE {
        return Some(c("rgba(0, 0, 0, 0.18)"));
    }
    Some(with_alpha(site, if dark { 0.85 } else { 0.7 }))
}

/// Settings › Appearance › Toolbar colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolbarColor {
    /// Exactly the colour the page draws along its top edge.
    Match,
    /// The site's brand colour mixed with 86% white.
    Soft,
    /// That colour darkened until white text reaches 4.5:1.
    Vivid,
    /// The space's colour.
    Workspace,
    /// The plain toolbar.
    White,
}

impl ToolbarColor {
    pub const ALL: [Self; 5] = [Self::Match, Self::Soft, Self::Vivid, Self::Workspace, Self::White];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Match => "Match",
            Self::Soft => "Soft",
            Self::Vivid => "Vivid",
            Self::Workspace => "Space",
            Self::White => "White",
        }
    }
}

/// The toolbar and joined tab in a site's colour.
#[derive(Clone, Debug, PartialEq)]
pub struct SiteChrome {
    /// The joined tab and the toolbar under it.
    pub bar: Rgba,
    /// The window shell when it follows the site; `None` keeps the workspace tint.
    pub shell: Option<Rgba>,
    /// Roles to patch over the palette inside the toolbar and the active tab.
    pub roles: Vec<(Role, Rgba)>,
    /// The bar is the page's own colour, so no rule separates them.
    pub seamless: bool,
}

/// Inks this far apart in luminance are one dark and one light.
const OPPOSITE_INKS: f64 = 0.3;

impl SiteChrome {
    /// This chrome `bar` of the way to `next`, its words and icons `ink` of
    /// it. Dark ones on their way to light ones would be lost in the bar as
    /// both pass the same grey, so they change over where the new ones
    /// start to read better. What is under them, `theme`, stands in for a
    /// role only one of them has. The shell melts on its own.
    pub fn towards(&self, next: &Self, bar: f32, ink: f32, theme: &Theme) -> Self {
        let of = |chrome: &Self, role: Role| {
            chrome.roles.iter().find(|(r, _)| *r == role).map_or_else(|| theme.colors.get(role), |(_, colour)| *colour)
        };
        let mut roles: Vec<Role> = next.roles.iter().map(|(role, _)| *role).collect();
        roles.extend(self.roles.iter().map(|(role, _)| *role).filter(|role| !next.roles.iter().any(|(r, _)| r == role)));
        let bar = self.bar.towards(next.bar, bar);
        let between = |from: Rgba, to: Rgba| {
            if (from.luminance() - to.luminance()).abs() < OPPOSITE_INKS {
                from.towards(to, ink)
            } else if contrast_ratio(from, bar) >= contrast_ratio(to, bar) {
                from
            } else {
                to
            }
        };
        Self {
            bar,
            shell: next.shell,
            roles: roles.into_iter().map(|role| (role, between(of(self, role), of(next, role)))).collect(),
            seamless: next.seamless,
        }
    }

    /// The line under the toolbar.
    pub fn rule(&self, theme: &Theme) -> Rgba {
        if self.seamless { self.bar } else { theme.colors.get(Role::ToolbarDivider) }
    }
}

/// Space mode takes the first stop of this window's gradient, just like
/// the glass controls. A workspace without a gradient uses the accent.
pub fn workspace_chrome(theme: &Theme, first_stop: Option<&str>) -> SiteChrome {
    let colour = first_stop.and_then(Rgba::parse_opaque_hex).unwrap_or(theme.colors.accent);
    site_chrome(theme.mode, Some(&colour.to_hex()), ToolbarColor::Workspace, false, None)
}

/// `site` is the site's brand colour and `surface` the colour along the top
/// of the page, each `#RRGGBB` when the engine has one.
pub fn site_chrome(mode: Mode, site: Option<&str>, style: ToolbarColor, follow_shell: bool, surface: Option<&str>) -> SiteChrome {
    let light = mode == Mode::Light;
    let plain = if light { ink(0) } else { dark_ink(900) };
    let tint = |colour: Rgba| {
        follow_shell.then(|| {
            if light { with_alpha(colour.mix(white(), 0.72), 0.86) } else { with_alpha(colour.mix(dark_ink(950), 0.8), 0.88) }
        })
    };
    let plain_chrome = SiteChrome { bar: plain, shell: None, roles: Vec::new(), seamless: false };
    if style == ToolbarColor::Match {
        return match surface.and_then(Rgba::parse_opaque_hex) {
            Some(surface) => match_chrome(surface, tint(surface)),
            None => plain_chrome,
        };
    }
    let site = match site.and_then(Rgba::parse_opaque_hex) {
        Some(site) if style != ToolbarColor::White => site,
        _ => return plain_chrome,
    };
    let shell = tint(site);
    let (white, black) = (white(), black());
    if style == ToolbarColor::Vivid {
        let mut bar = site;
        let mut t = 0.04;
        while contrast_ratio(white, bar) < 4.5 && t <= 1.0 {
            bar = site.mix(black, t);
            t += 0.04;
        }
        let muted = readable(white.mix(bar, 0.28), bar, white, 4.5);
        use Role::*;
        return SiteChrome {
            bar,
            shell,
            seamless: false,
            roles: vec![
                (TextPrimary, white),
                (TextSecondary, muted),
                (TextTertiary, muted),
                (TabText, white),
                (TabTextActive, white),
                (IconPrimary, white),
                (IconSecondary, white.mix(bar, 0.18)),
                (IconDisabled, white.mix(bar, 0.55)),
                (SiteSecure, muted),
                (OmniboxCompletion, muted),
                (OmniboxIdle, with_alpha(white, 0.16)),
                (OmniboxHover, with_alpha(white, 0.22)),
                (OmniboxActive, bar.mix(black, 0.22)),
                (TextSelection, with_alpha(white, 0.32)),
                (BorderDefault, with_alpha(white, 0.28)),
                (FillHover, with_alpha(white, 0.14)),
                (FillPressed, with_alpha(white, 0.22)),
                (FillSelected, with_alpha(white, 0.18)),
                (FocusRing, with_alpha(white, 0.75)),
                (TabLoading, white),
            ],
        };
    }
    let bar = if light { site.mix(white, 0.86) } else { site.mix(dark_ink(900), 0.8) };
    let toward = if light { black } else { white };
    let text =
        if light { readable(site.mix(black, 0.5), bar, black, 4.5) } else { readable(site.mix(white, 0.75), bar, white, 7.0) };
    let icon =
        if light { readable(site.mix(black, 0.4), bar, black, 3.0) } else { readable(site.mix(white, 0.6), bar, white, 3.0) };
    let muted = readable(text.mix(bar, 0.35), bar, toward, 4.5);
    let wash = if light { text } else { white };
    use Role::*;
    SiteChrome {
        bar,
        shell,
        seamless: false,
        roles: vec![
            (TextPrimary, text),
            (TextSecondary, muted),
            (TextTertiary, muted),
            (TabText, text),
            (TabTextActive, text),
            (IconPrimary, icon),
            (IconSecondary, readable(icon.mix(bar, 0.25), bar, toward, 3.0)),
            (IconDisabled, icon.mix(bar, 0.55)),
            (SiteSecure, muted),
            (OmniboxCompletion, muted),
            (TabLoading, icon),
            (OmniboxIdle, if light { with_alpha(white, 0.66) } else { with_alpha(white, 0.08) }),
            (OmniboxHover, if light { with_alpha(white, 0.82) } else { with_alpha(white, 0.11) }),
            (FillHover, with_alpha(wash, if light { 0.07 } else { 0.08 })),
            (FillPressed, with_alpha(wash, if light { 0.12 } else { 0.13 })),
            (FillSelected, with_alpha(wash, if light { 0.1 } else { 0.11 })),
        ],
    }
}

/// The toolbar in the page's own colour, with near-white or near-black ink,
/// whichever reads better, whatever Merlin's own mode.
fn match_chrome(bar: Rgba, shell: Option<Rgba>) -> SiteChrome {
    let on_dark = is_dark_surface(bar);
    let toward = if on_dark { white() } else { black() };
    let text = readable(if on_dark { dark_ink(25) } else { ink(900) }, bar, toward, 7.0);
    let muted = readable(text.mix(bar, 0.35), bar, toward, 4.5);
    let icon = readable(text.mix(bar, 0.12), bar, toward, 4.5);
    let wash = |alpha: f64| with_alpha(if on_dark { white() } else { ink(900) }, alpha);
    let pick = |dark: f64, light: f64| if on_dark { dark } else { light };
    use Role::*;
    SiteChrome {
        bar,
        shell,
        seamless: true,
        roles: vec![
            (TextPrimary, text),
            (TextSecondary, muted),
            (TextTertiary, muted),
            (TabText, text),
            (TabTextActive, text),
            (IconPrimary, icon),
            (IconSecondary, readable(icon.mix(bar, 0.25), bar, toward, 3.0)),
            (IconDisabled, icon.mix(bar, 0.55)),
            (SiteSecure, muted),
            (OmniboxCompletion, muted),
            (TabLoading, icon),
            (OmniboxIdle, wash(pick(0.09, 0.05))),
            (OmniboxHover, wash(pick(0.13, 0.08))),
            (OmniboxActive, if on_dark { bar.mix(white(), 0.1) } else { bar.mix(white(), 0.7) }),
            (TextSelection, wash(pick(0.3, 0.18))),
            (BorderDefault, wash(pick(0.2, 0.12))),
            (FillHover, wash(pick(0.1, 0.06))),
            (FillPressed, wash(pick(0.16, 0.1))),
            (FillSelected, wash(pick(0.13, 0.08))),
            (FocusRing, wash(pick(0.6, 0.45))),
        ],
    }
}

// Glass. Settings › Appearance › Interface style: Glass draws floating
// panels and controls in Liquid Glass (macOS 26 and later); Classic draws
// them solid. What a panel is for sets how strong its glass is; the tint
// setting changes only the hue.

/// How a window draws its glass.
#[derive(Clone, Debug, PartialEq)]
pub struct GlassLook {
    /// Glass is chosen and macOS can draw it.
    pub on: bool,
    /// Glass is chosen: the shell shows the desktop through it, even before macOS 26.
    pub translucent: bool,
    /// How much of the workspace colour the glass takes, 0 to 1.
    pub tint: f64,
    pub workspace_color: Option<Rgba>,
}

/// Classic: solid panels.
pub fn classic_look() -> GlassLook {
    GlassLook { on: false, translucent: true, tint: 0.0, workspace_color: None }
}

// Control and panel tints adapted from Ardia's Glass.tsx (Apache-2.0, see NOTICE).
const TINT_LIFT: f64 = 0.25;
const CONTROL_SHARE: f64 = 0.15;
const PANEL_SHARE: f64 = 0.15;
pub const CONTROL_GLASS_STRENGTH: f64 = 0.5;

fn glass_base(mode: Mode) -> Rgba {
    match mode {
        Mode::Light => ink(0),
        Mode::Dark => c("#2A2A2A"),
    }
}

/// A control's state, for its glass plate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassState {
    Rest,
    Lit,
    Pressed,
    Active,
}

impl GlassState {
    const fn gain(self) -> f64 {
        match self {
            Self::Rest => 1.0,
            Self::Lit => 2.0,
            Self::Pressed => 3.0,
            Self::Active => 6.0,
        }
    }
}

/// What a floating panel is for. That alone decides how much colour its
/// glass holds, from Ardia's glass roles: the tint setting moves the hue,
/// never the strength.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassRole {
    /// Menus, site controls, downloads, extensions, hover cards and messages.
    #[default]
    Popover,
    /// Where you type or choose: the New Tab pop-up, address suggestions,
    /// the find bar and the tab switcher.
    Command,
    /// Dialogs: clear of colour, over the dimmed window.
    Sheet,
    /// A small sign over the page: the arrow of a swipe back or forward.
    Control,
    /// The hidden sidebar or tab strip, slid out over the page.
    Sidebar,
    /// Echo's field. No website is ever under it, only the new tab page, so
    /// it lets the flower behind it through and is lighter than the page.
    Page,
}

impl GlassRole {
    pub const fn density(self) -> f32 {
        match self {
            Self::Popover => 0.65,
            Self::Command => 0.70,
            Self::Sheet => 0.0,
            Self::Control => 0.40,
            Self::Sidebar => 0.85,
            Self::Page => 0.20,
        }
    }
}

/// A panel's own colour: neutral, leaning towards the Space's hue.
fn panel_color(theme: &Theme) -> Rgba {
    let look = &theme.glass;
    let hue = look.workspace_color.unwrap_or(scale(theme.accent).shades(theme.mode).base);
    glass_base(theme.mode).mix(hue, look.tint * PANEL_SHARE)
}

/// The colour a panel's native glass takes.
pub fn panel_tint(theme: &Theme, role: GlassRole) -> Rgba {
    // macOS draws the glass of the window in front darker than it does any
    // other's in Dark mode. A lighter tint, and more of it, is the same in
    // both: about #513F45 over a page of #2E191F.
    if role == GlassRole::Page && theme.dark() {
        return panel_color(theme).mix(Rgba::WHITE, 0.28).with_alpha(0.5);
    }
    panel_color(theme).with_alpha(role.density())
}

/// Whitens the light plate of a swipe's arrow once letting go would act on it.
pub const SWIPE_CONFIRMED: Rgba = Rgba::WHITE.with_alpha(0.4);

/// The red a row is thrown away into. White shows on it, so it is deeper
/// than the red of words on a dark ground.
pub fn thrown_red(theme: &Theme) -> Rgba {
    let red = theme.colors.danger;
    if theme.dark() { red.mix(theme.colors.danger_soft, 0.34) } else { red }
}

/// The fill where a window can't composite glass: nearly solid, so a panel
/// across the sidebar and a bright page still reads.
pub fn painted_panel(theme: &Theme) -> Rgba {
    panel_color(theme).with_alpha(0.98)
}

/// The theme inside every panel but a dialog. Its quiet words can span the
/// sidebar and a bright page, and macOS draws a coloured tint thinner than a
/// neutral one, so on glass they stay close to the title.
pub fn panel_theme(theme: &Theme) -> Theme {
    if !theme.glass.on {
        return theme.clone();
    }
    let colors = &theme.colors;
    theme.with_roles(&[
        (Role::TextSecondary, colors.text_secondary.mix(colors.text_primary, 0.6)),
        (Role::GroupLabel, colors.group_label.mix(colors.text_primary, 0.6)),
    ])
}

/// White reads on a menu's highlight down to this contrast.
const MENU_CONTRAST: f64 = 3.0;

/// The words on a menu's highlight, which is in the accent: white, as on the
/// Mac's own, unless the accent is too light for it.
pub fn menu_ink(theme: &Theme) -> Rgba {
    ink_on(theme.colors.accent, theme)
}

/// What is drawn on a strong colour: white where it can be seen.
pub fn ink_on(ground: Rgba, theme: &Theme) -> Rgba {
    let reads = contrast_ratio(Rgba::WHITE, ground) >= MENU_CONTRAST;
    if reads { Rgba::WHITE } else { theme.colors.text_on_accent }
}

/// How a panel's tiles are drawn: on dark glass a darker plate, so white
/// words read on it over a white page too; elsewhere as controls are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileLook {
    pub rest: Rgba,
    pub hover: Rgba,
    pub pressed: Rgba,
    pub line: Rgba,
}

pub fn panel_tile(theme: &Theme) -> TileLook {
    let colors = &theme.colors;
    if theme.glass.on && theme.mode == Mode::Dark {
        return TileLook {
            rest: Rgba::new(18, 18, 20, 0.27),
            // White at 13 and 8 per cent over it.
            hover: Rgba::new(102, 102, 104, 0.365),
            pressed: Rgba::new(76, 76, 77, 0.328),
            line: Rgba::new(255, 255, 255, 0.09),
        };
    }
    TileLook {
        rest: colors.fill_control,
        hover: colors.fill_control_hover,
        pressed: colors.fill_control_pressed,
        line: Rgba::TRANSPARENT,
    }
}

/// Dark panel glass over a bright photo, measured on macOS 27. Over a plain
/// white page it is lighter still, and white words reach only about 3.7:1
/// on it before anything is chosen.
const BRIGHT_DARK_PANEL: Rgba = Rgba::hex(0x686161);
/// The most of the Space's colour the address panel's chosen row takes.
const CHOSEN_SHARE: u8 = 27;
const CHOSEN_SHARE_LIGHT: f32 = 0.24;

/// The theme inside the address field's panel, whose chosen row takes the
/// Space's colour, tinted glass or not, as far as its words still read on it.
pub fn address_theme(theme: &Theme) -> Theme {
    let theme = panel_theme(theme);
    if !theme.glass.on {
        return theme;
    }
    // Dark glass over a white page is the same grey as the usual icons.
    let theme = theme.with_roles(&[(Role::IconSecondary, theme.colors.text_secondary)]);
    let Some(hue) = theme.glass.workspace_color else {
        return theme;
    };
    let wash = if theme.dark() {
        let (hue, words) = (hue.mix(Rgba::WHITE, 0.38), theme.colors.suggestion_selected_text);
        let reads = |share: &f64| contrast_ratio(words, BRIGHT_DARK_PANEL.mix(hue, *share)) >= 4.5;
        let share = (0..=CHOSEN_SHARE).rev().map(|share| f64::from(share) / 100.0).find(reads).unwrap_or_default();
        hue.with_alpha(share as f32)
    } else {
        hue.with_alpha(CHOSEN_SHARE_LIGHT)
    };
    theme.with_roles(&[(Role::SuggestionSelected, wash)])
}

/// The theme in Echo's field on a new tab page, whose hue is `hue`, or none.
/// On glass it is the address panel's. The field is a clear one without, and
/// what is in it wears the page's own inks (`echo`).
pub fn page_field_theme(theme: &Theme, glass: bool, hue: Option<Rgba>, echo: &crate::tokens::new_tab::echo::Colors) -> Theme {
    if glass {
        let mut theme = theme.clone();
        theme.glass.workspace_color = hue;
        return address_theme(&theme);
    }
    theme.with_roles(&[
        (Role::TextPrimary, echo.text),
        (Role::TextSecondary, echo.detail),
        (Role::IconSecondary, echo.symbol),
        (Role::SuggestionSelected, echo.highlight),
        (Role::SuggestionSelectedText, echo.active),
    ])
}

/// The theme inside a dialog. Its glass holds no colour, so more of the page
/// shows behind its words than behind any other panel's: they take the
/// strongest ink there is, and its fields a solid face.
pub fn sheet_theme(theme: &Theme) -> Theme {
    if !theme.glass.on {
        return theme.clone();
    }
    let ink = if theme.dark() { Rgba::WHITE } else { Rgba::BLACK };
    theme.with_roles(&[
        (Role::TextPrimary, ink),
        (Role::TextSecondary, ink),
        (Role::TextDanger, theme.colors.text_danger.mix(ink, if theme.dark() { 0.75 } else { 0.6 })),
        (Role::IconPrimary, ink),
        (Role::IconSecondary, ink),
        (Role::RoundSoftGlyph, ink),
        (Role::FillField, theme.colors.fill_field_focus),
    ])
}

/// A control's glass plate (a lit button, the address field, a pinned tile).
pub fn control_glass(mode: Mode, accent: Accent, look: &GlassLook, state: GlassState) -> Rgba {
    let base = if mode.is_dark() { white() } else { black() };
    let color = base.mix(look.workspace_color.unwrap_or(scale(accent).shades(mode).base), look.tint);
    let base_alpha = if mode.is_dark() { 0.1 } else { 0.05 };
    let alpha = base_alpha * CONTROL_SHARE * state.gain() + look.tint * TINT_LIFT;
    with_alpha(color, thousandths(alpha))
}

/// The ink of a workspace colour's texture lines: black at `alpha`
/// (`ShellGradient.swift`), darkening the colour beneath.
pub fn texture_ink(alpha: f64) -> Rgba {
    with_alpha(black(), thousandths(alpha))
}

/// The window shell's tint: over its vibrancy with Glass, opaque with Classic.
pub fn shell_tint_for(tint: Rgba, look: &GlassLook) -> Rgba {
    if look.translucent { tint } else { tint.with_alpha(1.0) }
}

/// The two ends of the window's tint, shared by docked and floating tabs.
/// The light palette already includes the accent. Give the neutral dark
/// shell a little of it near the header unless a site or gradient takes over.
pub fn shell_colours(theme: &Theme, site: Option<Rgba>, custom: bool) -> [Rgba; 2] {
    let base = shell_tint_for(site.unwrap_or(theme.colors.shell_tint), &theme.glass);
    if site.is_some() || custom || !theme.dark() || theme.accent == Accent::Graphite {
        return [base; 2];
    }
    let wash = theme.colors.accent_soft;
    [base.mix(wash, 0.9).with_alpha(base.a), base.mix(wash, 0.2).with_alpha(base.a)]
}

/// The selected pin carries a lightened site hue over the clear plate.
/// Neutral sites leave the glass clear, with the selection ring still visible.
pub fn glass_pin_tint(source: Rgba, dark: bool) -> Rgba {
    let high = source.r.max(source.g).max(source.b);
    if high == 0 {
        return Rgba::TRANSPARENT;
    }
    let low = source.r.min(source.g).min(source.b);
    let chroma = (f32::from(high - low) / 255.0 * 1.5).min(1.0);
    let lift = |v| (255.0 * (0.35 + 0.65 * f32::from(v) / f32::from(high))).round() as u8;
    Rgba::new(lift(source.r), lift(source.g), lift(source.b), chroma * if dark { 0.35 } else { 0.30 })
}

/// A plain wash keeps inactive tab labels legible without another glass view.
pub fn tab_wash(theme: &Theme, pressed: bool, inset: bool) -> Rgba {
    if theme.glass.on {
        return Rgba::WHITE.with_alpha(match (theme.dark(), pressed) {
            (true, false) => 0.16,
            (true, true) => 0.31,
            (false, false) => 0.55,
            (false, true) => 0.70,
        });
    }
    if pressed {
        theme.colors.tab_pressed
    } else if inset {
        theme.colors.tab_hover_inset
    } else {
        theme.colors.tab_hover
    }
}

/// The top and bottom edges of the active tab against the window backdrop.
pub fn glass_tab_edges(dark: bool) -> [Rgba; 2] {
    if dark { [Rgba::WHITE.with_alpha(0.15); 2] } else { [Rgba::WHITE.with_alpha(0.98), Rgba::BLACK.with_alpha(0.06)] }
}

/// The selected sidebar row lets the window show through its cool glass.
/// The light around it picks up the site's or Space's hue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarSelection {
    pub fill: Rgba,
    pub edge: Rgba,
    /// Glass fades its upper edge into this hairline at the foot of the row.
    pub bottom_edge: Option<Rgba>,
    pub glint: Rgba,
    pub glow: Rgba,
}

pub fn sidebar_selection(theme: &Theme, tint: Option<Rgba>) -> SidebarSelection {
    let backdrop_tint = tint.or(theme.glass.workspace_color);
    let tint = tint.unwrap_or(theme.colors.accent);
    if theme.glass.on {
        let dark = theme.dark();
        let [edge, bottom] = glass_tab_edges(dark);
        let base = theme.colors.shell_tint;
        let backdrop = backdrop_tint.map_or(base, |stop| {
            let paint = workspace_paint(stop, 1.0, base, theme.colors.tab_text);
            base.mix(stop, f64::from(paint.a))
        });
        // Bright custom Spaces can push a white wash too close to the title colour.
        let fill = workspace_paint(Rgba::WHITE, if dark { 0.24 } else { 0.8 }, backdrop, theme.colors.tab_text_active);
        return SidebarSelection {
            fill,
            edge,
            bottom_edge: Some(bottom),
            glint: Rgba::TRANSPARENT,
            glow: tint.mix(if dark { Rgba::WHITE } else { Rgba::BLACK }, 0.8),
        };
    }
    if theme.dark() {
        SidebarSelection {
            fill: Rgba::hexa(0xB0C9FF, 0x21),
            edge: Rgba::hexa(0xE3ECFF, 0x50),
            bottom_edge: None,
            glint: Rgba::hexa(0xFFFFFF, 0x28),
            glow: tint.mix(Rgba::WHITE, 0.8),
        }
    } else {
        SidebarSelection {
            fill: Rgba::new(248, 251, 255, 0.76),
            edge: Rgba::new(56, 83, 125, 0.24),
            bottom_edge: None,
            glint: Rgba::WHITE.with_alpha(0.65),
            glow: tint.mix(Rgba::hex(0x314260), 0.62),
        }
    }
}

/// Keep custom colours as chosen until the tab labels would stop reading.
/// The stored colour stays intact when switching between light and dark.
pub fn workspace_paint(stop: Rgba, opacity: f64, base: Rgba, text: Rgba) -> Rgba {
    let mut alpha = opacity;
    while alpha > 0.0 && contrast_ratio(text, base.mix(stop, alpha)) < 4.5 {
        alpha = (alpha - 0.025).max(0.0);
    }
    stop.with_alpha(alpha as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::ACCENTS;
    use merlin_protocol::Appearance;
    use merlin_protocol::vocabulary::AppearanceMode;

    fn look(accent: Accent, dark: bool) -> Theme {
        let appearance = Appearance { mode: AppearanceMode::System, accent, reduce_motion: false };
        Theme::resolve(&appearance, dark, false, classic_look())
    }

    #[test]
    fn the_field_under_the_pointer_is_the_toolbars_own_colour() {
        for (bar, tint) in [("#03060D", "#0B1018"), ("#0F3F49", "#1A4853"), ("#FFFDF9", "#F8F6F2")] {
            let (bar, tint) = (c(bar), c(tint));
            let got = field_tint(bar);
            let near = |a: u8, b: u8| a.abs_diff(b) <= 1;
            assert!(near(got.r, tint.r) && near(got.g, tint.g) && near(got.b, tint.b), "{bar}: {got}, not {tint}");
            assert!(contrast_ratio(bar, got) < 1.2, "{bar}: {got} stands out");
        }
    }

    #[test]
    fn a_warning_reads_on_any_toolbar() {
        for tone in [c("#F2B84B"), c("#B97A00"), c("#E5484D")] {
            for bar in ["#FFFFFF", "#03060D", "#0F3F49", "#E0A030", "#757575", "#777777", "#7A7A7A", "#C0392B"] {
                let got = warning_ink(tone, c(bar));
                assert!(contrast_ratio(got, c(bar)) >= 4.5, "{tone} on {bar}: {got}");
            }
        }
        assert_eq!(warning_ink(c("#F2B84B"), c("#03060D")), c("#F2B84B"), "it stays itself where it reads");
    }

    #[test]
    fn space_toolbar_follows_the_gradient_then_reverts_to_the_accent() {
        for dark in [false, true] {
            let theme = look(Accent::Ocean, dark);
            let own = workspace_chrome(&theme, Some("#DE4279"));
            let fallback = workspace_chrome(&theme, None);
            assert_ne!(own.bar, fallback.bar);
            assert_eq!(own, workspace_chrome(&look(Accent::Fern, dark), Some("#DE4279")));
            assert_eq!(fallback, workspace_chrome(&theme, Some(&theme.colors.accent.to_hex())));
            assert_eq!(own.shell, None);
        }
    }

    #[test]
    fn shell_respects_the_site_and_gradient_before_the_appearance_colour() {
        for dark in [false, true] {
            let theme = look(Accent::Ocean, dark);
            let other = look(Accent::Fern, dark);
            assert_ne!(shell_colours(&theme, None, false), shell_colours(&other, None, false));
            let site = c("#915850");
            assert_eq!(shell_colours(&theme, Some(site), true), [site; 2]);
            assert_eq!(shell_colours(&theme, None, true), [theme.colors.shell_tint; 2]);
            for accent in ACCENTS {
                let mut theme = look(accent, dark);
                theme.glass.translucent = false;
                for tint in shell_colours(&theme, None, false) {
                    assert_eq!(tint.a, 1.0);
                    assert!(contrast_ratio(theme.colors.tab_text, tint) >= 4.5);
                }
            }
        }
    }

    #[test]
    fn an_extreme_custom_gradient_keeps_tab_labels_legible() {
        for dark in [false, true] {
            let theme = look(Accent::Ocean, dark);
            let (base, text) = (theme.colors.shell_tint, theme.colors.tab_text);
            assert_eq!(workspace_paint(base, 0.5, base, text).a, 0.5);
            for stop in [Rgba::BLACK, Rgba::WHITE, c("#F7FA3D"), c("#20347E")] {
                let paint = workspace_paint(stop, 1.0, base, text);
                assert!(contrast_ratio(text, base.mix(stop, f64::from(paint.a))) >= 4.5);
            }
        }
    }

    #[test]
    fn each_kind_of_glass_keeps_its_strength_whatever_the_tint() {
        for dark in [false, true] {
            let mut theme = look(Accent::Ocean, dark);
            theme.glass.on = true;
            theme.glass.workspace_color = Some(Rgba::hex(0xAA2478));
            for (role, density) in
                [(GlassRole::Popover, 0.65), (GlassRole::Command, 0.70), (GlassRole::Sheet, 0.0), (GlassRole::Control, 0.40)]
            {
                theme.glass.tint = 0.0;
                let plain = panel_tint(&theme, role);
                theme.glass.tint = 1.0;
                let tinted = panel_tint(&theme, role);
                assert_eq!((plain.a, tinted.a), (density, density));
                assert_ne!((plain.r, plain.g, plain.b), (tinted.r, tinted.g, tinted.b));
            }
        }
    }

    #[test]
    fn the_new_tab_fields_glass_is_lighter_and_clearer_than_a_panels() {
        for dark in [false, true] {
            let mut theme = look(Accent::Ocean, dark);
            theme.glass.on = true;
            let (field, panel) = (panel_tint(&theme, GlassRole::Page), panel_tint(&theme, GlassRole::Command));
            assert!(field.a < panel.a, "the flower shows through it");
            assert!(field.luminance() >= panel.luminance());
        }
    }

    #[test]
    fn an_address_reads_over_the_flower_behind_the_new_tab_field() {
        // The field in front on macOS 27, plain and where the flower glows
        // behind the words, open and closed.
        let dark = ["#513F45", "#7E4F5A", "#87545F", "#915C67"];
        let light = ["#FFF9FA", "#FFE2E9", "#FFD8E1", "#FFCDD6"];
        for (mode, behind) in [(true, dark), (false, light)] {
            let mut theme = look(Accent::Ocean, mode);
            theme.glass.on = true;
            let echo = &crate::tokens::new_tab::echo::colors(theme.mode, crate::space_tint::SpaceTint::default());
            let inside = page_field_theme(&theme, true, Some(c("#CB7484")), echo).colors;
            for behind in behind {
                let contrast = contrast_ratio(inside.text_primary, c(behind));
                assert!(contrast >= 4.5, "{behind}: {contrast}");
            }
        }
    }

    #[test]
    fn a_painted_new_tab_field_keeps_the_pages_own_inks() {
        for dark in [false, true] {
            let theme = look(Accent::Ocean, dark);
            let echo = &crate::tokens::new_tab::echo::colors(theme.mode, crate::space_tint::SpaceTint::default());
            let inside = page_field_theme(&theme, false, Some(c("#CB7484")), echo).colors;
            assert_eq!((inside.text_primary, inside.icon_secondary), (echo.text, echo.symbol));
            assert_eq!(inside.suggestion_selected, echo.highlight);
        }
    }

    #[test]
    fn quiet_words_read_on_every_panels_glass_but_a_dialogs() {
        // The New Tab pop-up, find bar and site controls over a photo, a map
        // and a dark page, plain and then tinted, measured on macOS 27.
        let dark = ["#594646", "#354B3F", "#0F0F12", "#5A494D", "#3B4F43", "#222326", "#494651", "#686161"];
        let light = ["#FFFFFF", "#F9FFFE", "#EDEDEE", "#EFF0F0", "#E7F0ED", "#D8DADB", "#C4C9D2", "#D8D4D6"];
        for (mode, behind) in [(true, dark), (false, light)] {
            let mut theme = look(Accent::Ocean, mode);
            theme.glass.on = true;
            let colors = panel_theme(&theme).colors;
            for behind in behind {
                for words in [colors.text_secondary, colors.group_label] {
                    let contrast = contrast_ratio(words, c(behind));
                    assert!(contrast >= 4.5, "{behind}: {contrast}");
                }
            }
        }
    }

    #[test]
    fn the_address_panels_chosen_row_takes_the_spaces_colour_and_still_reads() {
        let (dark, light) = (["#594646", "#0F0F12", "#686161"], ["#FFFFFF", "#EDEDEE", "#D8D4D6"]);
        for (mode, behind) in [(true, dark), (false, light)] {
            let mut theme = look(Accent::Ocean, mode);
            let plain = theme.colors.suggestion_selected;
            theme.glass.workspace_color = Some(Rgba::hex(0xCB7484));
            assert_eq!(address_theme(&theme).colors.suggestion_selected, plain, "Classic is neutral");
            theme.glass.on = true;
            for hue in ["#CB7484", "#4A86AD", "#5F9A6C", "#F6C667", "#8A8A8A"] {
                theme.glass.workspace_color = Some(c(hue));
                let panel = address_theme(&theme).colors;
                let wash = panel.suggestion_selected;
                assert_ne!(wash, plain);
                for behind in behind.map(c) {
                    let row = behind.mix(wash, f64::from(wash.a));
                    for (words, least) in [(panel.suggestion_selected_text, 4.5), (panel.text_secondary, 3.0)] {
                        let contrast = contrast_ratio(words, row);
                        assert!(contrast >= least, "{hue} on {behind:?}: {contrast}");
                    }
                }
            }
            theme.glass.workspace_color = None;
            assert_eq!(address_theme(&theme).colors.suggestion_selected, plain, "a Space without a colour is neutral");
        }
    }

    #[test]
    fn a_dialogs_words_take_the_strongest_ink_on_its_clear_glass() {
        // What shows behind them over a photo, a map and a dark page,
        // measured on macOS 27 with the window dimmed.
        for (dark, behind) in [(true, ["#887BA1", "#5F8D74", "#393B40"]), (false, ["#DACCF4", "#ABDFC2", "#8F9195"])] {
            let mut theme = look(Accent::Ocean, dark);
            assert_eq!(sheet_theme(&theme), theme, "Classic is solid");
            theme.glass.on = true;
            let sheet = sheet_theme(&theme);
            for behind in behind.map(c) {
                for role in [Role::TextPrimary, Role::TextSecondary, Role::IconSecondary] {
                    let [before, after] = [&theme, &sheet].map(|t| contrast_ratio(t.colors.get(role), behind));
                    assert!(after > before && after > 3.75, "{role:?} on {behind}: {before} to {after}");
                }
                assert!(contrast_ratio(sheet.colors.text_danger, behind) > 3.0);
            }
            assert_eq!(sheet.colors.fill_field.a, 1.0);
            assert!(contrast_ratio(sheet.colors.text_primary, sheet.colors.fill_field) > 7.0);
        }
    }

    #[test]
    fn glass_tabs_keep_their_hue_and_readable_selection() {
        for dark in [false, true] {
            let mut theme = look(Accent::Ocean, dark);
            assert_eq!(tab_wash(&theme, false, false), theme.colors.tab_hover);
            assert_eq!(tab_wash(&theme, false, true), theme.colors.tab_hover_inset);
            theme.glass.on = true;
            assert!(tab_wash(&theme, true, false).a > tab_wash(&theme, false, false).a);
            assert_eq!(glass_pin_tint(Rgba::BLACK, dark).a, 0.0);
            assert_eq!(glass_pin_tint(Rgba::WHITE, dark).a, 0.0);
            let tint = glass_pin_tint(Rgba::hex(0xB20000), dark);
            assert_eq!(tint.r, 255);
            assert!(tint.g > 0 && tint.g == tint.b);
            assert_eq!(tint.a, if dark { 0.35 } else { 0.30 });
            for stop in [Rgba::BLACK, Rgba::WHITE, Rgba::hex(0xAA2478), Rgba::hex(0x37AFE0)] {
                theme.glass.workspace_color = Some(stop);
                let base = theme.colors.shell_tint;
                let paint = workspace_paint(stop, 1.0, base, theme.colors.tab_text);
                let backdrop = base.mix(stop, f64::from(paint.a));
                let selected = sidebar_selection(&theme, None);
                let face = backdrop.mix(selected.fill, f64::from(selected.fill.a));
                assert!(contrast_ratio(theme.colors.tab_text_active, face) >= 4.5);
            }
        }
    }

    #[test]
    fn sidebar_selection_tints_only_the_glow_and_keeps_titles_readable() {
        for dark in [false, true] {
            for accent in ACCENTS {
                let theme = look(accent, dark);
                let selection = sidebar_selection(&theme, None);
                assert_eq!(selection, sidebar_selection(&theme, Some(theme.colors.accent)));
                let red = sidebar_selection(&theme, Some(Rgba::hex(0xBB2541)));
                let blue = sidebar_selection(&theme, Some(Rgba::hex(0x226FCC)));
                assert_ne!(red.glow, blue.glow);
                assert_eq!(red.fill, blue.fill);
                let fill = selection.fill;
                let check = |base: Rgba| {
                    let face = base.mix(fill, f64::from(fill.a));
                    assert!(contrast_ratio(theme.colors.tab_text_active, face) >= 4.5);
                };
                for base in shell_colours(&theme, None, false) {
                    check(base);
                }
                for stop in [Rgba::BLACK, Rgba::WHITE, Rgba::hex(0xAA2478), Rgba::hex(0x37AFE0)] {
                    let base = theme.colors.shell_tint;
                    let layer = workspace_paint(stop, 1.0, base, theme.colors.tab_text);
                    check(base.mix(stop, f64::from(layer.a)));
                }
            }
        }
    }
}

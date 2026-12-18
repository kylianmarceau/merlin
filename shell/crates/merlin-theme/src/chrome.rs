//! Colours worked out from a site, a workspace or the glass settings
//! (`tokens.ts`): the toolbar in a site's colour, the glass plates, the New
//! Tab falcon and the pinned tiles.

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

/// The least contrast a space's own colour keeps as the falcon's paint.
const FALCON_CONTRAST: f64 = 3.0;

/// New Tab's painted falcon and the colour behind its card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartFalcon {
    pub paint: Rgba,
    pub shade: Rgba,
    pub light: Rgba,
    pub fields: [Rgba; 2],
    pub area_light: Rgba,
}

/// The falcon in the space's colour: its own if it has one, else the accent.
pub fn start_falcon(mode: Mode, accent: Accent, space_color: Option<&str>) -> StartFalcon {
    let dark = mode.is_dark();
    let a = scale(accent).shades(mode);
    let (mut paint, mut ring) = (a.base, a.ring);
    if let Some(space) = space_color.and_then(Rgba::parse_opaque_hex) {
        // A custom colour can be as dark as the page: lift it until the falcon reads.
        paint =
            readable(space, if dark { dark_ink(850) } else { ink(25) }, if dark { white() } else { black() }, FALCON_CONTRAST);
        ring = paint.mix(if dark { black() } else { white() }, if dark { 0.3 } else { 0.35 });
    }
    StartFalcon {
        paint,
        shade: paint.mix(black(), if dark { 0.32 } else { 0.38 }),
        light: paint.mix(white(), if dark { 0.38 } else { 0.48 }),
        fields: [with_alpha(paint, if dark { 0.135 } else { 0.153 }), with_alpha(ring, if dark { 0.09 } else { 0.117 })],
        area_light: with_alpha(if dark { paint } else { ring }, if dark { 0.045 } else { 0.081 }),
    }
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

// Glass. Settings › Appearance › Interface style: Glass draws popovers and
// menus in Liquid Glass (macOS 26 and later); Classic draws them solid.
// Transparency runs in two even halves: below the middle a colour layer over
// the glass thickens it towards a solid panel; above it the regular glass
// fades into the clear one. The middle uses Ardia's regular glass and tint.

/// How a window draws its glass.
#[derive(Clone, Debug, PartialEq)]
pub struct GlassLook {
    /// Glass is chosen and macOS can draw it.
    pub on: bool,
    /// Glass is chosen: the shell shows the desktop through it, even before macOS 26.
    pub translucent: bool,
    /// How much of the workspace colour the glass takes, 0 to 1.
    pub tint: f64,
    /// 0 frosted, 1 clear.
    pub transparency: f64,
    pub workspace_color: Option<Rgba>,
}

/// Classic: solid panels.
pub fn classic_look() -> GlassLook {
    GlassLook { on: false, translucent: true, tint: 0.0, transparency: 0.5, workspace_color: None }
}

// Control and panel tints adapted from Ardia's Glass.tsx (Apache-2.0, see NOTICE).
const SOLID: f64 = 0.95;
const MIDDLE: f64 = 0.5;
const TINT_LIFT: f64 = 0.25;
const CONTROL_SHARE: f64 = 0.15;
const PANEL_SHARE: f64 = 0.15;
const PANEL_TINT: f64 = 0.575;
pub const CONTROL_GLASS_STRENGTH: f64 = 0.5;
/// Minimum backing for text over a page, including on regular glass.
pub const LEGIBLE_GLASS: f64 = 0.72;
/// The colour layer over clear glass in popovers.
pub const ANCHORED_GLASS: f64 = 0.82;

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

/// A popover or panel in glass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelGlass {
    /// The colour layer over the glass.
    pub fill: Rgba,
    /// How far the regular glass has faded into clear, 0 to 1.
    pub fade: f64,
    /// The colour the glass itself takes.
    pub tint: Rgba,
}

pub fn panel_glass(mode: Mode, accent: Accent, look: &GlassLook, backing: f64) -> PanelGlass {
    let t = look.transparency.clamp(0.0, 1.0);
    let fade = if t > MIDDLE { (t - MIDDLE) / (1.0 - MIDDLE) } else { 0.0 };
    // A popover can straddle a dark sidebar and a white page: keep the
    // backing across the slider, revealing the material down to its floor.
    let solid = if backing > 0.0 { 1.0 - (1.0 - backing) * t.powi(4) } else { SOLID * (1.0 - t / MIDDLE).max(0.0) };
    let color = glass_base(mode).mix(look.workspace_color.unwrap_or(scale(accent).shades(mode).base), look.tint * PANEL_SHARE);
    PanelGlass { fill: with_alpha(color, thousandths(solid)), fade: thousandths(fade), tint: with_alpha(color, PANEL_TINT) }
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

/// The window shell's tint over its vibrancy: more transparent glass shows
/// more of the desktop; Classic is opaque. An opaque tint stays as it is.
pub fn shell_tint_for(tint: Rgba, look: &GlassLook) -> Rgba {
    if tint.a >= 1.0 {
        return tint;
    }
    let alpha = if look.translucent { (tint.a as f64 + (0.5 - look.transparency) * 0.28).min(1.0) } else { 1.0 };
    with_alpha(tint, thousandths(alpha))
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

/// The selected sidebar row lets the window show through its cool glass.
/// The light around it picks up the site's or Space's hue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarSelection {
    pub fill: Rgba,
    pub edge: Rgba,
    pub glint: Rgba,
    pub glow: Rgba,
}

pub fn sidebar_selection(theme: &Theme, tint: Option<Rgba>) -> SidebarSelection {
    let tint = tint.unwrap_or(theme.colors.accent);
    if theme.dark() {
        SidebarSelection {
            fill: Rgba::hexa(0xB0C9FF, 0x21),
            edge: Rgba::hexa(0xE3ECFF, 0x50),
            glint: Rgba::hexa(0xFFFFFF, 0x28),
            glow: tint.mix(Rgba::WHITE, 0.8),
        }
    } else {
        SidebarSelection {
            fill: Rgba::new(248, 251, 255, 0.76),
            edge: Rgba::new(56, 83, 125, 0.24),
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

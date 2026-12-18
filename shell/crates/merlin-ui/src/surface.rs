//! Surfaces (`Panel.tsx`, `PopoverSurface.tsx`, `Glass.tsx`,
//! `GlassFill.tsx`, `Layer.tsx`): raised panels with real
//! shadows, Liquid Glass or a solid panel as Settings › Appearance says,
//! vibrancy, and the overlay layers.

use gpui::{
    AnyElement, App, BackdropAppearance, BoxShadow, Div, Hsla, LiquidGlassStyle, PathBuilder, Pixels, VisualEffect,
    VisualEffectBlending, VisualEffectMaterial, VisualEffectState, Window, canvas, deferred, div, liquid_glass, point,
    prelude::*, px, visual_effect,
};
use merlin_theme::chrome::{
    ANCHORED_GLASS, GlassState, LEGIBLE_GLASS, control_glass, dropdown_glass, native_panel_glass, panel_glass,
};
use merlin_theme::tokens::{geometry, layer, shadow};
use merlin_theme::{Rgba, Role, Theme};
use smallvec::SmallVec;

use crate::style::{Radius, Tokens, color, pt, theme};

/// `shadow` in `tokens.ts`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Elevation {
    None,
    Card,
    Tab,
    TabGlow,
    #[default]
    Popover,
    Menu,
    Dialog,
}

impl Elevation {
    pub const fn shadow(self) -> shadow::Shadow {
        match self {
            Self::None => shadow::NONE,
            Self::Card => shadow::CARD,
            Self::Tab => shadow::TAB,
            Self::TabGlow => shadow::TAB_GLOW,
            Self::Popover => shadow::POPOVER,
            Self::Menu => shadow::MENU,
            Self::Dialog => shadow::DIALOG,
        }
    }
}

/// A native layer shadow as GPUI draws it. `CALayer.shadowRadius` is the
/// Gaussian sigma GPUI's blur radius takes, so radii port one to one. Dark
/// mode doubles the strength, as `Panel.tsx` does.
pub fn drop_shadow(elevation: Elevation, theme: &Theme) -> Vec<BoxShadow> {
    shadow_of(elevation.shadow(), theme.colors.get(Role::ShadowColor), theme.dark())
}

/// A shadow in any colour.
pub fn shadow_of(drop: shadow::Shadow, tint: Rgba, dark: bool) -> Vec<BoxShadow> {
    if drop.opacity <= 0.0 {
        return Vec::new();
    }
    let strength = if dark { (drop.opacity * 2.0).min(1.0) } else { drop.opacity };
    let mut ink: Hsla = color(tint);
    ink.a *= strength;
    vec![BoxShadow {
        color: ink,
        offset: point(px(0.0), pt(drop.offset_y)),
        blur_radius: pt(drop.radius),
        spread_radius: px(0.0),
        inset: false,
    }]
}

/// Where a popover's arrow sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Arrow {
    #[default]
    None,
    /// On the top edge, pointing up at a control above.
    Top,
    /// On the bottom edge, pointing down at a control below.
    Bottom,
}

/// A popover's surface, drawn behind its content and filling its parent:
/// Liquid Glass in the window's tint and transparency, or a solid panel
/// with an edge and a shadow. The arrow, when there is one, sits in a strip
/// `ARROW_HEIGHT` tall on its edge; content leaves that strip clear.
#[derive(IntoElement)]
pub struct PopoverSurface {
    arrow: Arrow,
    arrow_x: f32,
    radius: f32,
    fill: Role,
    elevation: Elevation,
    glass_floor: f64,
    dropdown: bool,
}

debug_fields!(PopoverSurface { arrow, arrow_x, radius, fill, elevation, glass_floor, dropdown });

impl Default for PopoverSurface {
    fn default() -> Self {
        Self {
            arrow: Arrow::None,
            arrow_x: 0.0,
            radius: Radius::Bubble.value(),
            fill: Role::SurfacePopoverSolid,
            elevation: Elevation::Popover,
            glass_floor: 0.0,
            dropdown: false,
        }
    }
}

impl PopoverSurface {
    pub fn new() -> Self {
        Self::default()
    }

    /// Anchored dropdowns share a clear material, including the arrow.
    /// Keep a denser colour layer where macOS cannot composite the lens.
    pub fn dropdown() -> Self {
        Self { dropdown: true, glass_floor: ANCHORED_GLASS, ..Self::default() }
    }

    /// An arrow on `edge`, its tip `x` from the left.
    pub fn arrow(mut self, edge: Arrow, x: f32) -> Self {
        self.arrow = edge;
        self.arrow_x = x;
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// The solid fill with Classic.
    pub fn fill(mut self, fill: Role) -> Self {
        self.fill = fill;
        self
    }

    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    /// The least colour layer over the glass, 0 to 1.
    pub fn glass_floor(mut self, floor: f64) -> Self {
        self.glass_floor = floor;
        self
    }
}

impl RenderOnce for PopoverSurface {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let glass = theme.glass.on;
        let native = glass && window.composites_liquid_glass();
        let tinted = if native && self.dropdown {
            dropdown_glass(&theme)
        } else if native {
            native_panel_glass(&theme, false)
        } else {
            panel_glass(theme.mode, theme.accent, &theme.glass, self.glass_floor)
        };
        let fill = if glass { color(tinted.fill) } else { color(theme.colors.get(self.fill)) };
        let edge = color(if native { Rgba::TRANSPARENT } else { theme.colors.get(Role::SurfaceBorder) });
        let arrow_h = pt(geometry::ARROW_HEIGHT);
        let radius = pt(self.radius);
        // Clear glass refracts the page but leaves large type recognizable.
        // Mix in the system's in-window blur *below* the lens so its rim,
        // the search editor and the menu rows all remain sharp.
        let blur = || {
            (native && self.dropdown && theme.glass.blur > 0.0).then(|| {
                visual_effect(VisualEffectMaterial::Popover)
                    .blending(VisualEffectBlending::WithinWindow)
                    .state(VisualEffectState::Active)
                    .appearance(if theme.dark() { BackdropAppearance::Dark } else { BackdropAppearance::Light })
                    .absolute()
                    .inset_0()
                    .opacity(theme.glass.blur.clamp(0.0, 1.0) as f32)
            })
        };

        let mut body = div().absolute().left_0().right_0().top_0().bottom_0().rounded(radius);
        match self.arrow {
            Arrow::Top => body = body.top(arrow_h),
            Arrow::Bottom => body = body.bottom(arrow_h),
            Arrow::None => {}
        }
        let mut body = body.shadow(if native && self.elevation != Elevation::None {
            material_shadow(true, theme.dark())
        } else {
            drop_shadow(self.elevation, &theme)
        });
        if glass {
            body = body.shadow_outside_only().when_some(blur(), |body, effect| body.child(effect.rounded(radius)));
            // Native panels use just one style. Only the fallback crossfades.
            let fade = tinted.fade as f32;
            let tint = gpui::Rgba::from(color(tinted.tint));
            if fade < 1.0 {
                body = body.child(glass_layer(LiquidGlassStyle::Regular, tint, 1.0 - fade, radius));
            }
            if fade > 0.0 {
                body = body.child(glass_layer(LiquidGlassStyle::Clear, tint, fade, radius));
            }
        }
        let body = body
            .child(div().absolute().inset_0().rounded(radius).bg(fill).border(pt(geometry::HAIRLINE / 2.0)).border_color(edge));

        let mut surface = div().absolute().inset_0().child(body);
        if self.arrow != Arrow::None {
            let style = if tinted.fade == 1.0 { LiquidGlassStyle::Clear } else { LiquidGlassStyle::Regular };
            surface = surface.child(arrow(self.arrow, self.arrow_x, fill, edge, glass.then_some((style, tinted.tint)), blur()));
        }
        surface
    }
}

fn glass_layer(style: LiquidGlassStyle, tint: gpui::Rgba, alpha: f32, radius: Pixels) -> impl IntoElement {
    liquid_glass().absolute().inset_0().style(style).tint(tint).alpha(alpha).corner_radius(radius)
}

/// The arrow: a triangle in the surface's fill whose two outer sides
/// carry its edge, so it reads as part of one outline.
fn arrow(
    edge: Arrow,
    x: f32,
    fill: Hsla,
    line: Hsla,
    glass: Option<(LiquidGlassStyle, Rgba)>,
    blur: Option<VisualEffect>,
) -> AnyElement {
    let w = geometry::ARROW_WIDTH;
    let h = geometry::ARROW_HEIGHT + geometry::HAIRLINE;
    let up = edge == Arrow::Top;
    // The base overlaps the body by a hairline so no seam shows.
    let base_y = if up { h } else { 0.0 };
    let tip_y = if up { 0.0 } else { h };
    let mut strip = div().absolute().left(pt(x - w / 2.0)).w(pt(w)).h(pt(h));
    strip = if up { strip.top_0() } else { strip.bottom_0() };
    if let Some((style, tint)) = glass {
        let corners = if up { [[0.0, 1.0], [0.5, 0.0], [1.0, 1.0]] } else { [[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]] };
        if let Some(blur) = blur {
            strip = strip.child(blur.triangle(corners));
        }
        strip =
            strip.child(liquid_glass().absolute().inset_0().style(style).tint(gpui::Rgba::from(color(tint))).triangle(corners));
    }
    let shape = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let o = bounds.origin;
            let at = |dx: f32, dy: f32| point(o.x + pt(dx), o.y + pt(dy));
            let mut body = PathBuilder::fill();
            body.move_to(at(0.0, base_y));
            body.line_to(at(w / 2.0, tip_y));
            body.line_to(at(w, base_y));
            body.close();
            if let Ok(path) = body.build() {
                window.paint_path(path, fill);
            }
            let mut sides = PathBuilder::stroke(pt(geometry::HAIRLINE / 2.0));
            sides.move_to(at(0.0, base_y));
            sides.line_to(at(w / 2.0, tip_y));
            sides.line_to(at(w, base_y));
            if let Ok(path) = sides.build() {
                window.paint_path(path, line);
            }
        },
    )
    .absolute()
    .inset_0();
    strip.child(shape).into_any_element()
}

/// A raised surface with a real shadow (`Panel.tsx`). With `glass` it is
/// Liquid Glass when Settings chooses Glass, and an opaque panel with an
/// edge and a shadow with Classic; `fill` applies only to the solid one.
#[derive(IntoElement)]
pub struct Panel {
    base: Div,
    fill: Role,
    radius: Radius,
    border: Option<Role>,
    elevation: Elevation,
    glass: bool,
    glass_floor: f64,
    children: SmallVec<[AnyElement; 2]>,
}

debug_fields!(Panel { fill, radius, border, elevation, glass, glass_floor });

impl Panel {
    pub fn new() -> Self {
        Self {
            base: div(),
            fill: Role::SurfacePopover,
            radius: Radius::Popover,
            border: Some(Role::SurfaceBorder),
            elevation: Elevation::Popover,
            glass: false,
            glass_floor: LEGIBLE_GLASS,
            children: SmallVec::new(),
        }
    }

    pub fn fill(mut self, fill: Role) -> Self {
        self.fill = fill;
        self
    }

    pub fn radius(mut self, radius: Radius) -> Self {
        self.radius = radius;
        self
    }

    /// The edge's colour, or none.
    pub fn border(mut self, border: Option<Role>) -> Self {
        self.border = border;
        self
    }

    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    /// Liquid Glass when Settings chooses Glass.
    pub fn glass(mut self, glass: bool) -> Self {
        self.glass = glass;
        self
    }

    /// With glass, the least backing across Transparency settings.
    pub fn glass_floor(mut self, floor: f64) -> Self {
        self.glass_floor = floor;
        self
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Panel {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for Panel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Panel {
    fn render(mut self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let r = pt(self.radius.value());
        // Its own children are placed inside it; a position the caller set
        // (a card absolutely behind a row) stays.
        if self.base.style().position.is_none() {
            self.base = self.base.relative();
        }
        if self.glass && theme.glass.on {
            return self
                .base
                .child(PopoverSurface::new().radius(self.radius.value()).elevation(self.elevation).glass_floor(self.glass_floor))
                .children(self.children);
        }
        let mut panel = self.base.rounded(r).fill(self.fill, &theme).shadow(drop_shadow(self.elevation, &theme));
        if let Some(border) = self.border {
            panel = panel.edge(border, &theme);
        }
        panel.children(self.children)
    }
}

/// macOS vibrancy behind its children (`Glass.tsx`): the desktop through
/// the sidebar (`BehindWindow`), or the page through a popover
/// (`WithinWindow`). A tint keeps text legible over busy wallpapers.
pub fn glass(
    material: VisualEffectMaterial,
    blending: VisualEffectBlending,
    tint: Option<Role>,
    radius: Radius,
    theme: &Theme,
) -> Div {
    let r = pt(radius.value());
    let mut glass = div().relative().child(visual_effect(material).blending(blending).absolute().inset_0().rounded(r));
    if radius != Radius::None {
        glass = glass.rounded(r).overflow_hidden();
    }
    if let Some(tint) = tint {
        glass = glass.child(div().absolute().inset_0().rounded(r).fill(tint, theme));
    }
    glass
}

/// Two shadows sit outside the material, so they never muddy its centre.
fn material_shadow(panel: bool, dark: bool) -> Vec<BoxShadow> {
    let scale = if panel { shadow::GLASS_PANEL_SCALE } else { shadow::GLASS_CONTROL_SCALE };
    let tint = Rgba::BLACK.with_alpha(if panel || dark { 1.0 } else { 0.5 });
    shadow::GLASS
        .into_iter()
        .flat_map(|mut drop| {
            drop.offset_y *= scale;
            drop.radius *= scale;
            shadow_of(drop, tint, false)
        })
        .collect()
}

/// Resolve the tint during layout. This is when the window's Space theme
/// is in scope, even for tiles built eagerly by the tab strip.
#[derive(IntoElement)]
struct ControlGlass {
    radius: f32,
    state: GlassState,
    group: Option<u64>,
    strength: f32,
}

impl RenderOnce for ControlGlass {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let tint = control_glass(theme.mode, theme.accent, &theme.glass, self.state);
        liquid_glass()
            .absolute()
            .inset_0()
            .style(LiquidGlassStyle::InteractiveClear)
            .tint(gpui::Rgba::from(color(tint)))
            .alpha(self.strength)
            .corner_radius(pt(self.radius))
            .when_some(self.group, |plate, group| plate.group_id(group))
    }
}

/// A single clear plate. Sibling tiles can share a native container.
pub fn control_plate(radius: f32, state: GlassState, group: Option<u64>, theme: &Theme) -> AnyElement {
    clear_plate(radius, state, group, CONTROL_GLASS_STRENGTH as f32, theme)
}

/// For controls over a rounded glass panel or dock, let AppKit blend
/// the clear material. Partial opacity here would flatten the two layers.
pub fn inset_control_plate(radius: f32, state: GlassState, theme: &Theme) -> AnyElement {
    clear_plate(radius, state, None, 1.0, theme)
}

fn clear_plate(radius: f32, state: GlassState, group: Option<u64>, strength: f32, theme: &Theme) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .rounded(pt(radius))
        .shadow(material_shadow(false, theme.dark()))
        .shadow_outside_only()
        .child(ControlGlass { radius, state, group, strength })
        .into_any_element()
}

/// Search on the solid Settings navigation rail uses a stronger tint.
pub fn command_plate(radius: f32, theme: &Theme) -> AnyElement {
    let panel = native_panel_glass(theme, true);
    div()
        .absolute()
        .inset_0()
        .rounded(pt(radius))
        .shadow(material_shadow(false, theme.dark()))
        .shadow_outside_only()
        .child(glass_layer(LiquidGlassStyle::Regular, color(panel.tint).into(), 1.0, pt(radius)))
        .child(div().absolute().inset_0().rounded(pt(radius)).bg(color(panel.fill)))
        .into_any_element()
}

/// How much of a control's glass plate shows by default.
pub use merlin_theme::chrome::CONTROL_GLASS_STRENGTH;

/// The highlight behind a row or control that is hovered, pressed or chosen
/// (`GlassFill.tsx`): a Liquid Glass plate with Glass, a flat wash with
/// Classic, or nothing. Never takes a click.
pub fn glass_fill(
    radius: f32,
    state: GlassState,
    classic: Option<Role>,
    dark: Option<bool>,
    strength: f64,
    theme: &Theme,
) -> Option<AnyElement> {
    let r = pt(radius);
    if !theme.glass.on {
        if state == GlassState::Rest {
            return None;
        }
        return classic.map(|wash| div().absolute().inset_0().rounded(r).fill(wash, theme).into_any_element());
    }
    let shown_dark = dark.unwrap_or(theme.dark());
    let mode = if shown_dark { merlin_theme::palette::Mode::Dark } else { merlin_theme::palette::Mode::Light };
    let tint = control_glass(mode, theme.accent, &theme.glass, state);
    Some(
        liquid_glass()
            .absolute()
            .inset_0()
            .style(LiquidGlassStyle::Clear)
            .tint(gpui::Rgba::from(color(tint)))
            .alpha(strength as f32)
            .corner_radius(r)
            .into_any_element(),
    )
}

/// The overlay layers, bottom to top (`Layer.tsx`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Content,
    Chrome,
    Sheet,
    Dialog,
    Popover,
    Activity,
}

impl Level {
    /// The layer's place in `tokens.ts`.
    pub const fn order(self) -> f32 {
        match self {
            Self::Content => layer::CONTENT,
            Self::Chrome => layer::CHROME,
            Self::Sheet => layer::SHEET,
            Self::Dialog => layer::DIALOG,
            Self::Popover => layer::POPOVER,
            Self::Activity => layer::ACTIVITY,
        }
    }
}

/// One overlay layer over the whole window: drawn after everything else in
/// its level's order, passing clicks through wherever nothing is drawn.
pub fn layer(level: Level, child: impl IntoElement) -> impl IntoElement {
    deferred(div().absolute().inset_0().child(child)).with_priority(level.order() as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_stack_in_token_order() {
        let levels = [Level::Content, Level::Chrome, Level::Sheet, Level::Dialog, Level::Popover, Level::Activity];
        assert!(levels.windows(2).all(|pair| pair[0].order() < pair[1].order()));
    }

    #[test]
    fn dark_mode_doubles_a_shadow_and_none_draws_nothing() {
        let ink = Rgba::hex(0x000000);
        let light = shadow_of(shadow::POPOVER, ink, false);
        let dark = shadow_of(shadow::POPOVER, ink, true);
        assert!((dark[0].color.a - light[0].color.a * 2.0).abs() < 1e-6);
        // Sigma ports one to one.
        assert_eq!(light[0].blur_radius, pt(shadow::POPOVER.radius));
        assert!(shadow_of(shadow::NONE, ink, false).is_empty());
    }
}

//! What colours the window's shell, under the tabs (`BrowserWindow.tsx`'s
//! `ShellTint` and `ui/WorkspaceTint.tsx`): with Glass the desktop through
//! the sidebar's vibrancy; over it the base tint, or a site's own shell
//! colour; over that the space's colours, each on its own side, and their
//! texture; and over all of them, while the window isn't in front, an
//! opaque lighter cover.

use std::time::Instant;

use gpui::{
    AnyElement, App, BackdropAppearance, Bounds, ElementId, PathBuilder, Pixels, VisualEffectBlending, VisualEffectMaterial,
    Window, canvas, div, linear_color_stop, linear_gradient, point, prelude::*, visual_effect,
};
use merlin_state::workspace_theme::WorkspaceTheme;
use merlin_theme::chrome::{SiteChrome, texture_ink};
use merlin_theme::{Role, Theme};
use merlin_ui::blend_picture::{blend_picture, blend_sample};
use merlin_ui::shell_wash::{FadeState, Look, ShellFade, Wash, blend};
use merlin_ui::style::{color, pt, theme};

/// One colour melts into the next: another space's as the tabs slide, a new
/// one chosen for this space, or a site's own.
pub fn use_shell_fade(
    active_space: Option<&str>,
    chrome: &SiteChrome,
    space: Option<&WorkspaceTheme>,
    window: &mut Window,
    cx: &mut App,
) -> Option<ShellFade> {
    use_look_fade("shell-fade", active_space, Look::of(chrome, space), window, cx)
}

fn use_look_fade(
    id: impl Into<ElementId>,
    space: Option<&str>,
    look: Look,
    window: &mut Window,
    cx: &mut App,
) -> Option<ShellFade> {
    let reduce = theme(cx).reduce_motion;
    let state = window.use_keyed_state(id, cx, |_, _| FadeState::default());
    let fade = state.update(cx, |state, _| state.step(space, look, reduce, Instant::now()));
    if fade.is_some() {
        window.request_animation_frame();
    }
    fade
}

/// A space's colour as its window will wear it, filling its parent, whose
/// corners are `round`: for the little window Settings shows it in, and the
/// cards of the spaces Arc has.
pub fn colour_sample(
    id: impl Into<ElementId>,
    space: Option<&WorkspaceTheme>,
    round: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let look = Look { space: space.cloned(), site: None };
    let fade = use_look_fade(id, None, look.clone(), window, cx);
    let theme = theme(cx);
    let blending = VisualEffectBlending::BehindWindow;
    let mut layers = div().absolute().inset_0();
    if let Some(fade) = &fade {
        layers = layers.child(painted(fade.from.clone(), &theme, blending, Some(round), cx));
    }
    let shown = fade.map_or(1.0, |fade| fade.progress as f32);
    layers.child(painted(look, &theme, blending, Some(round), cx).opacity(shown)).into_any_element()
}

/// A look painted rather than composited: its base tint, then its colours
/// and texture. A `sample` lets nothing behind it show through, and has
/// corners this round.
fn painted(look: Look, theme: &Theme, blending: VisualEffectBlending, sample: Option<f32>, cx: &mut App) -> gpui::Div {
    let (solid, round) = (sample.is_some(), pt(sample.unwrap_or(0.0)));
    let [start, end] = look.ends(theme, blending).map(|end| if solid { end.with_alpha(1.0) } else { end });
    let tint = if start == end {
        gpui::solid_background(color(start))
    } else {
        linear_gradient(135.0, linear_color_stop(color(start), 0.0), linear_color_stop(color(end), 1.0))
    };
    let layers = div().absolute().inset_0().rounded(round).bg(tint);
    let Some(space) = look.space else { return layers };
    let see_through = theme.glass.translucent && !solid;
    let (blended, corners) = (blend(&space, theme.mode), gpui::Corners::all(round));
    let colours = match sample {
        Some(_) => blend_sample(&blended, corners, cx).into_any_element(),
        None => blend_picture(&blended, corners, cx).into_any_element(),
    };
    layers
        .child(div().absolute().inset_0().opacity(if see_through { space.opacity() as f32 } else { 1.0 }).child(colours))
        .child(canvas(|_, _, _| {}, move |bounds, (), window, _| paint_texture(&space, bounds, window)).absolute().inset_0())
}

/// The shell's colour layers; `inactive` runs 0 to 1 as the window leaves
/// the front, and `fade` is the space's colour on its way in.
pub fn shell_backdrop(
    chrome: &SiteChrome,
    space: Option<&WorkspaceTheme>,
    fade: Option<&ShellFade>,
    inactive: f64,
    blending: VisualEffectBlending,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let look = Look::of(chrome, space);
    if theme.glass.on {
        // A painted tint between native vibrancy and a half-strength plate
        // forces GPUI to substitute a painted fallback. Keep the colour,
        // texture and inactive wash inside the native backdrop instead.
        let mut cover = theme.colors.get(Role::ShellInactive);
        cover.a *= inactive as f32;
        let mut wash = Wash::of(&look, &theme, blending);
        if let Some(fade) = fade {
            wash = Wash::of(&fade.from, &theme, blending).towards(&wash, fade.progress as f32);
        }
        return visual_effect(VisualEffectMaterial::Sidebar)
            .blending(blending)
            .appearance(if theme.dark() { BackdropAppearance::Dark } else { BackdropAppearance::Light })
            .layers(wash.layers(cover))
            .absolute()
            .inset_0()
            .into_any_element();
    }
    let mut painted = |look: Look| painted(look, &theme, blending, None, cx);
    let progress = fade.map_or(1.0, |fade| fade.progress as f32);
    // An opaque colour comes in over the last one; one the desktop shows
    // through would be twice as dense with both whole.
    let leaving = if theme.glass.translucent { 1.0 - progress } else { 1.0 };
    div()
        .absolute()
        .inset_0()
        // Glass lets the desktop through the shell; Classic is solid.
        .when(theme.glass.translucent, |layers| layers.child(vibrancy(blending)))
        .children(fade.map(|fade| painted(fade.from.clone()).opacity(leaving)))
        .child(painted(look).opacity(progress))
        .when(inactive > 0.0, |layers| {
            layers.child(div().absolute().inset_0().bg(color(theme.colors.get(Role::ShellInactive))).opacity(inactive as f32))
        })
        .into_any_element()
}

/// The sidebar's material, filling its parent.
fn vibrancy(blending: VisualEffectBlending) -> impl IntoElement {
    visual_effect(VisualEffectMaterial::Sidebar).blending(blending).absolute().inset_0()
}

/// The lines of a space's texture.
fn paint_texture(space: &WorkspaceTheme, bounds: Bounds<Pixels>, window: &mut Window) {
    let Some(stripes) = space.stripes() else { return };
    let (width, height) = (f64::from(f32::from(bounds.size.width)), f64::from(f32::from(bounds.size.height)));
    let ink = color(texture_ink(stripes.alpha * space.grain()));
    let mut lines = PathBuilder::stroke(pt(stripes.width as f32));
    let (left, top) = (bounds.origin.x, bounds.origin.y);
    let at = |x: f64, y: f64| point(left + pt(x as f32), top + pt(y as f32));
    let mut start = -height;
    while start < width + height {
        lines.move_to(at(start, 0.0));
        lines.line_to(at(start + height * stripes.slant, height));
        if stripes.crossed {
            lines.move_to(at(start, height));
            lines.line_to(at(start + height, 0.0));
        }
        start += stripes.spacing;
    }
    if let Ok(path) = lines.build() {
        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| window.paint_path(path, ink));
    }
}

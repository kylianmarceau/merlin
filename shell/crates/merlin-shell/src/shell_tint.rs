//! What colours the window's shell, under the tabs (`BrowserWindow.tsx`'s
//! `ShellTint` and `ui/WorkspaceTint.tsx`): with Glass the desktop through
//! the sidebar's vibrancy; over it the base tint, or a site's own shell
//! colour; under that tint the space's gradient and texture; and over all
//! of them, while the window isn't in front, an opaque lighter cover.

use std::time::Instant;

use gpui::{
    AnyElement, App, BackdropAppearance, Bounds, PathBuilder, Pixels, VisualEffectBlending, VisualEffectMaterial, Window, canvas,
    div, fill, linear_color_stop, linear_gradient, point, prelude::*, visual_effect,
};
use merlin_state::workspace_theme::{WorkspaceTheme, stretched_ramp};
use merlin_theme::chrome::{SiteChrome, texture_ink, workspace_paint};
use merlin_theme::color::Rgba;
use merlin_theme::{Role, Theme};
use merlin_ui::shell_wash::{FadeState, Look, ShellFade, Wash};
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

fn use_look_fade(id: &'static str, space: Option<&str>, look: Look, window: &mut Window, cx: &mut App) -> Option<ShellFade> {
    let reduce = theme(cx).reduce_motion;
    let state = window.use_keyed_state(id, cx, |_, _| FadeState::default());
    let fade = state.update(cx, |state, _| state.step(space, look, reduce, Instant::now()));
    if fade.is_some() {
        window.request_animation_frame();
    }
    fade
}

/// A space's colour as its window will wear it, filling its parent: for the
/// little window Settings shows it in.
pub fn colour_sample(id: &'static str, space: Option<&WorkspaceTheme>, window: &mut Window, cx: &mut App) -> AnyElement {
    let look = Look { space: space.cloned(), site: None };
    let fade = use_look_fade(id, None, look.clone(), window, cx);
    let theme = theme(cx);
    let ink = theme.colors.tab_text;
    let blending = VisualEffectBlending::BehindWindow;
    let mut layers = div().absolute().inset_0();
    if let Some(fade) = &fade {
        layers = layers.child(painted(fade.from.clone(), &theme, blending, ink, true));
    }
    let shown = fade.map_or(1.0, |fade| fade.progress as f32);
    layers.child(painted(look, &theme, blending, ink, true).opacity(shown)).into_any_element()
}

/// A look painted rather than composited: its base tint, then its gradient
/// and texture. `solid` where nothing behind it may show through.
fn painted(look: Look, theme: &Theme, blending: VisualEffectBlending, ink: Rgba, solid: bool) -> gpui::Div {
    let [start, end] = look.ends(theme, blending).map(|end| if solid { end.with_alpha(1.0) } else { end });
    let tint = if start == end {
        gpui::solid_background(color(start))
    } else {
        linear_gradient(135.0, linear_color_stop(color(start), 0.0), linear_color_stop(color(end), 1.0))
    };
    div().absolute().inset_0().bg(tint).children(look.space.map(|space| {
        canvas(|_, _, _| {}, move |bounds, (), window, _| paint_workspace(&space, start, ink, bounds, window))
            .absolute()
            .inset_0()
    }))
}

/// The shell's colour layers; `inactive` runs 0 to 1 as the window leaves
/// the front, and `fade` is the space's colour on its way in.
pub fn shell_backdrop(
    chrome: &SiteChrome,
    space: Option<&WorkspaceTheme>,
    fade: Option<&ShellFade>,
    inactive: f64,
    blending: VisualEffectBlending,
    cx: &App,
) -> AnyElement {
    let theme = theme(cx);
    let look = Look::of(chrome, space);
    let ink = theme.colors.tab_text;
    if theme.glass.on {
        // A painted tint between native vibrancy and a half-strength plate
        // forces GPUI to substitute a painted fallback. Keep the colour,
        // texture and inactive wash inside the native backdrop instead.
        let mut cover = theme.colors.get(Role::ShellInactive);
        cover.a *= inactive as f32;
        let mut wash = Wash::of(&look, &theme, blending, ink);
        if let Some(fade) = fade {
            wash = Wash::of(&fade.from, &theme, blending, ink).towards(&wash, fade.progress as f32);
        }
        return visual_effect(VisualEffectMaterial::Sidebar)
            .blending(blending)
            .appearance(if theme.dark() { BackdropAppearance::Dark } else { BackdropAppearance::Light })
            .layers(wash.layers(cover))
            .absolute()
            .inset_0()
            .into_any_element();
    }
    let painted = |look: Look| painted(look, &theme, blending, ink, false);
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

/// The space's gradient, one to three colours at its angle, and its texture's lines.
fn paint_workspace(space: &WorkspaceTheme, base: Rgba, text: Rgba, bounds: Bounds<Pixels>, window: &mut Window) {
    let stops: Vec<Rgba> = space.stops.iter().filter_map(|stop| Rgba::parse(stop)).collect();
    let Some(&first) = stops.first() else { return };
    let opacity = space.opacity();
    let shown = |c| color(workspace_paint(c, opacity, base, text));
    let (width, height) = (f64::from(f32::from(bounds.size.width)), f64::from(f32::from(bounds.size.height)));
    let (angle, from, to) = stretched_ramp(space.angle, width, height);
    let (angle, from, to) = (angle as f32, from as f32, to as f32);
    match stops.as_slice() {
        [_] => window.paint_quad(fill(bounds, shown(first))),
        [a, b] => window.paint_quad(fill(
            bounds,
            linear_gradient(angle, linear_color_stop(shown(*a), from), linear_color_stop(shown(*b), to)),
        )),
        [a, b, c, ..] => {
            // Two stops at a time: the first half, then the second over it, rising from clear.
            let middle = (from + to) / 2.0;
            window.paint_quad(fill(
                bounds,
                linear_gradient(angle, linear_color_stop(shown(*a), from), linear_color_stop(shown(*b), middle)),
            ));
            let mut clear = shown(*b);
            clear.a = 0.0;
            let behind = base.mix(*b, f64::from(shown(*b).a));
            let over = color(workspace_paint(*c, opacity, behind, text));
            window
                .paint_quad(fill(bounds, linear_gradient(angle, linear_color_stop(clear, middle), linear_color_stop(over, to))));
        }
        [] => {}
    }
    let Some(stripes) = space.stripes() else { return };
    let ink = color(texture_ink(stripes.alpha * opacity));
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

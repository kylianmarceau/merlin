//! What colours the window's shell, under the tabs (`BrowserWindow.tsx`'s
//! `ShellTint` and `ui/WorkspaceTint.tsx`): with Glass the desktop through
//! the sidebar's vibrancy; over it the base tint, or a site's own shell
//! colour; under that tint the space's gradient and texture; and over all
//! of them, while the window isn't in front, an opaque lighter cover.

use gpui::{
    AnyElement, App, Bounds, PathBuilder, Pixels, VisualEffectBlending, VisualEffectMaterial, Window, canvas, div, fill,
    linear_color_stop, linear_gradient, point, prelude::*, visual_effect,
};
use merlin_state::workspace_theme::{WorkspaceTheme, stretched_ramp};
use merlin_theme::Role;
use merlin_theme::chrome::{SiteChrome, shell_tint_for, texture_ink};
use merlin_theme::color::Rgba;
use merlin_ui::style::{color, pt, theme};

/// The shell's colour layers; `inactive` runs 0 to 1 as the window leaves the front.
pub fn shell_backdrop(
    chrome: &SiteChrome,
    space: Option<&WorkspaceTheme>,
    inactive: f64,
    _window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let tint = shell_tint_for(chrome.shell.unwrap_or_else(|| theme.colors.get(Role::ShellTint)), &theme.glass);
    // A site's own shell colour stands in for the space's.
    let space = space.filter(|_| chrome.shell.is_none()).cloned();
    div()
        .absolute()
        .inset_0()
        // Glass lets the desktop through the shell; Classic is solid.
        .when(theme.glass.translucent, |layers| layers.child(vibrancy(VisualEffectBlending::BehindWindow)))
        .child(div().absolute().inset_0().bg(color(tint)).children(space.map(|space| {
            canvas(|_, _, _| {}, move |bounds, (), window, _| paint_workspace(&space, bounds, window)).absolute().inset_0()
        })))
        .when(inactive > 0.0, |layers| {
            layers.child(div().absolute().inset_0().bg(color(theme.colors.get(Role::ShellInactive))).opacity(inactive as f32))
        })
        .into_any_element()
}

/// The sidebar's material, filling its parent.
pub fn vibrancy(blending: VisualEffectBlending) -> impl IntoElement {
    visual_effect(VisualEffectMaterial::Sidebar).blending(blending).absolute().inset_0()
}

/// The space's gradient, one to three colours at its angle, and its texture's lines.
fn paint_workspace(space: &WorkspaceTheme, bounds: Bounds<Pixels>, window: &mut Window) {
    let stops: Vec<Rgba> = space.stops.iter().filter_map(|stop| Rgba::parse(stop)).collect();
    let Some(&first) = stops.first() else { return };
    let opacity = space.opacity() as f32;
    let shown = |c: Rgba| {
        let mut c = color(c);
        c.a *= opacity;
        c
    };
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
            let mut over = shown(*c);
            over.a = opacity;
            // Over an opaque middle colour the second half mixes towards the last.
            window
                .paint_quad(fill(bounds, linear_gradient(angle, linear_color_stop(clear, middle), linear_color_stop(over, to))));
        }
        [] => {}
    }
    let Some(stripes) = space.stripes() else { return };
    let ink = color(texture_ink(stripes.alpha * f64::from(opacity)));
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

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
use merlin_theme::chrome::texture_ink;
use merlin_theme::{Mode, Role, Theme};
use merlin_ui::blend_picture::{blend_picture, blend_sample};
use merlin_ui::shell_wash::{Look, Wash, blend};
use merlin_ui::spread::{Comes, Spread, Wardrobe, Wave, Worn};
use merlin_ui::style::{color, pt, theme};

/// What the shell wears this frame: another space's colour runs out over the
/// last by `wave`, as does a new one picked for this space. One being dragged
/// about and a site's own melt in.
pub fn use_look(
    id: impl Into<ElementId>,
    space: Option<&str>,
    look: Look,
    wave: Option<Wave>,
    window: &mut Window,
    cx: &mut App,
) -> Worn<Look> {
    let reduce = theme(cx).reduce_motion;
    let state = window.use_keyed_state(id, cx, |_, _| Wardrobe::default());
    let worn = state.update(cx, |state, _| state.wear(space, look, wave, reduce, Instant::now()));
    if !worn.still() {
        window.request_animation_frame();
    }
    worn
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
    let worn = use_look(id, None, Look { space: space.cloned(), site: None }, None, window, cx);
    let theme = theme(cx);
    let mut sample = |look: &Look| {
        let colours = look
            .space
            .as_ref()
            .map(|space| blend_sample(&blend(space, theme.mode), gpui::Corners::all(pt(round)), cx).into_any_element());
        let textures = look.space.iter().map(|space| (space.clone(), 1.0)).collect();
        painted(look, colours, textures, &theme, VisualEffectBlending::BehindWindow, Some(round))
    };
    let under = sample(&worn.under);
    let over: Vec<_> = worn.over.iter().map(|(look, comes)| sample(look).opacity(comes.share())).collect();
    div().absolute().inset_0().child(under).children(over).into_any_element()
}

/// A look painted rather than composited: its base tint, then its colours
/// and textures. A `sample` lets nothing behind it show through, and has
/// corners this round.
fn painted(
    look: &Look,
    colours: Option<AnyElement>,
    textures: Vec<(WorkspaceTheme, f32)>,
    theme: &Theme,
    blending: VisualEffectBlending,
    sample: Option<f32>,
) -> gpui::Div {
    let (solid, round) = (sample.is_some(), pt(sample.unwrap_or(0.0)));
    let [start, end] = look.ends(theme, blending).map(|end| if solid { end.with_alpha(1.0) } else { end });
    let tint = if start == end {
        gpui::solid_background(color(start))
    } else {
        linear_gradient(135.0, linear_color_stop(color(start), 0.0), linear_color_stop(color(end), 1.0))
    };
    let see_through = theme.glass.translucent && !solid;
    let covers = look.space.as_ref().filter(|_| see_through).map_or(1.0, |space| space.opacity() as f32);
    div()
        .absolute()
        .inset_0()
        .rounded(round)
        .bg(tint)
        .children(colours.map(|colours| div().absolute().inset_0().opacity(covers).child(colours)))
        .children(textures.into_iter().map(|(space, shown)| {
            canvas(|_, _, _| {}, move |bounds, (), window, _| paint_texture(&space, bounds, window))
                .absolute()
                .inset_0()
                .opacity(shown)
        }))
}

/// What is painted in one go: colours with others running out over them, or
/// a site's own.
struct Layer {
    look: Look,
    spread: Option<Spread>,
    textures: Vec<(WorkspaceTheme, f32)>,
    shown: f32,
}

impl Layer {
    fn of(look: &Look, mode: Mode) -> Self {
        let space = look.space.as_ref();
        Self {
            look: look.clone(),
            spread: space.map(|space| blend(space, mode).into()),
            textures: space.map(|space| (space.clone(), 1.0)).into_iter().collect(),
            shown: 1.0,
        }
    }

    /// With `next` running out over it, if that is how it comes.
    fn run_over(&mut self, next: &Self, comes: &Comes) -> bool {
        let (Some(spread), Some(to), Comes::Spreading(front)) = (&mut self.spread, &next.spread, comes) else { return false };
        *spread = spread.under(to, comes);
        self.look = next.look.clone();
        let weave = |space: &WorkspaceTheme| (space.stripes(), space.grain());
        let same = self.textures.last().zip(next.textures.last()).is_some_and(|((a, _), (b, _))| weave(a) == weave(b));
        if !same {
            self.textures.iter_mut().for_each(|(_, shown)| *shown *= 1.0 - front.share());
            self.textures.extend(next.textures.iter().map(|(space, _)| (space.clone(), front.share())));
        }
        true
    }
}

/// The shell's colour layers; `inactive` runs 0 to 1 as the window leaves
/// the front.
pub fn shell_backdrop(worn: &Worn<Look>, inactive: f64, blending: VisualEffectBlending, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    if theme.glass.on {
        // A painted tint between native vibrancy and a half-strength plate
        // forces GPUI to substitute a painted fallback. Keep the colour,
        // texture and inactive wash inside the native backdrop instead.
        let mut cover = theme.colors.get(Role::ShellInactive);
        cover.a *= inactive as f32;
        return visual_effect(VisualEffectMaterial::Sidebar)
            .blending(blending)
            .appearance(if theme.dark() { BackdropAppearance::Dark } else { BackdropAppearance::Light })
            .layers(Wash::worn(worn, &theme, blending).layers(cover))
            .absolute()
            .inset_0()
            .into_any_element();
    }
    let mut layers = vec![Layer::of(&worn.under, theme.mode)];
    for (look, comes) in &worn.over {
        let mut next = Layer::of(look, theme.mode);
        if layers.last_mut().is_some_and(|last| last.run_over(&next, comes)) {
            continue;
        }
        next.shown = comes.share();
        // An opaque colour comes in over the last one; one the desktop shows
        // through would be twice as dense with both whole.
        if theme.glass.translucent {
            layers.iter_mut().for_each(|layer| layer.shown *= 1.0 - next.shown);
        }
        layers.push(next);
    }
    let layers: Vec<_> = layers
        .into_iter()
        .map(|Layer { look, spread, textures, shown }| {
            let colours = spread.map(|spread| blend_picture(&spread, gpui::Corners::default(), cx).into_any_element());
            painted(&look, colours, textures, &theme, blending, None).opacity(shown)
        })
        .collect();
    div()
        .absolute()
        .inset_0()
        // Glass lets the desktop through the shell; Classic is solid.
        .when(theme.glass.translucent, |layers| layers.child(vibrancy(blending)))
        .children(layers)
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

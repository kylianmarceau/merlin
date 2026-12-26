//! The colours of the window's shell worked out, for `shell_tint` to draw:
//! which ones they are, how one space's give way to the next's, and what
//! they come to inside the native backdrop.

use std::time::Instant;

use gpui::{
    BackdropGradient, BackdropGradients, BackdropPicture, DEFAULT_GRAIN_SEED, GrainLayer, GrainTexture, VisualEffectBlending,
    VisualEffectLayers,
};
use merlin_state::workspace_theme::WorkspaceTheme;
use merlin_theme::blend::{Blend, Hue};
use merlin_theme::chrome::{GlassRole, SiteChrome, shell_colours};
use merlin_theme::color::Rgba;
use merlin_theme::motion::{curve, duration};
use merlin_theme::{Mode, Theme};

use crate::motion::Tween;
use crate::style::color;

/// What gives the shell its colour: the space's theme, or a site's own
/// colour in its place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub space: Option<WorkspaceTheme>,
    pub site: Option<Rgba>,
}

impl Look {
    pub fn of(chrome: &SiteChrome, space: Option<&WorkspaceTheme>) -> Self {
        Self { space: space.filter(|_| chrome.shell.is_none()).cloned(), site: chrome.shell }
    }

    /// The base tint, from the top left to the bottom right.
    pub fn ends(&self, theme: &Theme, blending: VisualEffectBlending) -> [Rgba; 2] {
        let ends = shell_colours(theme, self.site, self.space.is_some());
        if theme.glass.on && blending == VisualEffectBlending::WithinWindow {
            return ends.map(|end| end.with_alpha(GlassRole::Sidebar.density()));
        }
        ends
    }
}

/// A space's colours as places on the wheel.
pub fn hues(space: &WorkspaceTheme) -> Vec<Hue> {
    space.stops.iter().filter_map(|stop| Rgba::parse(stop)).map(Hue::of).collect()
}

/// A space's colours over its window.
pub fn blend(space: &WorkspaceTheme, mode: Mode) -> Blend {
    Blend::new(&hues(space), space.angle, space.intensity, mode)
}

/// The colour the shell is leaving as another comes in, and how far along
/// it is.
#[derive(Clone, Debug)]
pub struct ShellFade {
    pub from: Look,
    pub progress: f64,
}

/// The last space shown and its colour.
#[derive(Debug, Default)]
pub struct FadeState {
    space: Option<String>,
    /// None until the first is shown, which is simply there.
    look: Option<Look>,
    run: Option<(Look, Tween)>,
}

impl FadeState {
    /// The look for `space` at `now`, and the fade to it while there is one:
    /// from another space's, from the colour it wore before, or from the
    /// last site's.
    pub fn step(&mut self, space: Option<&str>, look: Look, reduce: bool, now: Instant) -> Option<ShellFade> {
        let moved = self.space.as_deref() != space;
        if moved {
            self.space = space.map(str::to_owned);
        }
        let last = self.look.replace(look.clone());
        if reduce {
            self.run = None;
        } else if let Some(last) = last.filter(|last| *last != look) {
            let from = match self.run.take() {
                // A colour being dragged about: the fade already on its way
                // goes on, to wherever the colour is now.
                Some((from, run)) if !moved => {
                    self.run = Some((from, run));
                    None
                }
                // Another space before the last one's colour was half in:
                // it still looks more like the one before.
                Some((from, run)) if run.value() < 0.5 => Some(from),
                _ => Some(last),
            };
            if let Some(from) = from.filter(|from| *from != look) {
                let mut run = Tween::at(0.0);
                run.aim(1.0, duration::SPACE_COLOR, curve::MOVE);
                self.run = Some((from, run));
            }
        }
        let (from, run) = self.run.as_mut()?;
        let progress = run.tick(now);
        if !run.moving() {
            self.run = None;
            return None;
        }
        Some(ShellFade { from: from.clone(), progress })
    }
}

/// Native gradients use unit coordinates with the origin at bottom left.
fn ramp(stops: &[gpui::Rgba], angle: f64) -> BackdropGradient {
    let (sin, cos) = (angle.to_radians() as f32).sin_cos();
    BackdropGradient::even(stops, [0.5 - sin / 2.0, 0.5 - cos / 2.0], [0.5 + sin / 2.0, 0.5 + cos / 2.0])
}

/// The colours inside the native backdrop, before they are its layers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wash {
    tint: Option<gpui::Rgba>,
    /// A space's colours, and how much they cover.
    blend: Option<(Blend, f32)>,
    /// The two stops the shell has without a space, and their angle.
    stops: Vec<gpui::Rgba>,
    angle: f64,
    grain: Option<GrainLayer>,
}

/// `blend` as the native backdrop draws it.
fn picture(blend: &Blend, opacity: f32) -> BackdropPicture {
    let mut pixels = [[[0; 3]; BackdropPicture::WIDTH]; BackdropPicture::HEIGHT];
    let colours = blend.fine_picture(BackdropPicture::WIDTH, BackdropPicture::HEIGHT);
    for (pixel, colour) in pixels.as_flattened_mut().iter_mut().zip(colours) {
        *pixel = colour.map(|part| (part * 257.0).round() as u16);
    }
    BackdropPicture { pixels, opacity }
}

/// `from` on its way to `to`: a clear colour brings only its strength.
fn melt(from: gpui::Rgba, to: gpui::Rgba, t: f32) -> gpui::Rgba {
    let a = from.a + (to.a - from.a) * t;
    let share = if a > 0.0 { to.a * t / a } else { t };
    let mix = |from: f32, to: f32| from + (to - from) * share;
    gpui::Rgba { r: mix(from.r, to.r), g: mix(from.g, to.g), b: mix(from.b, to.b), a }
}

impl Wash {
    pub fn of(look: &Look, theme: &Theme, blending: VisualEffectBlending) -> Self {
        let rgba = |c| gpui::Rgba::from(color(c));
        let [start, end] = look.ends(theme, blending);
        let Some(space) = &look.space else {
            if start == end {
                return Self { tint: Some(rgba(start)), ..Default::default() };
            }
            return Self { stops: vec![rgba(start), rgba(end)], angle: 135.0, ..Default::default() };
        };
        let blend = Some((blend(space, theme.mode), space.opacity() as f32));
        let mut wash = Self { tint: Some(rgba(start)), blend, ..Default::default() };
        if space.noise > 0.0 {
            wash.grain = Some(GrainLayer {
                texture: match space.texture.as_str() {
                    "sand" => GrainTexture::Sand,
                    "denim" => GrainTexture::Denim,
                    "tweed" => GrainTexture::Tweed,
                    _ => GrainTexture::Grain,
                },
                intensity: space.grain() as f32,
                seed: DEFAULT_GRAIN_SEED,
            });
        }
        wash
    }

    /// Three stops where there are any, or `other`'s with no colour.
    fn thirds(&self, other: &Self) -> Option<[gpui::Rgba; 3]> {
        let clear = |c: gpui::Rgba| gpui::Rgba { a: 0.0, ..c };
        match self.stops.as_slice() {
            [a, b] => Some([*a, melt(*a, *b, 0.5), *b]),
            [a, b, c, ..] => Some([*a, *b, *c]),
            _ if other.stops.is_empty() => None,
            _ => other.thirds(self).map(|stops| stops.map(clear)),
        }
    }

    /// `self` on its way to `other`, `t` from 0 to 1.
    pub fn towards(&self, other: &Self, t: f32) -> Self {
        let clear = |c: gpui::Rgba| gpui::Rgba { a: 0.0, ..c };
        let tint = match (self.tint, other.tint) {
            (Some(from), Some(to)) => Some(melt(from, to, t)),
            (Some(from), None) => Some(melt(from, clear(from), t)),
            (None, Some(to)) => Some(melt(clear(to), to, t)),
            (None, None) => None,
        };
        let stops = match (self.thirds(other), other.thirds(self)) {
            (Some(from), Some(to)) => (0..3).map(|i| melt(from[i], to[i], t)).collect(),
            _ => Vec::new(),
        };
        let blend = match (self.blend, other.blend) {
            (Some((from, was)), Some((to, is))) => Some((from.towards(&to, t), was + (is - was) * t)),
            (Some((from, was)), None) => Some((from, was * (1.0 - t))),
            (None, Some((to, is))) => Some((to, is * t)),
            (None, None) => None,
        };
        // The short way round; one without a gradient turns to the other's.
        let from = if self.stops.is_empty() { other.angle } else { self.angle };
        let to = if other.stops.is_empty() { self.angle } else { other.angle };
        let turn = (to - from + 540.0).rem_euclid(360.0) - 180.0;
        let strength = |grain: GrainLayer, by: f32| GrainLayer { intensity: grain.intensity * by, ..grain };
        let grain = match (self.grain, other.grain) {
            (Some(from), Some(to)) if from.texture == to.texture => {
                Some(GrainLayer { intensity: from.intensity + (to.intensity - from.intensity) * t, ..to })
            }
            // Only one texture at a time: the last fades, then the next comes.
            (from, _) if t < 0.5 => from.map(|grain| strength(grain, 1.0 - 2.0 * t)),
            (_, to) => to.map(|grain| strength(grain, 2.0 * t - 1.0)),
        };
        Self { tint, blend, stops, angle: from + turn * f64::from(t), grain }
    }

    pub fn layers(&self, cover: Rgba) -> VisualEffectLayers {
        let cover = (cover.a > 0.0).then(|| ramp(&[gpui::Rgba::from(color(cover)); 2], 0.0));
        let base = (!self.stops.is_empty()).then(|| ramp(&self.stops, self.angle));
        VisualEffectLayers {
            tint: self.tint,
            gradients: BackdropGradients { base, overlay: cover, ..Default::default() },
            picture: self.blend.map(|(blend, opacity)| picture(&blend, opacity)),
            grain: self.grain,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn look(stop: &str) -> Look {
        Look { space: Some(WorkspaceTheme::new(stop)), site: None }
    }

    fn shade(r: f32, a: f32) -> gpui::Rgba {
        gpui::Rgba { r, g: 0.0, b: 0.0, a }
    }

    #[test]
    fn another_space_fades_in() {
        let (mut state, start) = (FadeState::default(), Instant::now());
        let at = |ms: u64| start + Duration::from_millis(ms);
        assert!(state.step(Some("home"), look("#ff0000"), false, start).is_none(), "the first is simply there");
        let fade = state.step(Some("work"), look("#0000ff"), false, at(20)).unwrap();
        assert_eq!((fade.from, fade.progress), (look("#ff0000"), 0.0));
        let fade = state.step(Some("work"), look("#0000ff"), false, at(60)).unwrap();
        assert!(fade.progress > 0.0 && fade.progress < 0.5);
        // A third before the second was half in still leaves the first.
        assert_eq!(state.step(Some("read"), look("#00ff00"), false, at(70)).unwrap().from, look("#ff0000"));
        assert!(state.step(Some("read"), look("#00ff00"), false, at(400)).is_none());
        assert!(state.step(Some("home"), look("#ff0000"), true, at(410)).is_none(), "with Reduce Motion it changes at once");
    }

    #[test]
    fn a_colour_or_a_site_melts_in_and_one_being_dragged_keeps_up() {
        let (mut state, start) = (FadeState::default(), Instant::now());
        let at = |ms: u64| start + Duration::from_millis(ms);
        let site = Look { space: None, site: Some(Rgba::WHITE) };
        let mut step = |look: &Look, ms| state.step(Some("home"), look.clone(), false, at(ms));
        assert!(step(&look("#ff0000"), 0).is_none());
        assert_eq!(step(&look("#0000ff"), 10).unwrap().from, look("#ff0000"), "a new colour for the same space");
        // Dragged on before it got there: it doesn't start again from the first.
        let early = step(&look("#0000ee"), 60).unwrap().progress;
        let later = step(&look("#0000dd"), 120).unwrap();
        assert!(later.progress > early && later.from == look("#ff0000"));
        assert!(step(&look("#0000dd"), 400).is_none());
        assert_eq!(step(&site, 410).unwrap().from, look("#0000dd"), "and a site's own");
    }

    #[test]
    fn a_wash_starts_and_ends_as_the_two_it_is_between() {
        let plain = Wash { tint: Some(shade(0.2, 1.0)), ..Default::default() };
        let stops = vec![shade(0.5, 0.6), shade(0.9, 0.6)];
        let space = Wash { tint: Some(shade(0.4, 1.0)), stops, angle: 90.0, ..Default::default() };
        let first = plain.towards(&space, 0.0);
        assert_eq!(first.tint, plain.tint);
        assert!(first.stops.iter().all(|stop| stop.a == 0.0), "a gradient comes in from nothing");
        let last = plain.towards(&space, 1.0);
        assert_eq!((last.tint, last.angle, last.stops.len()), (space.tint, 90.0, 3));
        assert_eq!((last.stops[0], last.stops[2]), (space.stops[0], space.stops[1]));
        let half = plain.towards(&space, 0.5);
        assert!((half.stops[0].r - 0.5).abs() < 1e-6 && (half.stops[0].a - 0.3).abs() < 1e-6);
    }

    #[test]
    fn a_spaces_colours_come_in_over_the_last_and_into_the_next() {
        let of = |stop: &str| Wash::of(&look(stop), &Theme::default(), VisualEffectBlending::BehindWindow);
        let (plain, red, blue) = (Wash::default(), of("#c1575c"), of("#4691c3"));
        let opacity = |wash: &Wash| wash.layers(Rgba::TRANSPARENT).picture.map(|picture| picture.opacity);
        let full = opacity(&red).unwrap();
        assert!(full > 0.8 && full < 1.0, "a little of the desktop shows through: {full}");
        assert_eq!(opacity(&plain.towards(&red, 0.5)), Some(full / 2.0));
        assert_eq!(opacity(&plain), None);
        let between = red.towards(&blue, 0.5);
        assert_eq!(opacity(&between), Some(full));
        assert!(between.blend != red.blend && between.blend != blue.blend);
        assert_eq!(red.towards(&blue, 1.0).layers(Rgba::TRANSPARENT).picture, blue.layers(Rgba::TRANSPARENT).picture);
    }

    #[test]
    fn a_gradient_turns_the_short_way() {
        let at = |angle| Wash { stops: vec![shade(0.5, 1.0); 2], angle, ..Default::default() };
        assert_eq!(at(350.0).towards(&at(10.0), 0.5).angle, 360.0);
        assert_eq!(at(10.0).towards(&at(350.0), 0.5).angle, 0.0);
    }

    #[test]
    fn two_textures_take_turns() {
        let grain = |texture| Wash {
            grain: Some(GrainLayer { texture, intensity: 0.4, seed: DEFAULT_GRAIN_SEED }),
            ..Default::default()
        };
        let (sand, denim) = (grain(GrainTexture::Sand), grain(GrainTexture::Denim));
        let early = sand.towards(&denim, 0.25).grain.unwrap();
        assert_eq!((early.texture, early.intensity), (GrainTexture::Sand, 0.2));
        let late = sand.towards(&denim, 0.75).grain.unwrap();
        assert_eq!((late.texture, late.intensity), (GrainTexture::Denim, 0.2));
        assert_eq!(sand.towards(&sand, 0.5).grain, sand.grain);
    }
}

//! A Space's colours as a small picture, stretched over whatever wears
//! them: the painted shell, the new tab page, the sample in Settings.

use std::collections::VecDeque;
use std::sync::Arc;

use gpui::{
    App, BackdropPicture, Bounds, Corners, Global, IntoElement, PaintVisualEffect, Pixels, RenderImage, Styled,
    VisualEffectBlending, VisualEffectLayers, VisualEffectMaterial, VisualEffectState, Window, canvas, point, size,
};
use image::{Frame, RgbaImage};
use merlin_theme::blend::Blend;
use merlin_theme::tokens::new_tab::veil;
use merlin_theme::{Mode, Rgba};
use smallvec::SmallVec;

use crate::image_cache::{ImageCache, retire};
use crate::spread::{COARSE, Front, Grid, Layers, Spread, Worn, between};

/// The colours are worked out as finely as [`COARSE`], then drawn between
/// and rounded in a picture `FINER` times as large: rounded any sooner, a
/// dark one would have steps in it as large as they are.
const FINER: usize = 8;

/// The picture's size, with a pixel round it for the edges to run into.
const WIDTH: usize = (COARSE.0 - 1) * FINER + 1;
const HEIGHT: usize = (COARSE.1 - 1) * FINER + 1;
const PADDED: (usize, usize) = (WIDTH + 2, HEIGHT + 2);

/// A colour being mixed paints a new picture for every step, so only the
/// last few are worth keeping.
const KEPT: usize = 4;
/// Samples can all be in sight at once, as the spaces Arc has are: each is
/// kept until the window next paints a picture of its own.
const SAMPLES: usize = KEPT + 12;
const BYTES: usize = PADDED.0 * PADDED.1 * 4 * SAMPLES;
/// While a colour runs out over it a window and its page take a new one
/// each frame.
const RUNNING: usize = 6;

#[derive(Default)]
struct Pictures {
    still: ImageCache<([u32; 14], Option<Mode>), SAMPLES, BYTES>,
    running: VecDeque<(Running, Option<Arc<RenderImage>>)>,
}

/// What a colour runs out over.
#[derive(PartialEq)]
enum Running {
    Window(Spread),
    Page(Spread, Mode),
    /// A page of one colour.
    Plain(Worn<Rgba>, Mode),
}

impl Global for Pictures {}

/// How far each pixel is rounded up or down, as if by chance and always the
/// same, so that one shade comes into the next without an edge.
fn grain(x: usize, y: usize) -> f32 {
    // Interleaved gradient noise: even over any few neighbours.
    (52.982_918 * (0.067_110_56 * x as f32 + 0.005_837_15 * y as f32).fract()).fract()
}

/// How much of a front's light comes through a page's veil.
fn through_veil(mode: Mode) -> f32 {
    1.0 - veil(mode).a
}

/// The picture's pixels, blue first as GPUI takes them. `page` is as a
/// page in that mode shows them, and `crest` how much of a front's light.
fn pixels(layers: &Layers, page: Option<Mode>, crest: f32) -> Vec<u8> {
    let veiled = |grid: &Grid| page.map_or_else(|| grid.clone(), |mode| grid.iter().map(|part| on_page(*part, mode)).collect());
    let layers: Vec<(Grid, Option<Front>)> = layers.0.iter().map(|(grid, front)| (veiled(grid), *front)).collect();
    let split = |at: usize, of: usize| {
        let at = at.saturating_sub(1).min(of - 1);
        (at / FINER, (at % FINER) as f32 / FINER as f32)
    };
    let mut pixels = Vec::with_capacity(PADDED.0 * PADDED.1 * 4);
    for y in 0..PADDED.1 {
        let (row, down) = split(y, HEIGHT);
        let next = (row + 1).min(COARSE.1 - 1);
        // This row's colours, as far apart as they were worked out.
        let line = |grid: &Grid| -> Grid {
            (0..COARSE.0).map(|x| between(grid[row * COARSE.0 + x], grid[next * COARSE.0 + x], down)).collect()
        };
        let lines: Vec<(Grid, Option<Front>)> = layers.iter().map(|(grid, front)| (line(grid), *front)).collect();
        let share = |at: usize, of: usize| at.saturating_sub(1).min(of - 1) as f32 / (of - 1) as f32;
        for x in 0..PADDED.0 {
            let (column, across) = split(x, WIDTH);
            let mut colour = [0.0; 3];
            for (line, front) in &lines {
                let here = between(line[column], line[(column + 1).min(COARSE.0 - 1)], across);
                colour = match front {
                    Some(front) => front.over(colour, here, (share(x, WIDTH), share(y, HEIGHT)), crest),
                    None => here,
                };
            }
            let [r, g, b] = colour;
            let grain = grain(x, y);
            pixels.extend([b, g, r].map(|part| (part + grain) as u8));
            pixels.push(u8::MAX);
        }
    }
    pixels
}

fn drawn(layers: &Layers, page: Option<Mode>, crest: f32) -> Option<Arc<RenderImage>> {
    RgbaImage::from_raw(PADDED.0 as u32, PADDED.1 as u32, pixels(layers, page, crest))
        .map(|pixels| Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(pixels), 1))))
}

/// This frame's picture of what a colour runs out over.
fn running(of: Running, cx: &mut App) -> Option<Arc<RenderImage>> {
    let pictures = &mut cx.default_global::<Pictures>().running;
    if let Some((_, image)) = pictures.iter().find(|(drawn, _)| *drawn == of) {
        return image.clone();
    }
    let image = match &of {
        Running::Window(spread) => drawn(&spread.layers(), None, 1.0),
        Running::Page(spread, mode) => drawn(&spread.layers(), Some(*mode), through_veil(*mode)),
        Running::Plain(worn, mode) => drawn(&Layers::plain(worn), None, through_veil(*mode)),
    };
    let last = if pictures.len() == RUNNING { pictures.pop_front() } else { None };
    pictures.push_back((of, image.clone()));
    retire(last.and_then(|(_, image)| image).into_iter().collect(), cx);
    image
}

fn image(spread: &Spread, page: Option<Mode>, sample: bool, cx: &mut App) -> Option<Arc<RenderImage>> {
    let Some(blend) = spread.still() else {
        return running(page.map_or(Running::Window(*spread), |mode| Running::Page(*spread, mode)), cx);
    };
    let pictures = cx.default_global::<Pictures>();
    let key = (blend.key(), page);
    if let Some(image) = pictures.still.get(&key) {
        return image.clone();
    }
    let image = drawn(&spread.layers(), page, 1.0);
    let mut retired = if sample { Vec::new() } else { pictures.still.trim(KEPT - 1) };
    retired.extend(pictures.still.insert(key, image.clone()));
    if !sample {
        retired.extend(pictures.running.drain(..).filter_map(|(_, image)| image));
    }
    retire(retired, cx);
    image
}

/// `spread` filling its parent.
pub fn blend_picture(spread: &Spread, corners: Corners<Pixels>, cx: &mut App) -> impl IntoElement + use<> {
    stretched(image(spread, None, false, cx), corners, false)
}

/// A sample of a space's colours, one of several.
pub fn blend_sample(blend: &Blend, corners: Corners<Pixels>, cx: &mut App) -> impl IntoElement + use<> {
    stretched(image(&(*blend).into(), None, true, cx), corners, false)
}

/// The part of the window's `spread` that a new tab page, or the toolbar
/// over one, shows where its parent is.
pub fn blend_page(spread: &Spread, mode: Mode, corners: Corners<Pixels>, cx: &mut App) -> impl IntoElement + use<> {
    stretched(image(spread, Some(mode), false, cx), corners, true)
}

/// A page of one colour filling its parent, `corners` round, as another's
/// runs out over it.
pub fn plain_page(worn: Worn<Rgba>, mode: Mode, corners: Corners<Pixels>, cx: &mut App) -> impl IntoElement + use<> {
    stretched(running(Running::Plain(worn, mode), cx), corners, true)
}

/// The same colours under the window's own paint, for whatever glass comes
/// to lie over the page: glass is a view of the system's and sees only what
/// other such views show. The page is painted over this one, and hides it
/// but for where glass is.
pub fn page_under_glass(spread: &Spread, mode: Mode, corners: Corners<Pixels>) -> impl IntoElement + use<> {
    let spread = *spread;
    canvas(
        |_, _, _| (),
        move |bounds, (), window: &mut Window, _| paint_under_glass(&spread, mode, bounds, corners, None, window),
    )
    .absolute()
    .size_full()
}

/// The places in a [`BackdropPicture`] of the usual size.
pub(crate) const PLACES: usize = BackdropPicture::WIDTH * BackdropPicture::HEIGHT;

/// `spread` as a page shows it in `bounds`, with `over` on it: red, green and
/// blue times how much each covers, then that, all 0 to 1.
pub(crate) fn paint_under_glass(
    spread: &Spread,
    mode: Mode,
    bounds: Bounds<Pixels>,
    corners: Corners<Pixels>,
    over: Option<&[[f32; 4]; PLACES]>,
    window: &mut Window,
) {
    if !window.composites_liquid_glass() {
        return;
    }
    let whole = window.viewport_size();
    let (width, height) = (f32::from(whole.width).max(1.0), f32::from(whole.height).max(1.0));
    let place = |x: Pixels, y: Pixels| (f32::from(x) / width, f32::from(y) / height);
    let part = (place(bounds.left(), bounds.top()), place(bounds.right(), bounds.bottom()));
    window.paint_visual_effect(PaintVisualEffect {
        bounds,
        corner_radii: corners,
        // Nothing of the material shows through the picture.
        material: VisualEffectMaterial::ContentBackground,
        blending: VisualEffectBlending::WithinWindow,
        state: VisualEffectState::Active,
        layers: Some(Arc::new(VisualEffectLayers { picture: Some(under_glass(spread, mode, part, over)), ..Default::default() })),
        ..Default::default()
    });
}

fn under_glass(
    spread: &Spread,
    mode: Mode,
    part: ((f32, f32), (f32, f32)),
    over: Option<&[[f32; 4]; PLACES]>,
) -> BackdropPicture {
    let usual = (BackdropPicture::WIDTH, BackdropPicture::HEIGHT);
    // What lies on it is worked out at the usual places.
    let finer = spread.front().filter(|_| over.is_none()).map(|front| front.pixels((part.1.0 - part.0.0, part.1.1 - part.0.1)));
    let (width, height) = finer.unwrap_or(usual);
    let colours: Grid = match spread.still() {
        Some(blend) => blend.fine_part(part, width, height).collect(),
        None => places(spread, part, (width, height)),
    };
    let pixels = colours.into_iter().enumerate().map(|(i, colour)| {
        let on = over.map_or([0.0; 4], |over| over[i]);
        let page = on_page(colour, mode);
        std::array::from_fn(|c| sixteen(page[c] * (1.0 - on[3]) + on[c] * 255.0))
    });
    BackdropPicture { pixels: pixels.collect(), width, opacity: 1.0 }
}

/// Colours on their way over `part` of the window, row by row from its top.
fn places(spread: &Spread, (from, to): ((f32, f32), (f32, f32)), (width, height): (usize, usize)) -> Grid {
    let layers = spread.layers();
    let place = |at: usize, of: usize, from: f32, to: f32| from + (to - from) * at as f32 / (of.max(2) - 1) as f32;
    (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| layers.at(place(x, width, from.0, to.0), place(y, height, from.1, to.1)))
        .collect()
}

/// A part of a colour, 0 to 255, as the native backdrop takes it.
fn sixteen(part: f32) -> u16 {
    (part.clamp(0.0, 255.0) * 257.0).round() as u16
}

/// `spread` as the native backdrop draws it over all of a window.
pub(crate) fn whole_picture(spread: &Spread, opacity: f32) -> BackdropPicture {
    let (width, height) =
        spread.front().map_or((BackdropPicture::WIDTH, BackdropPicture::HEIGHT), |front| front.pixels((1.0, 1.0)));
    let colours: Grid = match spread.still() {
        Some(blend) => blend.fine_picture(width, height).collect(),
        None => places(spread, ((0.0, 0.0), (1.0, 1.0)), (width, height)),
    };
    BackdropPicture { pixels: colours.into_iter().map(|colour| colour.map(sixteen)).collect(), width, opacity }
}

/// One of a blend's colours under the veil a page has over them, 0 to 255.
fn on_page(colour: [f32; 3], mode: Mode) -> [f32; 3] {
    let cover = veil(mode);
    let over = [cover.r, cover.g, cover.b];
    std::array::from_fn(|i| colour[i] + (f32::from(over[i]) - colour[i]) * cover.a)
}

/// `image` over its parent, or that part of it if it lay over the window.
fn stretched(image: Option<Arc<RenderImage>>, corners: Corners<Pixels>, over_window: bool) -> impl IntoElement + use<> {
    canvas(
        |_, _, _| (),
        move |bounds, (), window: &mut Window, _| {
            let Some(image) = image else { return };
            let window_bounds = Bounds { origin: point(Pixels::ZERO, Pixels::ZERO), size: window.viewport_size() };
            let whole = if over_window { window_bounds } else { bounds };
            // The pixel round it stays outside.
            let edge = size(whole.size.width / WIDTH as f32, whole.size.height / HEIGHT as f32);
            let padded = Bounds {
                origin: whole.origin - point(edge.width, edge.height),
                size: size(whole.size.width + edge.width * 2.0, whole.size.height + edge.height * 2.0),
            };
            let _ = window.paint_image(bounds, padded, corners, image, 0, false);
        },
    )
    .absolute()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;
    use merlin_theme::blend::Hue;

    fn part(pixels: &[u8], x: usize, y: usize) -> [u8; 4] {
        std::array::from_fn(|i| pixels[(y * PADDED.0 + x) * 4 + i])
    }

    #[test]
    fn the_picture_has_the_windows_corners_and_the_pixel_round_them() {
        let blend = Blend::new(&[Hue::at(20.0, 0.8), Hue::at(240.0, 0.8)], 120.0, 0.7, Mode::Dark);
        let pixels = pixels(&Spread::from(blend).layers(), None, 1.0);
        assert_eq!(pixels.len(), PADDED.0 * PADDED.1 * 4);
        let near = |at: (usize, usize), of: Rgba| {
            let [b, g, r, a] = part(&pixels, at.0, at.1);
            a == 255 && [(b, of.b), (g, of.g), (r, of.r)].iter().all(|(one, other)| one.abs_diff(*other) <= 1)
        };
        for (at, of) in
            [((0, 0), (0.0, 0.0)), ((1, 1), (0.0, 0.0)), ((WIDTH + 1, HEIGHT + 1), (1.0, 1.0)), ((WIDTH, 1), (1.0, 0.0))]
        {
            assert!(near(at, blend.at(of.0, of.1)), "{at:?}");
        }
        assert!(near((WIDTH.div_ceil(2), HEIGHT.div_ceil(2)), blend.at(0.5, 0.5)));
    }

    #[test]
    fn a_page_is_darker_than_its_window_and_no_shade_jumps() {
        let blend = Blend::new(&[Hue::at(20.0, 0.8), Hue::at(240.0, 0.8)], 120.0, 0.7, Mode::Dark);
        let layers = Spread::from(blend).layers();
        let (shell, page) = (pixels(&layers, None, 1.0), pixels(&layers, Some(Mode::Dark), 1.0));
        for y in 1..HEIGHT {
            for x in 1..WIDTH {
                assert!(part(&page, x, y)[0] < part(&shell, x, y)[0]);
                let (one, other) = (part(&page, x, y), part(&page, x + 1, y));
                assert!((0..3).all(|i| one[i].abs_diff(other[i]) <= 2), "{x} {y}");
            }
        }
    }
}

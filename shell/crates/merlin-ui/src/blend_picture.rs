//! A Space's colours as a small picture, stretched over whatever wears
//! them: the painted shell, the new tab page, the sample in Settings.

use std::sync::Arc;

use gpui::{App, Bounds, Corners, Global, IntoElement, Pixels, RenderImage, Styled, Window, canvas, point, size};
use image::{Frame, RgbaImage};
use merlin_theme::Mode;
use merlin_theme::blend::Blend;
use merlin_theme::tokens::new_tab::veil;
use smallvec::SmallVec;

use crate::image_cache::{ImageCache, retire};

/// The colours are worked out this finely, then drawn between and rounded in
/// a picture `FINER` times as large: rounded any sooner, a dark one would
/// have steps in it as large as they are.
const COARSE: (usize, usize) = (49, 31);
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

#[derive(Default)]
struct Pictures(ImageCache<([u32; 14], Option<Mode>), SAMPLES, BYTES>);

impl Global for Pictures {}

/// How far each pixel is rounded up or down, as if by chance and always the
/// same, so that one shade comes into the next without an edge.
fn grain(x: usize, y: usize) -> f32 {
    // Interleaved gradient noise: even over any few neighbours.
    (52.982_918 * (0.067_110_56 * x as f32 + 0.005_837_15 * y as f32).fract()).fract()
}

/// The picture's pixels, blue first as GPUI takes them. `page` is as a
/// page in that mode shows them.
fn pixels(blend: &Blend, page: Option<Mode>) -> Vec<u8> {
    let cover = page.map(veil);
    let coarse: Vec<[f32; 3]> = blend
        .fine_picture(COARSE.0, COARSE.1)
        .map(|part| match cover {
            Some(cover) => {
                let over = [cover.r, cover.g, cover.b];
                std::array::from_fn(|i| part[i] + (f32::from(over[i]) - part[i]) * cover.a)
            }
            None => part,
        })
        .collect();
    let between = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
    let split = |at: usize, of: usize| {
        let at = at.saturating_sub(1).min(of - 1);
        (at / FINER, (at % FINER) as f32 / FINER as f32)
    };
    let mut pixels = Vec::with_capacity(PADDED.0 * PADDED.1 * 4);
    for y in 0..PADDED.1 {
        let (row, down) = split(y, HEIGHT);
        let next = (row + 1).min(COARSE.1 - 1);
        // This row's colours, as far apart as they were worked out.
        let line: Vec<[f32; 3]> =
            (0..COARSE.0).map(|x| between(coarse[row * COARSE.0 + x], coarse[next * COARSE.0 + x], down)).collect();
        for x in 0..PADDED.0 {
            let (column, across) = split(x, WIDTH);
            let [r, g, b] = between(line[column], line[(column + 1).min(COARSE.0 - 1)], across);
            let grain = grain(x, y);
            pixels.extend([b, g, r].map(|part| (part + grain) as u8));
            pixels.push(u8::MAX);
        }
    }
    pixels
}

fn image(blend: &Blend, page: Option<Mode>, sample: bool, cx: &mut App) -> Option<Arc<RenderImage>> {
    let key = (blend.key(), page);
    let pictures = &mut cx.default_global::<Pictures>().0;
    if let Some(image) = pictures.get(&key) {
        return image.clone();
    }
    let image = RgbaImage::from_raw(PADDED.0 as u32, PADDED.1 as u32, pixels(blend, page))
        .map(|pixels| Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(pixels), 1))));
    let mut retired = if sample { Vec::new() } else { pictures.trim(KEPT - 1) };
    retired.extend(pictures.insert(key, image.clone()));
    retire(retired, cx);
    image
}

/// `blend` filling its parent.
pub fn blend_picture(blend: &Blend, corners: Corners<Pixels>, cx: &mut App) -> impl IntoElement + use<> {
    stretched(image(blend, None, false, cx), corners, false)
}

/// The same for a sample of a space's colours, one of several.
pub fn blend_sample(blend: &Blend, corners: Corners<Pixels>, cx: &mut App) -> impl IntoElement + use<> {
    stretched(image(blend, None, true, cx), corners, false)
}

/// The part of the window's `blend` that a new tab page, or the toolbar
/// over one, shows where its parent is.
pub fn blend_page(blend: &Blend, mode: Mode, corners: Corners<Pixels>, cx: &mut App) -> impl IntoElement + use<> {
    stretched(image(blend, Some(mode), false, cx), corners, true)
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
    use merlin_theme::{Mode, Rgba};

    fn part(pixels: &[u8], x: usize, y: usize) -> [u8; 4] {
        std::array::from_fn(|i| pixels[(y * PADDED.0 + x) * 4 + i])
    }

    #[test]
    fn the_picture_has_the_windows_corners_and_the_pixel_round_them() {
        let blend = Blend::new(&[Hue::at(20.0, 0.8), Hue::at(240.0, 0.8)], 120.0, 0.7, Mode::Dark);
        let pixels = pixels(&blend, None);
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
        let (shell, page) = (pixels(&blend, None), pixels(&blend, Some(Mode::Dark)));
        for y in 1..HEIGHT {
            for x in 1..WIDTH {
                assert!(part(&page, x, y)[0] < part(&shell, x, y)[0]);
                let (one, other) = (part(&page, x, y), part(&page, x + 1, y));
                assert!((0..3).all(|i| one[i].abs_diff(other[i]) <= 2), "{x} {y}");
            }
        }
    }
}

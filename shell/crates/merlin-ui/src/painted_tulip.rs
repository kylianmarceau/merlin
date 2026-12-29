//! The tulip as it is painted in Merlin's logo, for the new tab page. The
//! brush strokes, their light and their shine come from the logo itself, one
//! petal at a time and in no colour (`branding/tulip/new_tab.py`); the
//! colour goes on here, once for each colour it takes. After that a frame
//! only turns the petals, into a picture no larger than the flower.
//!
//! Glass can't see it: that is a view of the system's, under all the window
//! paints. For the part of the flower behind some there is a coarse copy in
//! such a view as well, as much of it as the glass, which blurs it, lets
//! through ([`Canvas::behind_glass`]).

use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use gpui::{App, BackdropPicture, Bounds, Corners, IntoElement, Pixels, RenderImage, Styled, canvas, point};
use merlin_theme::blend::Blend;
use merlin_theme::tokens::new_tab::tulip::{FOOT, HEIGHT, Paint};
use merlin_theme::{Mode, Rgba};

use crate::artwork::bitmap;
use crate::blend_picture::{PLACES, paint_under_glass};
use crate::image_cache::retire;
use crate::style::pt;
use crate::tulip::turned;

/// Where a petal is in the picture of strokes, and what its corner is in the
/// logo.
struct Petal {
    x: f32,
    y: f32,
    width: usize,
    height: usize,
    at: usize,
}

/// `new_tab.py` prints these.
const PETALS: [Petal; 3] = [
    Petal { x: 365., y: 160., width: 118, height: 166, at: 0 },
    Petal { x: 195., y: 250., width: 166, height: 218, at: 118 },
    Petal { x: 415., y: 250., width: 166, height: 218, at: 284 },
];
const STROKES: &[u8] = include_bytes!("../../../assets/start/tulip-petals.png");
/// Its pixels to one of the logo's units, and the rows in each of its six
/// pictures: light, shine, tone, warmth, cover, and cover blurred.
const FINE: f32 = 0.4;
const ROWS: usize = 218;
const KINDS: usize = 6;

/// Pixels to a point. Drawn this fine on every screen: a plain one shows the
/// average.
const DENSE: f32 = 2.;

/// The strokes as bytes, decoded the first time a flower is painted and kept:
/// 0.6 MB.
fn strokes() -> Option<&'static image::GrayImage> {
    static READ: OnceLock<Option<image::GrayImage>> = OnceLock::new();
    READ.get_or_init(|| {
        let picture = image::load_from_memory(STROKES).ok()?.into_luma8();
        (picture.height() as usize == ROWS * KINDS).then_some(picture)
    })
    .as_ref()
}

/// A petal in its colours: at every place its linear light, what the lamp
/// under it would add, its cover and its cover blurred.
type Place = [f32; 8];

#[derive(Debug)]
struct Coloured {
    paint: Paint,
    deep: [f32; 3],
    lamp: [f32; 3],
    places: Vec<Place>,
}

impl Coloured {
    fn new(strokes: &image::GrayImage, index: usize, paint: Paint, deep: [f32; 3], lamp: [f32; 3]) -> Self {
        let part = &PETALS[index];
        let (wide, bytes) = (strokes.width() as usize, strokes.as_raw());
        let foot = ((FOOT.0 - part.x) * FINE, (FOOT.1 - part.y) * FINE);
        let mut places = Vec::with_capacity(part.width * part.height);
        for y in 0..part.height {
            for x in 0..part.width {
                let read = |kind: usize| f32::from(bytes[(kind * ROWS + y) * wide + part.at + x]) / 255.;
                let (cover, blurred) = (read(4), read(5));
                // Its edge mixes with the places round it, which have to have a colour too.
                if blurred == 0. {
                    places.push([0.; 8]);
                    continue;
                }
                let far = ((x as f32 + 0.5 - foot.0).hypot(y as f32 + 0.5 - foot.1) / FINE / 540.).min(1.);
                let ([r, g, b], [lr, lg, lb]) = shade(
                    &paint,
                    &deep,
                    [
                        read(0) * 1.5,
                        read(1) * 2.5,
                        (read(2) * 3. - 1.5).clamp(-1.15, 1.15),
                        (read(3) * 3. - 1.5).clamp(-1.3, 1.3),
                    ],
                    far,
                    lamp,
                );
                places.push([r, g, b, lr, lg, lb, cover, blurred]);
            }
        }
        Self { paint, deep, lamp, places }
    }

    /// The four places nearest to `u` across and `v` down it, and the share
    /// each has there.
    fn near(&self, part: &Petal, u: f32, v: f32) -> Option<([&Place; 4], [f32; 4])> {
        let (u, v) = (u - 0.5, v - 0.5);
        if u < 0. || v < 0. || u >= (part.width - 1) as f32 || v >= (part.height - 1) as f32 {
            return None;
        }
        let (x, y) = (u as usize, v as usize);
        let (dx, dy) = (u - x as f32, v - y as f32);
        let first = y * part.width + x;
        let near = [first, first + 1, first + part.width, first + part.width + 1].map(|i| &self.places[i]);
        Some((near, [(1. - dx) * (1. - dy), dx * (1. - dy), (1. - dx) * dy, dx * dy]))
    }
}

/// `flower`'s petals in their colours, those that have not changed as they
/// were. Three at once: a Space's new colour runs through all of them.
fn coloured(flower: &Flower, mut last: [Option<Coloured>; 3]) -> [Option<Coloured>; 3] {
    let Some(strokes) = strokes() else { return [None, None, None] };
    let deep = flower.paints[0][1];
    std::thread::scope(|scope| {
        let work: [_; 3] = std::array::from_fn(|i| {
            let same = |old: &Coloured| old.paint == flower.paints[i] && old.deep == deep && old.lamp == flower.lamp;
            let old = last[i].take().filter(same);
            match old {
                Some(old) => Err(old),
                None => Ok(scope.spawn(move || Coloured::new(strokes, i, flower.paints[i], deep, flower.lamp))),
            }
        });
        work.map(|work| match work {
            Err(old) => Some(old),
            Ok(new) => new.join().ok(),
        })
    })
}

/// A flower to paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flower {
    /// From its foot to its tip, in points.
    pub tall: f32,
    /// The picture's size, in points, and how far under its top the foot is:
    /// further than its height is out of sight.
    pub width: f32,
    pub height: f32,
    pub foot: f32,
    /// How much of the picture, from its foot up, glass is to see.
    pub behind: f32,
    pub open: [f32; 3],
    pub below: [f32; 3],
    pub lean: f32,
    pub paints: [Paint; 3],
    /// The light from under it, linear, and how strong it is.
    pub lamp: [f32; 3],
    pub lit: f32,
    /// Its shade on the page.
    pub cast: Rgba,
}

/// The last flower painted, and its picture.
#[derive(Debug, Default)]
pub struct Canvas {
    painted: Option<(Flower, Option<Arc<RenderImage>>)>,
    /// The foot of the picture as glass sees it, and how much of it that is.
    behind: Option<(f32, Behind)>,
    /// Its petals in their colours, while it is on show: 2.9 MB.
    petals: [Option<Coloured>; 3],
}

impl Canvas {
    /// `flower` as an element of its own size.
    pub fn flower(&mut self, flower: Flower, cx: &mut App) -> impl IntoElement + Styled + use<> {
        if self.painted.as_ref().is_none_or(|(last, _)| *last != flower) {
            self.petals = coloured(&flower, std::mem::take(&mut self.petals));
            let (width, height, pixels) = paint(&flower, &self.petals);
            self.behind = (flower.behind > 0.).then(|| {
                let rows = ((flower.behind * DENSE).round() as usize).min(height);
                (flower.behind, behind(&pixels[(height - rows) * width * 4..], (width, rows)))
            });
            let last = self.painted.replace((flower, bitmap(width as u32, height as u32, pixels)));
            retire(last.and_then(|(_, picture)| picture).into_iter().collect(), cx);
        }
        let picture = self.painted.as_ref().and_then(|(_, picture)| picture.clone());
        canvas(
            |_, _, _| (),
            move |bounds: Bounds<Pixels>, (), window, _| {
                if let Some(picture) = picture {
                    // On whole pixels, so that its lines stay as fine as they are.
                    let scale = window.scale_factor();
                    let whole = |v: Pixels| gpui::px((f32::from(v) * scale).round() / scale);
                    let bounds = Bounds::new(point(whole(bounds.origin.x), whole(bounds.origin.y)), bounds.size);
                    let _ = window.paint_image(bounds, bounds, Default::default(), picture, 0, false);
                }
            },
        )
        .w(pt(flower.width))
        .h(pt(flower.height))
    }

    /// What glass sees of the flower last drawn, `shown` of the way in, on a
    /// page of `blend`: an element to paint before the page, which hides it
    /// again. `place` is where the flower's picture is, once laid out.
    pub fn behind_glass(
        &self,
        blend: &Blend,
        mode: Mode,
        shown: f32,
        place: Rc<Cell<Option<Bounds<Pixels>>>>,
    ) -> Option<impl IntoElement + use<>> {
        let (height, behind) = self.behind.as_ref()?;
        let (height, blend) = (pt(*height), *blend);
        let over: Behind = Arc::new(behind.map(|place| place.map(|part| part * shown)));
        Some(canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                let Some(whole) = place.get() else { return };
                let bounds = Bounds::from_corners(point(whole.left(), whole.bottom() - height), whole.bottom_right());
                paint_under_glass(&blend, mode, bounds, Corners::default(), Some(&over), window);
            },
        ))
    }

    /// The page has gone: its picture is let go.
    pub fn clear(&mut self, cx: &mut App) {
        self.petals = [None, None, None];
        self.behind = None;
        retire(self.painted.take().and_then(|(_, picture)| picture).into_iter().collect(), cx);
    }
}

/// A picture's colours in a few places, each times its cover, then that.
type Behind = Arc<[[f32; 4]; PLACES]>;

/// `pixels`, blue first, averaged round each place of a [`BackdropPicture`].
/// The outer places lie on the picture's edges.
fn behind(pixels: &[u8], (width, height): (usize, usize)) -> Behind {
    const ACROSS: usize = BackdropPicture::WIDTH;
    const DOWN: usize = BackdropPicture::HEIGHT;
    // The place each row or column is nearest to.
    let nearest = |at: usize, of: usize, places: usize| ((at as f32 + 0.5) / of as f32 * (places - 1) as f32).round() as usize;
    let mut sums = [[0.0f32; 4]; PLACES];
    let mut counts = [0.0f32; PLACES];
    for (y, row) in pixels.chunks(width.max(1) * 4).enumerate() {
        let down = nearest(y, height, DOWN) * ACROSS;
        for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
            let place = down + nearest(x, width, ACROSS);
            counts[place] += 1.;
            let cover = f32::from(pixel[3]) / 255.;
            if cover > 0. {
                let sum = &mut sums[place];
                for (part, value) in sum.iter_mut().zip([pixel[2], pixel[1], pixel[0]]) {
                    *part += f32::from(value) / 255. * cover;
                }
                sum[3] += cover;
            }
        }
    }
    Arc::new(std::array::from_fn(|i| sums[i].map(|sum| sum / counts[i].max(1.))))
}

fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn linear([l, a, b]: [f32; 3]) -> [f32; 3] {
    let x = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let y = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let z = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z,
        -1.268_438 * x + 2.609_757_4 * y - 0.341_319_38 * z,
        -0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z,
    ]
    .map(|v| v.clamp(0., 1.))
}

/// Linear light as the screen takes it, worked out once: 0 to 2, with the
/// brightest eased in under white.
fn encoded() -> &'static [f32] {
    static CURVE: OnceLock<Vec<f32>> = OnceLock::new();
    CURVE.get_or_init(|| {
        let eased = |v: f32| if v > 0.86 { 0.86 + 0.14 * ((v - 0.86) / 0.14).tanh() } else { v };
        let curve = |v: f32| if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1. / 2.4) - 0.055 };
        (0..=ENCODED).map(|i| curve(eased(i as f32 * 2. / ENCODED as f32))).collect()
    })
}

const ENCODED: usize = 8192;

/// The colour of a petal where its strokes are `at` and it is `far` from the
/// foot, 0 to 1, and what the lamp adds to it. Both are linear.
fn shade(paint: &Paint, deep: &[f32; 3], at: [f32; 4], far: f32, lamp: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    /// How deep the flower is at its foot, and light at its tips.
    const FORM: f32 = 1.5;
    let [light, shine, tone, warm] = at;
    let [dark, plain, pale, cooler, warmer] = paint;
    let towards = |to: &[f32; 3], by: f32| -> [f32; 3] { std::array::from_fn(|i| (to[i] - plain[i]) * by) };
    let (one, two) = (
        if tone > 0. { towards(pale, tone) } else { towards(dark, -tone) },
        if warm > 0. { towards(warmer, warm / 2.) } else { towards(cooler, -warm / 2.) },
    );
    let mut mixed: [f32; 3] = std::array::from_fn(|i| plain[i] + one[i] + two[i]);
    let low = 1. - smooth(0., 0.62, far);
    let sunk = low * FORM;
    mixed[0] += -0.1 * sunk + 0.055 * smooth(0.45, 1., far) * FORM;
    for (part, deep) in mixed.iter_mut().zip(deep).skip(1) {
        *part += ((*part + deep) * 0.56 - *part) * sunk;
    }
    let colour = linear(mixed);
    let bright = ((colour.iter().sum::<f32>() / 3. - 0.42) / 0.4).clamp(0., 1.);
    let light = if light < 1. { 1. - (1. - light) * (0.95 - 0.33 * bright) } else { light } * (1. - 0.1 * bright);
    let white = 0.06 + 0.36 * ((shine - 0.35) / 0.9).clamp(0., 1.);
    let richer = 0.32 * (1. - light).clamp(0., 1.);
    let own = std::array::from_fn(|i| {
        let c = colour[i];
        let gloss = shine * 0.34 * (white + (1. - white) * c) * (1. + 0.5 * bright);
        c * light * c.max(0.02).powf(richer) * (0.91 + 0.045 * bright) + gloss
    });
    (own, std::array::from_fn(|i| lamp[i] * (0.1 + 0.9 * low) * (0.35 + light * 0.4) * (0.4 + colour[i])))
}

/// The picture's size in pixels, and them: blue first and not multiplied by
/// their cover, as GPUI takes them.
fn paint(flower: &Flower, petals: &[Option<Coloured>; 3]) -> (usize, usize, Vec<u8>) {
    let (width, height) = ((flower.width * DENSE).round() as usize, (flower.height * DENSE).round() as usize);
    let mut over = vec![[0.0f32; 4]; width * height];
    let unit = flower.tall / HEIGHT * DENSE;
    if unit > 0. {
        for (index, coloured) in petals.iter().enumerate() {
            if let Some(coloured) = coloured {
                petal(coloured, flower, index, unit, (width, height), &mut over);
            }
        }
    }
    let shades = Shades::of(&over, width, height);
    let (ink, most) = ([flower.cast.b, flower.cast.g, flower.cast.r].map(|v| f32::from(v) / 255.), flower.cast.a);
    let mut pixels = vec![0; width * height * 4];
    for (i, (pixel, &[r, g, b, a])) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(&over).enumerate() {
        let shade = if a < 1. { shades.at(i % width, i / width) * most * (1. - a) } else { 0. };
        let cover = a + shade;
        if cover > 0. {
            for (part, (own, ink)) in pixel.iter_mut().zip([b, g, r].into_iter().zip(ink)) {
                *part = ((own + ink * shade) / cover * 255. + 0.5) as u8;
            }
            pixel[3] = (cover * 255. + 0.5) as u8;
        }
    }
    (width, height, pixels)
}

/// Petal `index` over what is there, and before it the shade it casts on
/// the petals behind.
fn petal(coloured: &Coloured, flower: &Flower, index: usize, unit: f32, (width, height): (usize, usize), over: &mut [[f32; 4]]) {
    let part = &PETALS[index];
    let turn = turned(index, flower.open[index]);
    let (sin, cos) = flower.lean.to_radians().sin_cos();
    let (middle, foot) = (width as f32 / 2., flower.foot * DENSE);
    let place = |at: (f32, f32)| {
        let (x, y) = turn(at);
        let (x, y) = (x - FOOT.0, y - FOOT.1 + flower.below[index]);
        (middle + (cos * x - sin * y) * unit, foot + (sin * x + cos * y) * unit)
    };
    // It only turns and grows: two of its edges say where every point goes,
    // and so where every pixel comes from.
    let (far_x, far_y) = (part.width as f32 / FINE, part.height as f32 / FINE);
    let start = place((part.x, part.y));
    let (across, down) = (place((part.x + far_x, part.y)), place((part.x, part.y + far_y)));
    let across = ((across.0 - start.0) / part.width as f32, (across.1 - start.1) / part.width as f32);
    let down = ((down.0 - start.0) / part.height as f32, (down.1 - start.1) / part.height as f32);
    let whole = across.0 * down.1 - across.1 * down.0;
    let back = |x: f32, y: f32| {
        let (x, y) = (x - start.0, y - start.1);
        ((x * down.1 - y * down.0) / whole, (y * across.0 - x * across.1) / whole)
    };
    let corners = [(0., 0.), (1., 0.), (0., 1.), (1., 1.)].map(|(u, v)| {
        let (u, v) = (u * part.width as f32, v * part.height as f32);
        (start.0 + u * across.0 + v * down.0, start.1 + u * across.1 + v * down.1)
    });
    let curve = encoded();
    // The shade falls a little down and to the right.
    let falls = (9. * unit, 15. * unit);
    for (by, shades) in [(falls, true), ((0., 0.), false)] {
        if shades && index == 0 {
            continue;
        }
        let range = |least: f32, most: f32, of: usize| (least.floor().max(0.) as usize, (most.ceil().max(0.) as usize).min(of));
        let (xs, ys) = (corners.map(|c| c.0 + by.0), corners.map(|c| c.1 + by.1));
        let least = |of: [f32; 4]| of.into_iter().fold(f32::MAX, f32::min);
        let most = |of: [f32; 4]| of.into_iter().fold(f32::MIN, f32::max);
        let ((left, right), (top, end)) = (range(least(xs), most(xs), width), range(least(ys), most(ys), height));
        for y in top..end {
            for x in left..right {
                let pixel = &mut over[y * width + x];
                if shades && pixel[3] == 0. {
                    continue;
                }
                let (u, v) = back(x as f32 + 0.5 - by.0, y as f32 + 0.5 - by.1);
                let Some((near, share)) = coloured.near(part, u, v) else { continue };
                let read = |kind: usize| -> f32 {
                    near[0][kind] * share[0] + near[1][kind] * share[1] + near[2][kind] * share[2] + near[3][kind] * share[3]
                };
                if shades {
                    let left = 1. - read(7) * 0.5;
                    pixel[..3].iter_mut().for_each(|part| *part *= left);
                    continue;
                }
                let cover = read(6);
                if cover == 0. {
                    continue;
                }
                for (kind, part) in pixel[..3].iter_mut().enumerate() {
                    let light = (read(kind) + read(kind + 3) * flower.lit).clamp(0., 2.);
                    let colour = curve[(light * (ENCODED / 2) as f32 + 0.5) as usize];
                    *part = *part * (1. - cover) + colour * cover;
                }
                pixel[3] = pixel[3] * (1. - cover) + cover;
            }
        }
    }
}

/// The flower's soft shade on the page: its cover a little lower, blurred.
/// Worked out at a quarter of the size, where a blur is quick.
struct Shades {
    width: usize,
    height: usize,
    cover: Vec<f32>,
}

impl Shades {
    const STEP: usize = 4;
    const DOWN: isize = 2;
    const REACH: isize = 3;

    fn of(over: &[[f32; 4]], width: usize, height: usize) -> Self {
        let (w, h) = (width.div_ceil(Self::STEP).max(1), height.div_ceil(Self::STEP).max(1));
        let mut shades = Self { width: w, height: h, cover: vec![0.0; w * h] };
        for (y, row) in over.chunks(width.max(1)).enumerate() {
            for (x, pixel) in row.iter().enumerate() {
                shades.cover[y / Self::STEP * w + x / Self::STEP] += pixel[3] / (Self::STEP * Self::STEP) as f32;
            }
        }
        // Three plain averages are as good as a Gaussian.
        for down in [Self::DOWN, 0, 0] {
            for (across, along, down) in [(1, 0, 0), (0, 1, down)] {
                shades.cover = (0..(w * h) as isize)
                    .map(|i| {
                        let (x, y) = (i % w as isize, i / w as isize);
                        let reach = -Self::REACH..=Self::REACH;
                        reach.map(|d| shades.read(x + d * across, y + d * along - down)).sum::<f32>()
                            / (2 * Self::REACH + 1) as f32
                    })
                    .collect();
            }
        }
        shades
    }

    /// The flower goes on under the field: its last row stands for the rest.
    fn read(&self, x: isize, y: isize) -> f32 {
        if x < 0 || y < 0 || x >= self.width as isize {
            return 0.;
        }
        self.cover[y.min(self.height as isize - 1) as usize * self.width + x as usize]
    }

    /// How dark it is where a pixel of the whole picture is.
    fn at(&self, x: usize, y: usize) -> f32 {
        let place = |v: usize| (v as f32 + 0.5) / Self::STEP as f32 - 0.5;
        let (u, v) = (place(x), place(y));
        let (left, top) = (u.floor(), v.floor());
        let (dx, dy) = (u - left, v - top);
        let read = |i: isize, j: isize| self.read(left as isize + i, (top as isize + j).max(0));
        (read(0, 0) * (1. - dx) + read(1, 0) * dx) * (1. - dy) + (read(0, 1) * (1. - dx) + read(1, 1) * dx) * dy
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use merlin_theme::Mode;
    use merlin_theme::blend::{Hue, ramp};
    use merlin_theme::tokens::new_tab::tulip;

    fn flower() -> Flower {
        let hues = tulip::petals(&ramp(&[Hue::at(20., 0.7)]));
        Flower {
            tall: 100.,
            width: 200.,
            height: 105.,
            foot: 124.,
            behind: 0.,
            open: [1.; 3],
            below: [0.; 3],
            lean: 0.,
            paints: std::array::from_fn(|i| tulip::paint(Mode::Dark, i, hues[i])),
            lamp: tulip::lamp(hues[0]),
            lit: 0.,
            cast: tulip::cast(Mode::Dark, hues[0]),
        }
    }

    fn painted(flower: &Flower) -> (usize, usize, Vec<u8>) {
        paint(flower, &coloured(flower, Default::default()))
    }

    fn at((width, _, pixels): &(usize, usize, Vec<u8>), x: usize, y: usize) -> [u8; 4] {
        std::array::from_fn(|i| pixels[(y * width + x) * 4 + i])
    }

    #[test]
    fn it_stands_in_the_middle_with_its_foot_out_of_sight() {
        let picture = painted(&flower());
        assert_eq!((picture.0, picture.1, picture.2.len()), (400, 210, 400 * 210 * 4));
        // Solid along the bottom, where the field's edge cuts it, and clear at the corners.
        assert_eq!(at(&picture, 200, 209)[3], 255);
        assert!([(0, 0), (399, 0), (2, 209), (397, 209)].iter().all(|&(x, y)| at(&picture, x, y)[3] < 12));
        // Its tips are at the logo's heights: the middle one is the highest.
        let top = |x: usize| (0..210).find(|&y| at(&picture, x, y)[3] == 255).unwrap();
        assert!(top(200) < top(111) && top(200) < top(289), "{} {} {}", top(111), top(200), top(289));
    }

    #[test]
    fn its_front_petal_is_lighter_and_a_lamp_lights_its_foot() {
        let sum = |c: [u8; 4]| c[..3].iter().map(|&v| u32::from(v)).sum::<u32>();
        let mean = |picture: &(usize, usize, Vec<u8>), xs: std::ops::Range<usize>, ys: std::ops::Range<usize>| {
            let count = (xs.len() * ys.len()) as u32;
            ys.flat_map(|y| xs.clone().map(move |x| (x, y))).map(|(x, y)| sum(at(picture, x, y))).sum::<u32>() / count
        };
        let (plain, lamp) = (painted(&flower()), painted(&Flower { lit: 0.75, ..flower() }));
        assert!(mean(&plain, 250..270, 90..130) > mean(&plain, 130..150, 90..130) + 40);
        assert!(mean(&lamp, 190..230, 190..209) > mean(&plain, 190..230, 190..209) + 20);
    }

    #[test]
    fn glass_sees_the_flower_where_it_is_and_nothing_beside_it() {
        // All of it down to its foot, with the last 90 points for the glass.
        let (width, height, pixels) = painted(&Flower { height: 165., ..flower() });
        let rows = 90 * 2;
        let seen = behind(&pixels[(height - rows) * width * 4..], (width, rows));
        let place = |x: usize, y: usize| seen[y * BackdropPicture::WIDTH + x];
        let last = BackdropPicture::WIDTH - 1;
        // Solid in the middle of its top, clear at the sides and under its foot.
        assert!(place(last / 2, 0)[3] > 0.95, "{:?}", place(last / 2, 0));
        for y in 0..BackdropPicture::HEIGHT {
            assert!(place(0, y)[3] < 0.03 && place(last, y)[3] < 0.03, "row {y}: {:?} {:?}", place(0, y), place(last, y));
        }
        assert!((0..=last).all(|x| place(x, BackdropPicture::HEIGHT - 1)[3] < 0.03));
        // Red as the flower is, not blue.
        assert!(place(last / 2, 0)[0] > place(last / 2, 0)[2]);
    }

    #[test]
    fn behind_the_field_none_of_it_shows() {
        let picture = painted(&Flower { below: [520.; 3], open: [0.; 3], ..flower() });
        assert!(picture.2.chunks(4).all(|pixel| pixel[3] < 40));
    }
}

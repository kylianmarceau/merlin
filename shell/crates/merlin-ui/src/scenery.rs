//! The small pictures Settings shows a choice with: a background of broad
//! folds in the Space's own colours, by day and by night, a small Merlin
//! window on it drawn to scale, and one panel in both of its materials.
//!
//! They are painted here, pixel by pixel, rather than kept as files: they
//! wear the Space's colours, follow the other choices and shift with the
//! pointer. What doesn't change from frame to frame is painted once and then
//! only moved about.

use std::rc::Rc;

use merlin_theme::blend::{Blend, Hue};
use merlin_theme::tokens::pictures as shape;
use merlin_theme::{Mode, Rgba};

/// Red, green and blue, 0 to 255, not yet rounded.
type Ink = [f32; 3];

fn ink(color: Rgba) -> Ink {
    [f32::from(color.r), f32::from(color.g), f32::from(color.b)]
}

fn mix(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

fn mixed(from: Ink, to: Ink, t: f32) -> Ink {
    std::array::from_fn(|part| mix(from[part], to[part], t))
}

/// How much of a soft edge has come, `away` of its widths past the middle.
fn softly(away: f32) -> f32 {
    1.0 / (1.0 + (-1.702 * away).exp())
}

/// Colours along a line, from one place to another.
struct Ramp<const N: usize> {
    from: (f32, f32),
    along: (f32, f32),
    stops: [(f32, Ink, f32); N],
}

impl<const N: usize> Ramp<N> {
    /// `stops` are how far along each is, its colour, and how much of it.
    fn new(from: (f32, f32), to: (f32, f32), stops: [(f32, Ink, f32); N]) -> Self {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let long = (dx * dx + dy * dy).max(f32::EPSILON);
        Self { from, along: (dx / long, dy / long), stops }
    }

    fn at(&self, x: f32, y: f32) -> (Ink, f32) {
        let t = (x - self.from.0) * self.along.0 + (y - self.from.1) * self.along.1;
        let next = self.stops.iter().position(|stop| stop.0 >= t).unwrap_or(N - 1).max(1);
        let ((a, from, much), (b, to, most)) = (self.stops[next - 1], self.stops[next]);
        let t = ((t - a) / (b - a)).clamp(0.0, 1.0);
        (mixed(from, to, t), mix(much, most, t))
    }
}

/// A box with round corners: top left, top right, bottom right, bottom left.
#[derive(Clone, Copy, Debug)]
struct Plate {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    round: [f32; 4],
}

impl Plate {
    fn new(x: f32, y: f32, w: f32, h: f32, round: f32) -> Self {
        let (w, h) = (w.max(0.0), h.max(0.0));
        Self { x, y, w, h, round: [round.min(w / 2.0).min(h / 2.0); 4] }
    }

    fn disc(x: f32, y: f32, r: f32) -> Self {
        Self::new(x - r, y - r, 2.0 * r, 2.0 * r, r)
    }

    fn rounded(self, round: [f32; 4]) -> Self {
        Self { round, ..self }
    }

    fn inset(self, by: f32) -> Self {
        let round = self.round.map(|round| (round - by).max(0.0));
        Self { x: self.x + by, y: self.y + by, w: self.w - 2.0 * by, h: self.h - 2.0 * by, round }
    }

    /// How far a place is outside its edge; below zero inside it.
    fn away(&self, x: f32, y: f32) -> f32 {
        let (half_w, half_h) = (self.w / 2.0, self.h / 2.0);
        let (dx, dy) = (x - self.x - half_w, y - self.y - half_h);
        let round = self.round[match (dx > 0.0, dy > 0.0) {
            (false, false) => 0,
            (true, false) => 1,
            (true, true) => 2,
            (false, true) => 3,
        }];
        let (ax, ay) = (dx.abs() - half_w + round, dy.abs() - half_h + round);
        let (out_x, out_y) = (ax.max(0.0), ay.max(0.0));
        (out_x * out_x + out_y * out_y).sqrt() + ax.max(ay).min(0.0) - round
    }
}

/// A sheet to paint on, `scale` pixels to a point, whose top left is at
/// `from`. Each pixel is its colour weighed by how much of it there is, and
/// that.
#[derive(Clone, Debug)]
struct Sheet {
    wide: usize,
    high: usize,
    scale: f32,
    from: (f32, f32),
    pixels: Vec<[f32; 4]>,
}

impl Sheet {
    fn new(from: (f32, f32), size: (f32, f32), scale: f32) -> Self {
        let pixels = |points: f32| (points * scale).round().max(1.0) as usize;
        let (wide, high) = (pixels(size.0), pixels(size.1));
        Self { wide, high, scale, from, pixels: vec![[0.0; 4]; wide * high] }
    }

    /// Paints `of` each pixel of the box around `plate`, `more` further out.
    fn paint(&mut self, plate: &Plate, more: f32, of: impl Fn(f32, f32) -> (Ink, f32)) {
        let pixel = |at: f32, from: f32, most: usize| (((at - from) * self.scale).max(0.0) as usize).min(most);
        let columns =
            pixel(plate.x - more, self.from.0, self.wide)..pixel(plate.x + plate.w + more + 1.0, self.from.0, self.wide);
        let rows = pixel(plate.y - more, self.from.1, self.high)..pixel(plate.y + plate.h + more + 1.0, self.from.1, self.high);
        for row in rows {
            let y = self.from.1 + (row as f32 + 0.5) / self.scale;
            let line = &mut self.pixels[row * self.wide..][columns.clone()];
            for (column, pixel) in columns.clone().zip(line) {
                let (ink, much) = of(self.from.0 + (column as f32 + 0.5) / self.scale, y);
                if much > 0.0 {
                    lay(pixel, ink, much.min(1.0));
                }
            }
        }
    }

    fn fill(&mut self, plate: Plate, ink: Ink, much: f32) {
        let scale = self.scale;
        self.paint(&plate, 1.0, |x, y| (ink, much * (0.5 - plate.away(x, y) * scale).clamp(0.0, 1.0)));
    }

    fn fill_with(&mut self, plate: Plate, of: impl Fn(f32, f32) -> (Ink, f32)) {
        let scale = self.scale;
        self.paint(&plate, 1.0, |x, y| {
            let inside = (0.5 - plate.away(x, y) * scale).clamp(0.0, 1.0);
            if inside <= 0.0 {
                return ([0.0; 3], 0.0);
            }
            let (ink, much) = of(x, y);
            (ink, much * inside)
        });
    }

    /// A line this wide along the edge of `plate`, half of it inside.
    fn line(&mut self, plate: Plate, width: f32, of: impl Fn(f32, f32) -> (Ink, f32)) {
        let scale = self.scale;
        // A line thinner than a pixel is a fainter one.
        let thin = (width * scale).min(1.0);
        self.paint(&plate, width + 1.0, |x, y| {
            let on = (0.5 + (width.max(1.0 / scale) / 2.0 - plate.away(x, y).abs()) * scale).clamp(0.0, 1.0);
            if on <= 0.0 {
                return ([0.0; 3], 0.0);
            }
            let (ink, much) = of(x, y);
            (ink, much * on * thin)
        });
    }

    /// The shadow `plate` throws, `soft` points from dark to gone.
    fn shade(&mut self, plate: Plate, soft: f32, ink: Ink, much: f32) {
        self.paint(&plate, soft * 3.0, |x, y| (ink, much * softly(-plate.away(x, y) / soft)));
    }

    /// Cuts away what is outside `plate`.
    fn keep(&mut self, plate: Plate) {
        for (at, pixel) in self.pixels.iter_mut().enumerate() {
            let x = self.from.0 + ((at % self.wide) as f32 + 0.5) / self.scale;
            let y = self.from.1 + ((at / self.wide) as f32 + 0.5) / self.scale;
            let inside = (0.5 - plate.away(x, y) * self.scale).clamp(0.0, 1.0);
            pixel.iter_mut().for_each(|part| *part *= inside);
        }
    }

    /// Lays `other` over it, moved by `by` points.
    fn lay_over(&mut self, other: &Sheet, by: (f32, f32)) {
        debug_assert_eq!(self.scale.to_bits(), other.scale.to_bits(), "both as sharp");
        let (dx, dy) = ((other.from.0 + by.0 - self.from.0) * self.scale, (other.from.1 + by.1 - self.from.1) * self.scale);
        for row in 0..self.high {
            let y = row as f32 - dy;
            if y <= -1.0 || y >= other.high as f32 {
                continue;
            }
            for column in 0..self.wide {
                let x = column as f32 - dx;
                if x <= -1.0 || x >= other.wide as f32 {
                    continue;
                }
                let [r, g, b, much] = other.between(x, y);
                if much > 0.0 {
                    let pixel = &mut self.pixels[row * self.wide + column];
                    let left = 1.0 - much;
                    *pixel = [r + pixel[0] * left, g + pixel[1] * left, b + pixel[2] * left, much + pixel[3] * left];
                }
            }
        }
    }

    /// What lies between four pixels; nothing past the edges.
    fn between(&self, x: f32, y: f32) -> [f32; 4] {
        let (left, top) = (x.floor(), y.floor());
        let (u, v) = (x - left, y - top);
        let at = |x: f32, y: f32| {
            let inside = x >= 0.0 && y >= 0.0 && x < self.wide as f32 && y < self.high as f32;
            if inside { self.pixels[y as usize * self.wide + x as usize] } else { [0.0; 4] }
        };
        if u == 0.0 && v == 0.0 {
            return at(left, top);
        }
        let (a, b, c, d) = (at(left, top), at(left + 1.0, top), at(left, top + 1.0), at(left + 1.0, top + 1.0));
        std::array::from_fn(|part| mix(mix(a[part], b[part], u), mix(c[part], d[part], u), v))
    }

    /// Its pixels as the platform draws them: blue first, whole numbers.
    fn bgra(&self) -> Vec<u8> {
        self.pixels.iter().flat_map(|[r, g, b, much]| [*b, *g, *r, much * 255.0]).map(|part| (part + 0.5) as u8).collect()
    }
}

fn lay(pixel: &mut [f32; 4], ink: Ink, much: f32) {
    let left = 1.0 - much;
    for part in 0..3 {
        pixel[part] = ink[part] * much + pixel[part] * left;
    }
    pixel[3] = much + pixel[3] * left;
}

/// What lies behind everything: no holes, and a little larger than the
/// picture on every side, so that it can shift.
#[derive(Clone, Debug)]
struct Ground {
    wide: usize,
    high: usize,
    scale: f32,
    inks: Vec<Ink>,
}

impl Ground {
    /// The colour `x`, `y` points from its top left.
    fn at(&self, x: f32, y: f32) -> Ink {
        let (x, y) = (x * self.scale - 0.5, y * self.scale - 0.5);
        let (x, y) = (x.clamp(0.0, self.wide as f32 - 1.0), y.clamp(0.0, self.high as f32 - 1.0));
        let (left, top) = (x as usize, y as usize);
        let (u, v) = (x - left as f32, y - top as f32);
        let (right, under) = ((left + 1).min(self.wide - 1), (top + 1).min(self.high - 1));
        let row = |y: usize| mixed(self.inks[y * self.wide + left], self.inks[y * self.wide + right], u);
        mixed(row(top), row(under), v)
    }
}

/// A warmer neighbour of a hue, for what the light falls on.
fn warmer(hue: Hue) -> Hue {
    let far = (hue.rich() * shape::WARMS).min(1.0);
    let share = mix(0.5, 1.0, far);
    let warm = hue.towards(Hue { x: shape::WARM.0, y: shape::WARM.1 }, shape::WARMTH);
    Hue { x: warm.x * share, y: warm.y * share }
}

/// Broad folds lying over each other, each with its own soft shade.
fn folds(size: (f32, f32), scale: f32, hues: [Hue; 2], night: bool) -> Ground {
    let (w, h) = size;
    let [near, far] = hues;
    let light = warmer(near);
    let tone = |hue: Hue, light: f32, share: f32| ink(hue.ink(light, share));
    let base = if night {
        [(0.0, tone(far, 0.22, 0.6), 1.0), (1.0, tone(near, 0.34, 0.7), 1.0)]
    } else {
        [(0.0, tone(near, 0.95, 0.2), 1.0), (1.0, tone(far, 0.87, 0.4), 1.0)]
    };
    let base = Ramp::new((0.0, 0.0), (w, h), base);
    let pixels = |points: f32| (points * scale).round().max(1.0) as usize;
    let (wide, high) = (pixels(w), pixels(h));
    let place = |at: usize| (at as f32 + 0.5) / scale;
    let mut inks: Vec<Ink> = (0..wide * high).map(|at| base.at(place(at % wide), place(at / wide)).0).collect();
    let unit = w / shape::FOLDS_DRAWN_AT;
    let (shade, much) = if night { ([0.0; 3], 0.55) } else { (tone(far, 0.42, 0.5), 0.4) };
    for fold in &shape::FOLDS {
        let shape::Fold { top, foot, bow, near: n } = *fold;
        let hue = near.towards(light, 0.5 * (1.0 - n)).towards(far, n);
        let lit = hue.towards(light, 0.5 * (1.0 - n));
        let stops = if night {
            [
                (0.0, tone(lit, mix(0.74, 0.3, n), 0.84), 1.0),
                (0.34, tone(hue, mix(0.5, 0.34, n), 0.84), 1.0),
                (1.0, tone(hue, mix(0.3, 0.15, n), 0.6), 1.0),
            ]
        } else {
            [
                (0.0, tone(lit, mix(0.985, 0.84, n), mix(0.16, 0.5, n)), 1.0),
                (0.34, tone(hue, mix(0.91, 0.78, n), mix(0.34, 0.6, n)), 1.0),
                (1.0, tone(hue, mix(0.78, 0.58, n), mix(0.56, 0.8, n)), 1.0),
            ]
        };
        let ramp = Ramp::new((w * 0.2, h * (top - 0.1)), (w * 0.72, h * (foot + 0.22)), stops);
        // Its edge runs from the left, low, to the right, high.
        let edge = [
            (-0.1 * w, foot * h),
            (w * (0.16 + 0.3 * bow), h * (foot + 0.12)),
            (w * (0.44 - 0.12 * bow), h * (top + 0.06)),
            (1.1 * w, h * (top + 0.1 * bow)),
        ];
        let edge = heights(edge, wide, scale);
        let (soft, lifted) = (shape::FOLD_SOFT * unit, shape::FOLD_LIFTS * unit);
        for (row, line) in inks.chunks_exact_mut(wide).enumerate() {
            let y = place(row);
            for (column, pixel) in line.iter_mut().enumerate() {
                let (top, slope) = edge[column];
                let inside = (y - top) * slope;
                if inside < -3.5 * soft {
                    continue;
                }
                let covered = (0.5 + inside * scale).clamp(0.0, 1.0);
                if covered < 1.0 {
                    *pixel = mixed(*pixel, shade, much * softly((inside + lifted * slope) / soft));
                }
                if covered > 0.0 {
                    *pixel = mixed(*pixel, ramp.at(place(column), y).0, covered);
                }
            }
        }
    }
    Ground { wide, high, scale, inks }
}

/// How high a curve is over each pixel across, and how upright it stands
/// there: 1 where it runs level.
fn heights(curve: [(f32, f32); 4], wide: usize, scale: f32) -> Vec<(f32, f32)> {
    const STEPS: usize = 96;
    let at = |t: f32| {
        let (s, [a, b, c, d]) = (1.0 - t, curve);
        let weigh = |a: f32, b: f32, c: f32, d: f32| s * s * s * a + 3.0 * s * s * t * b + 3.0 * s * t * t * c + t * t * t * d;
        (weigh(a.0, b.0, c.0, d.0), weigh(a.1, b.1, c.1, d.1))
    };
    let points: Vec<(f32, f32)> = (0..=STEPS).map(|step| at(step as f32 / STEPS as f32)).collect();
    let mut next = 1;
    (0..wide)
        .map(|column| {
            let x = (column as f32 + 0.5) / scale;
            while next < STEPS && points[next].0 < x {
                next += 1;
            }
            let ((x0, y0), (x1, y1)) = (points[next - 1], points[next]);
            let (run, rise) = ((x1 - x0).max(f32::EPSILON), y1 - y0);
            (y0 + rise * ((x - x0) / run).clamp(0.0, 1.0), run / (run * run + rise * rise).sqrt())
        })
        .collect()
}

/// The background as glass shows it: blurred, and toned as the system's own
/// glass tones what lies behind it. One pixel to a point.
fn frosted(ground: &Ground, night: bool) -> Ground {
    let every = ground.scale;
    let (wide, high) = ((ground.wide as f32 / every).ceil() as usize, (ground.high as f32 / every).ceil() as usize);
    let middle = |at: usize| at as f32 + 0.5;
    let mut inks: Vec<Ink> = (0..wide * high).map(|at| ground.at(middle(at % wide), middle(at / wide))).collect();
    blur(&mut inks, wide, high, shape::FROST);
    let glass = if night { &shape::GLASS_BY_NIGHT } else { &shape::GLASS_BY_DAY };
    for ink in &mut inks {
        let light = 0.2126 * ink[0] + 0.7152 * ink[1] + 0.0722 * ink[2];
        let toned = mix(glass.tone(light), light, glass.clear);
        *ink = ink.map(|part| (toned + glass.live * (part - light)).clamp(0.0, 255.0));
    }
    Ground { wide, high, scale: 1.0, inks }
}

/// Three box blurs in a row, which come within a hair of a true one.
fn blur(inks: &mut [Ink], wide: usize, high: usize, soft: f32) {
    let reach = (((4.0 * soft * soft + 1.0).sqrt() - 1.0) / 2.0).round().max(1.0) as usize;
    let mut other = inks.to_vec();
    for _ in 0..3 {
        run(inks, &mut other, (high, wide), (wide, 1), reach);
        run(&other, inks, (wide, high), (1, wide), reach);
    }
}

/// One box blur along `lines` lines of `long` pixels: `next_line` and
/// `next` are how far apart they lie.
fn run(from: &[Ink], to: &mut [Ink], (lines, long): (usize, usize), (next_line, next): (usize, usize), reach: usize) {
    let share = 1.0 / (2 * reach + 1) as f32;
    for line in 0..lines {
        let at = |place: isize| from[line * next_line + place.clamp(0, long as isize - 1) as usize * next];
        let reach = reach as isize;
        let mut sum: Ink = [0.0; 3];
        for place in -reach..=reach {
            let ink = at(place);
            (0..3).for_each(|part| sum[part] += ink[part]);
        }
        for place in 0..long as isize {
            to[line * next_line + place as usize * next] = sum.map(|part| part * share);
            let (comes, goes) = (at(place + reach + 1), at(place - reach));
            (0..3).for_each(|part| sum[part] += comes[part] - goes[part]);
        }
    }
}

/// What the pictures show of the person's own Merlin.
#[derive(Clone, Debug, PartialEq)]
pub struct Looks {
    /// The Space's colours, which way they run and how strong they are.
    pub hues: Vec<Hue>,
    pub angle: f64,
    pub strength: f64,
    /// The accent by day and by night.
    pub accents: [Rgba; 2],
    /// How far the tabs are from the top of the window to its side, 0 to 1.
    pub side: f32,
    /// How much of the Space's colour the glass has, 0 to 1.
    pub tint: f32,
}

impl Looks {
    fn pair(&self) -> [Hue; 2] {
        let first = self.hues.first().copied().unwrap_or(Hue::GREY);
        [first, self.hues.get(1).copied().unwrap_or(first)]
    }

    fn accent(&self, night: bool) -> Ink {
        ink(self.accents[usize::from(night)])
    }

    /// What of it a picture's background depends on.
    fn ground_key(&self) -> [u32; 4] {
        let [near, far] = self.pair();
        [near.x, near.y, far.x, far.y].map(f32::to_bits)
    }
}

/// The colours of a small window, by day or by night.
struct Wears {
    night: bool,
    accent: Ink,
    /// The Space's colours over it, as a few places across and down.
    shell: Vec<Ink>,
    hero: [Ink; 2],
}

const SHELL: (usize, usize) = (12, 8);

impl Wears {
    fn new(looks: &Looks, night: bool) -> Self {
        let mode = if night { Mode::Dark } else { Mode::Light };
        let blend = Blend::new(&looks.hues, looks.angle, looks.strength, mode);
        let [first, second] = looks.pair();
        let hero = if night { [(0.5, 0.72), (0.34, 0.66)] } else { [(0.84, 0.5), (0.72, 0.64)] };
        Self {
            night,
            accent: looks.accent(night),
            shell: blend.fine_picture(SHELL.0, SHELL.1).collect(),
            hero: [ink(first.ink(hero[0].0, hero[0].1)), ink(second.ink(hero[1].0, hero[1].1))],
        }
    }

    fn of(&self, pair: (Rgba, Rgba)) -> Ink {
        ink(if self.night { pair.1 } else { pair.0 })
    }

    /// The window at a place, each way from 0 to 1.
    fn shell(&self, x: f32, y: f32) -> Ink {
        let (wide, high) = SHELL;
        let (x, y) = (x.clamp(0.0, 1.0) * (wide - 1) as f32, y.clamp(0.0, 1.0) * (high - 1) as f32);
        let (left, top) = ((x as usize).min(wide - 2), (y as usize).min(high - 2));
        let (u, v) = (x - left as f32, y - top as f32);
        let row = |y: usize| mixed(self.shell[y * wide + left], self.shell[y * wide + left + 1], u);
        mixed(row(top), row(top + 1), v)
    }
}

/// A small window `at` a place on `sheet`, a `unit` of its drawing that many
/// points. `side` is how far its tabs are from the top to its side, and
/// `hero` how much of the page its picture takes.
fn window(sheet: &mut Sheet, at: Plate, unit: f32, side: f32, hero: f32, wears: &Wears) {
    let (u, night) = (unit, wears.night);
    let Plate { x, y, w, h, .. } = at;
    let on = wears.of(shape::WINDOW_INK);
    let inks = [wears.accent, wears.of(shape::SITES[0]), wears.of(shape::SITES[1]), wears.of(shape::SITES[2])];
    let bar = wears.of(shape::WINDOW_BAR);
    let whole = Plate::new(x, y, w, h, 7.0 * u);
    // Painted apart, so that its round corners cut everything in it.
    let mut own = Sheet { pixels: vec![[0.0; 4]; sheet.pixels.len()], ..*sheet };
    own.fill_with(Plate::new(x, y, w, h, 0.0), |px, py| (wears.shell((px - x) / w, (py - y) / h), 1.0));
    let (left, top) = (x + mix(2.4, 27.0, side) * u, y + mix(11.0, 2.4, side) * u);
    let (right, foot) = (x + w - 2.4 * u, y + h - 2.4 * u);
    let small = |x: f32, y: f32, w: f32, h: f32, round: f32| Plate::new(x, y, w * u, h * u, round * u);

    // The sidebar: favourites, then the tabs, the open one on its plate.
    let there = (side * 1.4 - 0.2).clamp(0.0, 1.0);
    if there > 0.0 {
        let x = x - 20.0 * u * (1.0 - side);
        for at in 0..3 {
            let across = x + (3.4 + at as f32 * 7.1) * u;
            own.fill(small(across, y + 12.0 * u, 6.0, 5.6, 1.9), on, 0.13 * there);
            own.fill(small(across + 1.9 * u, y + 13.7 * u, 2.2, 2.2, 0.7), inks[at + 1], there);
        }
        for (at, long) in [11.5, 9.0, 12.5, 7.5, 10.5, 8.5].into_iter().enumerate() {
            let down = y + (21.5 + at as f32 * 7.3) * u;
            if down > y + h {
                break;
            }
            if at == 0 {
                let (plate, much) = if night { (on, 0.17) } else { ([255.0; 3], 0.8) };
                own.fill(small(x + 3.2 * u, down, 21.0, 6.0, 1.9), plate, much * there);
            }
            own.fill(small(x + 5.0 * u, down + 1.9 * u, 2.2, 2.2, 0.7), inks[at % 4], there);
            let words = if at == 0 { 0.8 } else { 0.42 };
            own.fill(small(x + 8.9 * u, down + 2.3 * u, long, 1.4, 0.7), on, words * there);
        }
    }

    // The tabs along the top, the open one joined to the page.
    let tabs = 1.0 - side;
    let there = (tabs * 1.4 - 0.2).clamp(0.0, 1.0);
    if there > 0.0 {
        let y = y - 9.0 * u * side;
        for (at, long) in [13.0, 11.0, 12.0, 9.0].into_iter().enumerate() {
            let across = x + (22.5 + at as f32 * 24.0) * u;
            if across > right {
                break;
            }
            if at == 0 {
                open_tab(&mut own, across, top + 0.5 * u, u, bar, there);
            }
            let middle = y + 6.9 * u;
            own.fill(small(across + 2.6 * u, middle - 1.1 * u, 2.2, 2.2, 0.7), inks[at % 3], there);
            let words = if at == 0 { 0.8 } else { 0.42 };
            own.fill(small(across + 6.5 * u, middle - 0.7 * u, long, 1.4, 0.7), on, words * there);
        }
    }
    for (at, light) in shape::LIGHTS.into_iter().enumerate() {
        own.fill(Plate::disc(x + (6.0 + at as f32 * 4.5) * u, y + 6.2 * u, 1.45 * u), ink(light), 1.0);
    }

    // The page, under its toolbar.
    let round = 3.6 * u;
    let page = Plate::new(left, top, right - left, foot - top, round);
    own.fill(page, wears.of(shape::WINDOW_PAGE), 1.0);
    own.fill(Plate { h: 8.0 * u, ..page }.rounded([page.round[0], page.round[1], 0.0, 0.0]), bar, 1.0);
    for at in 0..2 {
        own.fill(Plate::disc(left + (4.6 + at as f32 * 4.0) * u, top + 4.0 * u, 0.95 * u), on, 0.4);
    }
    let address = (26.0 * u).min((right - left) * 0.4);
    own.fill(Plate::new(left + 13.0 * u, top + 3.3 * u, address, 1.4 * u, 0.7 * u), on, 0.4);
    let (across, down) = (left + 5.0 * u, top + 12.5 * u);
    let wide = right - left - 10.0 * u;
    let tall = (9.0 * u).max((foot - down) * hero);
    let picture = Ramp::new((across, down), (across + wide, down + tall), [(0.0, wears.hero[0], 1.0), (1.0, wears.hero[1], 1.0)]);
    let inside = |y: f32| y < foot;
    own.fill_with(
        Plate::new(across, down, wide, tall, 2.2 * u),
        |x, y| if inside(y) { picture.at(x, y) } else { ([0.0; 3], 0.0) },
    );
    for (at, long) in [0.94, 0.8, 0.88, 0.5].into_iter().enumerate() {
        let down = down + tall + (3.6 + at as f32 * 3.4) * u;
        if inside(down + 1.3 * u) {
            own.fill(Plate::new(across, down, wide * long, 1.3 * u, 0.65 * u), on, 0.24);
        }
    }
    own.line(page, 0.5, |_, _| ([0.0; 3], if night { 0.3 } else { 0.1 }));

    own.keep(whole);
    let rim = if night { 0.34 } else { 0.8 };
    own.line(whole.inset(0.3), 0.6, |_, _| ([255.0; 3], rim));
    sheet.shade(Plate { y: y + 3.0 * u, ..whole }, 4.5 * u, [0.0; 3], if night { 0.55 } else { 0.3 });
    sheet.lay_over(&own, (0.0, 0.0));
}

/// The open tab from `x`, standing on `foot`: round above, and below it
/// curves out into what it stands on.
fn open_tab(sheet: &mut Sheet, x: f32, foot: f32, u: f32, ink: Ink, much: f32) {
    let (tall, wide, round, curve) = (8.6 * u, 23.0 * u, 2.6 * u, 2.0 * u);
    sheet.fill(Plate::new(x, foot - tall, wide, tall, 0.0).rounded([round, round, 0.0, 0.0]), ink, much);
    let scale = sheet.scale;
    for (from, middle) in [(x - curve, x - curve), (x + wide, x + wide + curve)] {
        sheet.fill_with(Plate::new(from, foot - curve, curve, curve, 0.0), |px, py| {
            let (dx, dy) = (px - middle, py - (foot - curve));
            let past = (dx * dx + dy * dy).sqrt() - curve;
            (ink, much * (0.5 + past * scale).clamp(0.0, 1.0))
        });
    }
}

/// What stands on one of Merlin's panels, the page controls made small:
/// `glass` or solid.
fn panel(sheet: &mut Sheet, at: Plate, glass: bool, night: bool, lean: Ink) {
    let Plate { x, y, w, h, .. } = at;
    let on = if night { [255.0; 3] } else { ink(shape::PANEL_INK) };
    let (tile, much) = match (glass, night) {
        (true, true) => shape::GLASS_TILE_BY_NIGHT,
        (true, false) => shape::GLASS_TILE_BY_DAY,
        (false, true) => shape::SOLID_TILE_BY_NIGHT,
        (false, false) => shape::SOLID_TILE_BY_DAY,
    };
    let tile = ink(tile);
    const GAP: f32 = 2.6;
    const PAD: f32 = 5.5;
    let (wide, high) = ((w - 2.0 * PAD - 3.0 * GAP) / 4.0, (h - 2.0 * PAD - 2.0 * GAP) / 3.0);
    for (at, round) in [1.6, 0.9, 1.6, 0.9].into_iter().enumerate() {
        let x = x + PAD + at as f32 * (wide + GAP);
        sheet.fill(Plate::new(x, y + PAD, wide, high, 3.2), tile, much);
        sheet.fill(Plate::new(x + wide / 2.0 - 1.6, y + PAD + high / 2.0 - 1.6, 3.2, 3.2, round), on, 0.86);
    }
    let half = (w - 2.0 * PAD - GAP) / 2.0;
    for (row, words) in [[0.46, 0.36], [0.34, 0.5]].into_iter().enumerate() {
        for (column, long) in words.into_iter().enumerate() {
            let x = x + PAD + column as f32 * (half + GAP);
            let y = y + PAD + (row + 1) as f32 * (high + GAP);
            sheet.fill(Plate::new(x, y, half, high, 3.4), tile, much);
            let (dot, much) = if (row, column) == (0, 0) { (lean, 1.0) } else { (on, 0.5) };
            sheet.fill(Plate::disc(x + 5.2, y + high / 2.0, 1.9), dot, much);
            sheet.fill(Plate::new(x + 9.4, y + high / 2.0 - 0.8, half * long, 1.6, 0.8), on, 0.78);
        }
    }
    if glass {
        // Its rim catches the light at two corners.
        let high = if night { 0.62 } else { 0.95 };
        let white = [255.0; 3];
        let stops = [(0.0, white, high), (0.36, white, high * 0.26), (0.66, white, high * 0.2), (1.0, white, high * 0.8)];
        let rim = Ramp::new((x, y), (x + w * 0.8, y + h), stops);
        sheet.line(at.inset(0.45), 0.9, |x, y| rim.at(x, y));
    } else {
        let (edge, much) = if night { shape::SOLID_EDGE_BY_NIGHT } else { shape::SOLID_EDGE_BY_DAY };
        let edge = ink(edge);
        sheet.line(at.inset(0.3), 0.6, |_, _| (edge, much));
    }
}

/// A pane of glass `at` a place over what is frosted behind it, which its
/// rim draws together. `slid` is how far the background has shifted.
fn pane(sheet: &mut Sheet, at: Plate, behind: &Ground, slid: (f32, f32), tint: Ink, much: f32) {
    const RIM: f32 = 5.5;
    const BENDS: f32 = 15.0;
    let round = at.round[0];
    let (half_w, half_h) = (at.w / 2.0, at.h / 2.0);
    let middle = (at.x + half_w, at.y + half_h);
    sheet.fill_with(at, |x, y| {
        let (px, py) = (x - middle.0, y - middle.1);
        let (ax, ay) = (px.abs() - half_w + round, py.abs() - half_h + round);
        let inside = -at.away(x, y);
        let (mut from_x, mut from_y) = (x, y);
        if inside < RIM {
            let bend = (1.0 - inside.max(0.0) / RIM).powf(1.5) * BENDS;
            let (nx, ny) = if ax > 0.0 && ay > 0.0 {
                let far = (ax * ax + ay * ay).sqrt().max(f32::EPSILON);
                (ax / far, ay / far)
            } else if ax > ay {
                (1.0, 0.0)
            } else {
                (0.0, 1.0)
            };
            from_x -= px.signum() * nx * bend;
            from_y -= py.signum() * ny * bend;
        }
        (mixed(behind.at(from_x + slid.0, from_y + slid.1), tint, much), 1.0)
    });
}

/// What one picture shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// A whole window, by day.
    Light,
    Dark,
    /// Both, cut on a slant.
    Auto,
    /// A corner of a window with its tabs in the sidebar, or along the top.
    Sidebar,
    Top,
    /// A panel in either material.
    Classic,
    Glass,
    /// The background alone, for something else to stand on.
    Bare,
}

impl Shows {
    /// Whether it shows a time of day of its own, whichever it is.
    pub fn keeps_its_time(self) -> bool {
        matches!(self, Self::Light | Self::Dark | Self::Auto)
    }

    /// `looks` without what it doesn't show, so that it isn't painted again
    /// for that.
    pub fn of(self, looks: &Looks) -> Looks {
        let side = if self.keeps_its_time() { looks.side } else { 0.0 };
        let tint = if self == Self::Glass { looks.tint } else { 0.0 };
        Looks { side, tint, ..looks.clone() }
    }
}

/// How a picture leans with the pointer: where that is, from -1 to 1 each
/// way, and how far it has been lifted.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    pub up: f32,
}

impl Pose {
    /// How far something small that stands on the background shifts, in
    /// points.
    pub fn stands(self) -> (f32, f32) {
        self.near(shape::CORNER_SHIFTS)
    }

    /// How far the background shifts under what stands before it.
    fn far(self) -> (f32, f32) {
        (-shape::FAR.0 * self.x, -shape::FAR.1 * self.y)
    }

    fn near(self, by: (f32, f32)) -> (f32, f32) {
        (by.0 * self.x, by.1 * self.y - 1.5 * self.up)
    }
}

#[derive(Debug)]
struct Kept<K, V> {
    made: Vec<(K, Rc<V>)>,
}

impl<K, V> Default for Kept<K, V> {
    fn default() -> Self {
        Self { made: Vec::new() }
    }
}

impl<K: PartialEq, V> Kept<K, V> {
    /// What was made for `key`, or is made now. The oldest of `most` goes.
    fn of(&mut self, key: K, most: usize, make: impl FnOnce() -> V) -> Rc<V> {
        if let Some(at) = self.made.iter().position(|(made, _)| *made == key) {
            let held = self.made.remove(at);
            let value = held.1.clone();
            self.made.push(held);
            return value;
        }
        if self.made.len() >= most {
            self.made.remove(0);
        }
        let value = Rc::new(make());
        self.made.push((key, value.clone()));
        value
    }
}

type Size = [u32; 3];
type GroundKey = (Size, [u32; 4], bool);

/// Paints the pictures, and keeps what they are put together from.
#[derive(Debug, Default)]
pub struct Painter {
    grounds: Kept<GroundKey, Ground>,
    frosts: Kept<GroundKey, Ground>,
    /// The small windows and what stands on the panels.
    sprites: Kept<(Size, bool, Sprite, Vec<u32>), Sheet>,
}

/// What stands on a background.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sprite {
    Window,
    Corner(bool),
    Panel(bool),
}

impl Painter {
    /// `shows` at `size` points, `scale` pixels to each, by `night` where it
    /// doesn't show its own time of day: blue first, as the platform draws
    /// it, and how many pixels across and down.
    pub fn paint(
        &mut self,
        shows: Shows,
        size: (f32, f32),
        scale: f32,
        night: bool,
        pose: Pose,
        looks: &Looks,
    ) -> (Vec<u8>, (u32, u32)) {
        let sheet = match shows {
            Shows::Light => self.whole(size, scale, false, pose, looks),
            Shows::Dark => self.whole(size, scale, true, pose, looks),
            Shows::Auto => {
                let mut day = self.whole(size, scale, false, pose, looks);
                let night = self.whole(size, scale, true, pose, looks);
                let (top, foot) = (size.0 * shape::SLANT.0, size.0 * shape::SLANT.1);
                let long = (size.1 * size.1 + (top - foot) * (top - foot)).sqrt();
                for (at, (pixel, dark)) in day.pixels.iter_mut().zip(&night.pixels).enumerate() {
                    let (x, y) = ((at % day.wide) as f32 + 0.5, (at / day.wide) as f32 + 0.5);
                    let past = ((x / scale - top) * size.1 + y / scale * (top - foot)) / long;
                    let much = (0.5 + past * scale).clamp(0.0, 1.0);
                    *pixel = std::array::from_fn(|part| mix(pixel[part], dark[part], much));
                }
                day
            }
            Shows::Sidebar | Shows::Top => {
                let mut sheet = self.ground(size, scale, night, pose, looks);
                let corner = self.sprite(Sprite::Corner(shows == Shows::Sidebar), size, scale, night, looks);
                sheet.lay_over(&corner, pose.near(shape::CORNER_SHIFTS));
                sheet
            }
            Shows::Classic | Shows::Glass => self.panel(shows == Shows::Glass, size, scale, night, pose, looks),
            Shows::Bare => self.ground(size, scale, night, pose, looks),
        };
        (sheet.bgra(), (sheet.wide as u32, sheet.high as u32))
    }

    fn whole(&mut self, size: (f32, f32), scale: f32, night: bool, pose: Pose, looks: &Looks) -> Sheet {
        let mut sheet = self.ground(size, scale, night, pose, looks);
        let window = self.sprite(Sprite::Window, size, scale, night, looks);
        sheet.lay_over(&window, pose.near(shape::WINDOW_SHIFTS));
        sheet
    }

    fn key(size: (f32, f32), scale: f32) -> Size {
        [size.0, size.1, scale].map(f32::to_bits)
    }

    fn folds(&mut self, size: (f32, f32), scale: f32, night: bool, looks: &Looks) -> (GroundKey, Rc<Ground>) {
        let key = (Self::key(size, scale), looks.ground_key(), night);
        let more = 2.0 * shape::OVER;
        let ground = self.grounds.of(key, 8, || folds((size.0 + more, size.1 + more), scale, looks.pair(), night));
        (key, ground)
    }

    /// The background of a picture, as the pointer has shifted it.
    fn ground(&mut self, size: (f32, f32), scale: f32, night: bool, pose: Pose, looks: &Looks) -> Sheet {
        let (_, ground) = self.folds(size, scale, night, looks);
        let mut sheet = Sheet::new((0.0, 0.0), size, scale);
        let (dx, dy) = pose.far();
        for (at, pixel) in sheet.pixels.iter_mut().enumerate() {
            let (x, y) = (((at % sheet.wide) as f32 + 0.5) / scale, ((at / sheet.wide) as f32 + 0.5) / scale);
            let [r, g, b] = ground.at(x + shape::OVER - dx, y + shape::OVER - dy);
            *pixel = [r, g, b, 1.0];
        }
        sheet
    }

    fn sprite(&mut self, sprite: Sprite, size: (f32, f32), scale: f32, night: bool, looks: &Looks) -> Rc<Sheet> {
        let mut worn: Vec<u32> = looks.hues.iter().flat_map(|hue| [hue.x, hue.y]).map(f32::to_bits).collect();
        worn.extend([looks.angle as f32, looks.strength as f32].map(f32::to_bits));
        let accent = looks.accents[usize::from(night)];
        worn.push(u32::from_be_bytes([0, accent.r, accent.g, accent.b]));
        if sprite == Sprite::Window {
            worn.push(looks.side.to_bits());
        }
        let key = (Self::key(size, scale), night, sprite, worn);
        self.sprites.of(key, 12, || {
            let (w, h) = size;
            // A little room round the picture, for what shifts into it.
            let room = shape::OVER;
            let mut sheet = Sheet::new((-room, -room), (w + 2.0 * room, h + 2.0 * room), scale);
            match sprite {
                Sprite::Window => {
                    let wide = (w * 0.68).min(shape::WINDOW_MOST);
                    let high = (h * 0.74).min(wide * 0.67);
                    let at = Plate::new((w - wide) / 2.0, (h - high) * 0.56, wide, high, 0.0);
                    window(&mut sheet, at, wide / 100.0, looks.side, 0.46, &Wears::new(looks, night));
                }
                Sprite::Corner(side) => {
                    let at = Plate::new(w * 0.12, h * 0.17, w * 1.3, h * 1.5, 0.0);
                    let (least, most) = shape::CORNER_UNIT;
                    let unit = (w / 72.0).clamp(least, most);
                    window(&mut sheet, at, unit, f32::from(u8::from(side)), 0.24, &Wears::new(looks, night));
                }
                Sprite::Panel(glass) => {
                    let at = panel_place(size);
                    if !glass {
                        let solid = if night { shape::PANEL.1 } else { shape::PANEL.0 };
                        sheet.shade(Plate { y: at.y + 4.0, ..at }, 5.5, [0.0; 3], if night { 0.46 } else { 0.3 });
                        sheet.fill(at, ink(solid), 1.0);
                    }
                    panel(&mut sheet, at, glass, night, looks.accent(night));
                }
            }
            sheet
        })
    }

    fn panel(&mut self, glass: bool, size: (f32, f32), scale: f32, night: bool, pose: Pose, looks: &Looks) -> Sheet {
        let mut sheet = self.ground(size, scale, night, pose, looks);
        let by = pose.near(shape::PANEL_SHIFTS);
        if glass {
            let (key, ground) = self.folds(size, scale, night, looks);
            let behind = self.frosts.of(key, 4, || frosted(&ground, night));
            let rest = panel_place(size);
            let at = Plate { x: rest.x + by.0, y: rest.y + by.1, ..rest };
            sheet.shade(Plate { y: at.y + 4.0, ..at }, 5.5, [0.0; 3], if night { 0.46 } else { 0.3 });
            let (dx, dy) = pose.far();
            let (lean, much) = (looks.accent(night), looks.tint * if night { 0.5 } else { 0.42 });
            let lean = if night { lean.map(|part| part * 0.62) } else { lean };
            pane(&mut sheet, at, &behind, (shape::OVER - dx, shape::OVER - dy), lean, much);
        }
        let stands = self.sprite(Sprite::Panel(glass), size, scale, night, looks);
        sheet.lay_over(&stands, by);
        sheet
    }
}

/// Where the panel is in a picture this large.
fn panel_place((w, h): (f32, f32)) -> Plate {
    let (wide, high) = ((w * 0.68).min(shape::PANEL_MOST.0), (h * 0.7).min(shape::PANEL_MOST.1));
    Plate::new((w - wide) / 2.0, (h - high) / 2.0, wide, high, shape::PANEL_ROUND)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (f32, f32) = (146.0, 94.0);

    fn looks() -> Looks {
        Looks {
            hues: vec![Hue::of(Rgba::hex(0x3F8FB0)), Hue::of(Rgba::hex(0x4A6FB5))],
            angle: 135.0,
            strength: 0.5,
            accents: [Rgba::hex(0x1F6688), Rgba::hex(0x79BCDD)],
            side: 0.0,
            tint: 0.0,
        }
    }

    fn picture(shows: Shows, night: bool, pose: Pose, looks: &Looks) -> Seen {
        let (pixels, (wide, _)) = Painter::default().paint(shows, SIZE, 2.0, night, pose, looks);
        Seen { pixels, wide: wide as usize }
    }

    struct Seen {
        pixels: Vec<u8>,
        wide: usize,
    }

    impl Seen {
        fn at(&self, x: f32, y: f32) -> [i32; 3] {
            let at = ((y * 2.0) as usize * self.wide + (x * 2.0) as usize) * 4;
            [2, 1, 0].map(|part| i32::from(self.pixels[at + part]))
        }

        fn light(&self, x: f32, y: f32) -> i32 {
            self.at(x, y).iter().sum::<i32>() / 3
        }

        /// How many of its pixels differ from `other`'s by more than a shade.
        fn unlike(&self, other: &Self) -> usize {
            self.pixels
                .chunks(4)
                .zip(other.pixels.chunks(4))
                .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 4))
                .count()
        }
    }

    #[test]
    fn every_picture_is_whole() {
        use Shows::*;
        for shows in [Light, Dark, Auto, Sidebar, Top, Classic, Glass, Bare] {
            for night in [false, true] {
                let (pixels, (wide, high)) = Painter::default().paint(shows, SIZE, 2.0, night, Pose::default(), &looks());
                assert_eq!((wide, high, pixels.len()), (292, 188, 292 * 188 * 4));
                assert!(pixels.chunks(4).all(|pixel| pixel[3] == 255), "{shows:?} has holes");
            }
        }
    }

    #[test]
    fn day_is_light_and_night_is_dark_and_auto_is_both() {
        let [day, night, both] =
            [Shows::Light, Shows::Dark, Shows::Auto].map(|shows| picture(shows, false, Pose::default(), &looks()));
        for (x, y) in [(8.0, 8.0), (138.0, 86.0), (73.0, 70.0)] {
            assert!(day.light(x, y) > night.light(x, y) + 60, "at {x}, {y}");
        }
        assert_eq!(both.at(10.0, 50.0), day.at(10.0, 50.0));
        assert_eq!(both.at(136.0, 50.0), night.at(136.0, 50.0));
    }

    #[test]
    fn the_background_wears_the_spaces_hue() {
        let blue = picture(Shows::Light, false, Pose::default(), &looks()).at(138.0, 88.0);
        assert!(blue[2] > blue[0], "{blue:?}");
        let warm = [Rgba::hex(0xC9713F), Rgba::hex(0xCB7484)].map(Hue::of);
        let red = picture(Shows::Light, false, Pose::default(), &Looks { hues: warm.to_vec(), ..looks() }).at(138.0, 88.0);
        assert!(red[0] > red[2], "{red:?}");
    }

    #[test]
    fn the_windows_follow_where_the_tabs_are() {
        let top = picture(Shows::Dark, true, Pose::default(), &looks());
        let side = picture(Shows::Dark, true, Pose::default(), &Looks { side: 1.0, ..looks() });
        assert!(top.unlike(&side) > 2000);
        // The pictures of the choice itself don't.
        let own = |side| picture(Shows::Sidebar, true, Pose::default(), &Looks { side, ..looks() });
        assert_eq!(own(0.0).unlike(&own(1.0)), 0);
    }

    #[test]
    fn what_lies_behind_shows_through_glass_and_not_through_classic() {
        let middle = |shows, hues: [u32; 2]| {
            let looks = Looks { hues: hues.map(|hue| Hue::of(Rgba::hex(hue))).to_vec(), ..looks() };
            picture(shows, true, Pose::default(), &looks).at(73.0, 30.0)
        };
        let apart = |shows| {
            let (a, b) = (middle(shows, [0x3F8FB0, 0x4A6FB5]), middle(shows, [0xC9713F, 0xCB7484]));
            (0..3).map(|part| (a[part] - b[part]).abs()).sum::<i32>()
        };
        assert!(apart(Shows::Glass) > 20, "{}", apart(Shows::Glass));
        assert_eq!(apart(Shows::Classic), 0);
        // And only glass takes the tint.
        let tinted = |shows| {
            let plain = picture(shows, true, Pose::default(), &looks());
            plain.unlike(&picture(shows, true, Pose::default(), &Looks { tint: 1.0, ..looks() }))
        };
        assert!(tinted(Shows::Glass) > 4000);
        assert_eq!(tinted(Shows::Classic), 0);
    }

    #[test]
    fn what_stands_in_front_shifts_further_than_what_lies_behind() {
        let pose = Pose { x: 1.0, y: 1.0, up: 1.0 };
        let (far, near) = (pose.far(), pose.near(shape::PANEL_SHIFTS));
        assert!(far.0 < 0.0 && near.0 > 0.0, "they part");
        assert!(far.0.abs() <= shape::OVER && near.0 <= shape::OVER, "without showing an edge");
        let (still, leans) =
            (picture(Shows::Classic, true, Pose::default(), &looks()), picture(Shows::Classic, true, pose, &looks()));
        assert!(still.unlike(&leans) > 3000);
    }

    #[test]
    fn a_picture_is_painted_from_what_was_kept() {
        let mut painter = Painter::default();
        let looks = looks();
        let paint = |painter: &mut Painter, pose| painter.paint(Shows::Glass, SIZE, 2.0, true, pose, &looks).0;
        let first = paint(&mut painter, Pose::default());
        let kept = (painter.grounds.made.len(), painter.frosts.made.len(), painter.sprites.made.len());
        paint(&mut painter, Pose { x: 0.4, y: -0.2, up: 1.0 });
        assert_eq!(kept, (painter.grounds.made.len(), painter.frosts.made.len(), painter.sprites.made.len()));
        assert_eq!(first, paint(&mut painter, Pose::default()), "and comes back as it was");
    }
}

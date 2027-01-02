//! A space's colour running out over the window from where it was picked:
//! how far it has come, what it makes of the colours already there, and
//! which of a window's colours come in that way.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use merlin_protocol::vocabulary::AppearanceAccent;
use merlin_theme::blend::Blend;
use merlin_theme::motion::passing::spread as motion;
use merlin_theme::motion::{curve, duration};
use merlin_theme::{Mode, Rgba};

/// One that has set out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    from: (f32, f32),
    window: (f32, f32),
    crest: f32,
    since: Instant,
}

impl Wave {
    /// From a place in a window this large.
    pub fn new(from: (f32, f32), window: (f32, f32), mode: Mode, now: Instant) -> Self {
        let crest = if mode.is_dark() { motion::CREST.0 } else { motion::CREST.1 };
        Self { from, window, crest, since: now }
    }

    /// Its front at `now`: nothing once it has passed every corner.
    pub fn front(&self, now: Instant) -> Option<Front> {
        let t = now.saturating_duration_since(self.since).as_secs_f64() / motion::LENGTH.as_secs_f64();
        let ((x, y), (width, height)) = (self.from, self.window);
        let far = x.max(width - x).hypot(y.max(height - y)) + motion::SOFT;
        let share = motion::CURVE.ease(t.min(1.0)) as f32;
        (t < 1.0).then_some(Front { from: self.from, window: self.window, crest: self.crest, come: share * far, share })
    }
}

/// How far one has come this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Front {
    from: (f32, f32),
    window: (f32, f32),
    crest: f32,
    come: f32,
    share: f32,
}

impl Front {
    /// How much of its colour there is at a place in the window, 0 to 1.
    pub fn at(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x - self.from.0, y - self.from.1);
        let t = ((self.come - (x * x + y * y).sqrt()) / motion::SOFT).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// How much of the front itself there is at a place, 0 to 1.
    pub fn crest(&self, x: f32, y: f32) -> f32 {
        arch(self.at(x, y))
    }

    /// The same for what has one colour all over the window.
    pub fn share(&self) -> f32 {
        self.share
    }

    /// The same in the middle of the window.
    pub fn midway(&self) -> f32 {
        self.at(self.window.0 / 2.0, self.window.1 / 2.0)
    }

    /// Its colour `to` over `from`, each part 0 to 255, at a share of the
    /// window's width and height. The front itself is lighter, by `crest` of
    /// what it is.
    pub(crate) fn over(&self, from: [f32; 3], to: [f32; 3], (u, v): (f32, f32), crest: f32) -> [f32; 3] {
        let t = self.at(u * self.window.0, v * self.window.1);
        if t <= 0.0 {
            return from;
        }
        if t >= 1.0 {
            return to;
        }
        let lighter = arch(t) * self.crest * crest;
        std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t + lighter)
    }

    /// How large the picture of a part this large of the window is meanwhile.
    pub(crate) fn pixels(&self, part: (f32, f32)) -> (usize, usize) {
        let of = |share: f32, whole: f32, least: usize| ((share * whole / motion::PIXEL).ceil() as usize + 1).clamp(least, 256);
        (of(part.0, self.window.0, 24), of(part.1, self.window.1, 15))
    }
}

/// From nothing up to 1 half way, and back.
fn arch(t: f32) -> f32 {
    4.0 * t * (1.0 - t)
}

/// Something a window wears of its space.
pub trait Wear: Clone + PartialEq {
    /// Whether it can run out over another: only colours over colours.
    fn spreads(&self) -> bool {
        true
    }
}

impl Wear for AppearanceAccent {}

/// How one comes in over another.
#[derive(Clone, Copy, Debug)]
enum Way {
    Melts(Instant),
    Spreads(Wave),
}

impl Way {
    /// How far it has come at `now`: nothing once it is all there.
    fn at(&self, now: Instant) -> Option<Comes> {
        match self {
            Self::Melts(since) => {
                let t = now.saturating_duration_since(*since).as_secs_f64() / duration::SPACE_COLOR.as_secs_f64();
                (t < 1.0).then(|| Comes::Melting(curve::MOVE.ease(t) as f32))
            }
            Self::Spreads(wave) => wave.front(now).map(Comes::Spreading),
        }
    }
}

/// How far one has come over another this frame: everywhere alike, or by a
/// front.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Comes {
    Melting(f32),
    Spreading(Front),
}

impl Comes {
    /// At a place in the window, 0 to 1.
    pub fn at(&self, x: f32, y: f32) -> f32 {
        match self {
            Self::Melting(t) => *t,
            Self::Spreading(front) => front.at(x, y),
        }
    }

    /// How much of a front there is at a place, 0 to 1.
    pub fn crest(&self, x: f32, y: f32) -> f32 {
        match self {
            Self::Melting(_) => 0.0,
            Self::Spreading(front) => front.crest(x, y),
        }
    }

    /// In the middle of the window.
    pub fn midway(&self) -> f32 {
        match self {
            Self::Melting(t) => *t,
            Self::Spreading(front) => front.midway(),
        }
    }

    /// For what is alike all over the window.
    pub fn share(&self) -> f32 {
        match self {
            Self::Melting(t) => *t,
            Self::Spreading(front) => front.share(),
        }
    }
}

/// What a window wears this frame: what is still there, then what comes in
/// over it. The last is what it ends up in.
#[derive(Clone, Debug, PartialEq)]
pub struct Worn<T> {
    pub under: T,
    pub over: Vec<(T, Comes)>,
}

impl<T> Worn<T> {
    pub fn still(&self) -> bool {
        self.over.is_empty()
    }

    /// Whether a front is passing over the window.
    pub fn spreading(&self) -> bool {
        self.over.iter().any(|(_, comes)| matches!(comes, Comes::Spreading(_)))
    }

    pub fn last(&self) -> &T {
        self.over.last().map_or(&self.under, |(last, _)| last)
    }

    pub fn map<U>(&self, of: impl Fn(&T) -> U) -> Worn<U> {
        Worn { under: of(&self.under), over: self.over.iter().map(|(next, comes)| (of(next), *comes)).collect() }
    }

    /// Them as one, each laid over what is under it.
    pub fn as_one<U>(&self, of: impl Fn(&T) -> U, lay: impl Fn(U, U, &Comes) -> U) -> U {
        self.over.iter().fold(of(&self.under), |under, (next, comes)| lay(under, of(next), comes))
    }
}

/// What a window wears, kept from one frame to the next.
#[derive(Debug)]
pub struct Wardrobe<T> {
    space: Option<String>,
    /// None until the first is shown, which is simply there.
    under: Option<T>,
    over: Vec<(T, Way)>,
}

impl<T> Default for Wardrobe<T> {
    fn default() -> Self {
        Self { space: None, under: None, over: Vec::new() }
    }
}

impl<T: Wear> Wardrobe<T> {
    /// `next` as worn at `now` in `space`. Another runs out over the last by
    /// `wave`, and without one melts in.
    pub fn wear(&mut self, space: Option<&str>, next: T, wave: Option<Wave>, reduce: bool, now: Instant) -> Worn<T> {
        let moved = self.space.as_deref() != space;
        if moved {
            self.space = space.map(str::to_owned);
        }
        // What is all there hides what was under it.
        if let Some(there) = self.over.iter().rposition(|(_, way)| way.at(now).is_none()) {
            self.under = self.over.drain(..=there).next_back().map(|(last, _)| last);
        }
        let last = self.over.last().map(|(last, _)| last).or(self.under.as_ref());
        let wave = wave.filter(|_| next.spreads() && last.is_some_and(Wear::spreads));
        if reduce || last.is_none() {
            self.over.clear();
            self.under = Some(next.clone());
        } else if last != Some(&next) {
            match self.over.last_mut() {
                // A colour being dragged about: the one already on its way
                // goes on, to wherever the colour is now.
                Some((last, way)) if !moved && wave.is_none() && (next.spreads() || matches!(way, Way::Melts(_))) => {
                    *last = next.clone();
                }
                _ => {
                    if self.over.len() == motion::MOST {
                        self.under = Some(self.over.remove(0).0);
                    }
                    self.over.push((next.clone(), wave.map_or(Way::Melts(now), Way::Spreads)));
                }
            }
        }
        let under = self.under.clone().unwrap_or(next);
        Worn { under, over: self.over.iter().filter_map(|(over, way)| Some((over.clone(), way.at(now)?))).collect() }
    }
}

/// The window's colours, and any running out over them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    base: Blend,
    over: [Option<(Blend, Front)>; motion::MOST],
}

impl From<Blend> for Spread {
    fn from(base: Blend) -> Self {
        Self { base, over: [None; motion::MOST] }
    }
}

impl Spread {
    /// With `blend` running out over them.
    pub fn with(mut self, blend: Blend, front: Front) -> Self {
        let place = self.over.iter().position(Option::is_none).unwrap_or_else(|| {
            // One too many: the first is all there.
            self.base = self.over[0].map_or(self.base, |(blend, _)| blend);
            self.over.rotate_left(1);
            motion::MOST - 1
        });
        self.over[place] = Some((blend, front));
        self
    }

    /// On its way to one blend everywhere, 0 to 1.
    pub fn towards(self, to: &Blend, t: f32) -> Self {
        let on = |(blend, front): (Blend, Front)| (blend.towards(to, t), front);
        Self { base: self.base.towards(to, t), over: self.over.map(|over| over.map(on)) }
    }

    /// With `next` coming in over it.
    pub fn under(self, next: &Self, comes: &Comes) -> Self {
        match comes {
            Comes::Melting(t) => self.towards(next.last(), *t),
            Comes::Spreading(front) => self.with(*next.last(), *front),
        }
    }

    /// The colours it ends up as.
    pub fn last(&self) -> &Blend {
        self.over.iter().flatten().last().map_or(&self.base, |(blend, _)| blend)
    }

    /// The only colours there are, when none runs out over them.
    pub fn still(&self) -> Option<&Blend> {
        self.over[0].is_none().then_some(&self.base)
    }

    /// The front of the one that set out last.
    pub fn front(&self) -> Option<&Front> {
        self.over.iter().flatten().last().map(|(_, front)| front)
    }

    /// The colour at a place in the window, from its top left, 0 to 1.
    pub fn at(&self, x: f32, y: f32) -> Rgba {
        let parts = |colour: Rgba| [colour.r, colour.g, colour.b].map(f32::from);
        let mut colour = parts(self.base.at(x, y));
        for (blend, front) in self.over.iter().flatten() {
            colour = front.over(colour, parts(blend.at(x, y)), (x, y), 1.0);
        }
        let [r, g, b] = colour.map(|part| part.round() as u8);
        Rgba { r, g, b, ..Rgba::BLACK }
    }

    pub(crate) fn layers(&self) -> Layers {
        Layers(
            std::iter::once((grid(&self.base), None))
                .chain(self.over.iter().flatten().map(|(blend, front)| (grid(blend), Some(*front))))
                .collect(),
        )
    }
}

/// A blend's colours are worked out this finely, once, and drawn between.
pub(crate) const COARSE: (usize, usize) = (49, 31);
pub(crate) type Grid = Vec<[f32; 3]>;

fn grid(blend: &Blend) -> Rc<Grid> {
    thread_local! {
        static KEPT: RefCell<Vec<(Blend, Rc<Grid>)>> = const { RefCell::new(Vec::new()) };
    }
    KEPT.with_borrow_mut(|kept| {
        if let Some((_, grid)) = kept.iter().find(|(of, _)| of == blend) {
            return grid.clone();
        }
        let grid: Rc<Grid> = Rc::new(blend.fine_picture(COARSE.0, COARSE.1).collect());
        if kept.len() > motion::MOST {
            kept.remove(0);
        }
        kept.push((*blend, grid.clone()));
        grid
    })
}

/// A spread's colours ready to be mixed: what is there, then what runs out
/// over it.
pub(crate) struct Layers(pub Vec<(Rc<Grid>, Option<Front>)>);

impl Layers {
    /// The same for what has one colour all over.
    pub fn plain(worn: &Worn<Rgba>) -> Self {
        let grid = |colour: Rgba| Rc::new(vec![[colour.r, colour.g, colour.b].map(f32::from); COARSE.0 * COARSE.1]);
        let (mut under, mut over) = (worn.under, Vec::new());
        for (next, comes) in &worn.over {
            match comes {
                Comes::Melting(t) => {
                    under = under.towards(*next, *t);
                    over.iter_mut().for_each(|(colour, _): &mut (Rgba, Front)| *colour = colour.towards(*next, *t));
                }
                Comes::Spreading(front) => over.push((*next, *front)),
            }
        }
        let over = over.into_iter().map(|(colour, front)| (grid(colour), Some(front)));
        Self(std::iter::once((grid(under), None)).chain(over).collect())
    }

    /// Each part, 0 to 255, at a share of the window's width and height.
    pub fn at(&self, u: f32, v: f32) -> [f32; 3] {
        let place = |share: f32, of: usize| {
            let at = share.clamp(0.0, 1.0) * (of - 1) as f32;
            let low = (at as usize).min(of - 2);
            (low, at - low as f32)
        };
        let ((column, across), (row, down)) = (place(u, COARSE.0), place(v, COARSE.1));
        let mut colour = [0.0; 3];
        for (grid, front) in &self.0 {
            let line = |row: usize| between(grid[row * COARSE.0 + column], grid[row * COARSE.0 + column + 1], across);
            let here = between(line(row), line(row + 1), down);
            colour = front.map_or(here, |front| front.over(colour, here, (u, v), 1.0));
        }
        colour
    }
}

pub(crate) fn between(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use merlin_theme::blend::Hue;

    use super::*;

    const WINDOW: (f32, f32) = (1200.0, 800.0);

    fn blend(degrees: f32) -> Blend {
        Blend::new(&[Hue::at(degrees, 0.8)], 120.0, 0.7, Mode::Dark)
    }

    #[test]
    fn it_runs_out_from_where_it_was_picked_and_reaches_every_corner() {
        let now = Instant::now();
        let wave = Wave::new((40.0, 700.0), WINDOW, Mode::Dark, now);
        let at = |ms: u64| wave.front(now + Duration::from_millis(ms));
        assert!(at(0).is_some_and(|front| front.at(40.0, 700.0) == 0.0), "nothing at first");
        let early = at(200).unwrap();
        assert!(early.at(40.0, 700.0) > early.at(600.0, 400.0) && early.at(1200.0, 0.0) == 0.0);
        let mut last = [0.0; 2];
        for ms in (0..760).step_by(8) {
            let front = at(ms).unwrap();
            let now = [front.at(40.0, 700.0), front.at(1200.0, 0.0)];
            assert!(now[0] >= last[0] && now[1] >= last[1], "it never goes back");
            last = now;
        }
        assert!(last[0] == 1.0 && last[1] > 0.99, "{last:?}");
        assert_eq!(at(760), None);
    }

    impl Wear for &str {
        fn spreads(&self) -> bool {
            *self != "a site"
        }
    }

    fn lies(worn: &Worn<&'static str>) -> Vec<&'static str> {
        std::iter::once(worn.under).chain(worn.over.iter().map(|(over, _)| *over)).collect()
    }

    #[test]
    fn a_colour_melts_in_and_one_being_dragged_about_keeps_up() {
        let (mut wears, start) = (Wardrobe::default(), Instant::now());
        let mut at = |space, next, ms| wears.wear(Some(space), next, None, false, start + Duration::from_millis(ms));
        assert!(at("home", "red", 0).still(), "the first is simply there");
        let worn = at("work", "blue", 20);
        assert_eq!((lies(&worn), worn.over[0].1), (vec!["red", "blue"], Comes::Melting(0.0)));
        let half = at("work", "blue", 145).over[0].1.share();
        assert!(half > 0.2 && half < 0.9);
        let dragged = at("work", "navy", 145);
        assert_eq!((lies(&dragged), dragged.over[0].1.share()), (vec!["red", "navy"], half), "the same melt goes on, to there");
        // Another space's before that one was all in lies over both of them.
        assert_eq!(lies(&at("read", "green", 150)), ["red", "navy", "green"]);
        let worn = at("read", "green", 271);
        assert_eq!(lies(&worn), ["navy", "green"], "what is all there hides what was under it");
        assert_eq!(at("read", "green", 401), Worn { under: "green", over: Vec::new() });
        assert!(wears.wear(Some("home"), "red", None, true, start).still(), "with Reduce Motion it changes at once");
    }

    #[test]
    fn a_picked_colour_runs_out_and_a_sites_own_melts_in_over_it() {
        let (mut wears, start) = (Wardrobe::default(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        let wave = |ms| Some(Wave::new((0.0, 0.0), WINDOW, Mode::Dark, at(ms)));
        let spreads =
            |worn: &Worn<&str>| worn.over.iter().map(|(_, comes)| matches!(comes, Comes::Spreading(_))).collect::<Vec<_>>();
        wears.wear(None, "red", None, false, at(0));
        wears.wear(None, "blue", wave(10), false, at(10));
        // Picked one after another, each runs out over the last.
        let worn = wears.wear(None, "green", wave(200), false, at(200));
        assert_eq!((lies(&worn), spreads(&worn)), (vec!["red", "blue", "green"], vec![true, true]));
        assert_eq!(lies(&wears.wear(None, "lime", None, false, at(300))), ["red", "blue", "lime"]);
        let worn = wears.wear(None, "a site", wave(400), false, at(400));
        assert_eq!((lies(&worn), spreads(&worn)), (vec!["red", "blue", "lime", "a site"], vec![true, true, false]));
        assert_eq!(wears.wear(None, "a site", None, false, at(651)), Worn { under: "a site", over: Vec::new() });
        let mut full = Wardrobe::default();
        for (i, next) in ["a", "b", "c", "d", "e"].into_iter().enumerate() {
            full.wear(None, next, wave(i as u64), false, at(i as u64));
        }
        assert_eq!(lies(&full.wear(None, "e", None, false, at(5))), ["b", "c", "d", "e"], "so many at once");
    }

    #[test]
    fn colours_run_out_one_over_another() {
        let now = Instant::now();
        let front =
            |from: (f32, f32), ms: u64| Wave::new(from, WINDOW, Mode::Dark, now).front(now + Duration::from_millis(ms)).unwrap();
        let (blue, red, green) = (blend(250.0), blend(20.0), blend(140.0));
        let still = Spread::from(blue);
        assert!(still.still() == Some(&blue) && *still.last() == blue);
        let one = still.with(red, front((0.0, 0.0), 400));
        assert!(one.still().is_none() && *one.last() == red);
        assert_eq!((one.at(0.0, 0.0), one.at(1.0, 1.0)), (red.at(0.0, 0.0), blue.at(1.0, 1.0)));
        let two = one.with(green, front((0.0, 0.0), 180));
        assert_eq!((two.at(0.0, 0.0), two.at(1.0, 1.0)), (green.at(0.0, 0.0), blue.at(1.0, 1.0)));
        // A grid in between is the same to the eye as the blend itself.
        for (u, v) in [(0.0, 0.0), (0.13, 0.4), (0.5, 0.5), (0.77, 0.21), (1.0, 1.0)] {
            let (exact, drawn) = (two.at(u, v), two.layers().at(u, v));
            for (part, drawn) in [exact.r, exact.g, exact.b].into_iter().zip(drawn) {
                assert!((f32::from(part) - drawn).abs() < 1.5, "{u} {v}: {exact:?} {drawn:?}");
            }
        }
        // Too many at once: the first is taken as all there.
        let many = two.with(red, front((600.0, 0.0), 90)).with(blue, front((0.0, 0.0), 10));
        assert!(*many.last() == blue && many.base == red);
    }
}

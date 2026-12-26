//! Hidden tabs at the window's edge: where the pointer brings them out and
//! holds them, and where they and the page's card are on the way. They come
//! out as part of the window: the card gives up its room to them, and the
//! page inside it neither moves nor resizes until they are kept open.
//! Hidden or shown they lie still, and the card slides over them or off them.

/// The window's edge the tabs are hidden at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Top,
}

/// How far past the window's edge a pointer still counts as on it: a quick
/// hand overshoots.
pub const OVERSHOOT: f64 = 24.0;
/// How far past the tabs, over the page, it can stray before they leave.
pub const SLACK: f64 = 40.0;
/// Tabs along the top fade over this much of the card's way at its end.
const STRIP_FADE: f64 = 6.0;
/// How far the selected one sinks into the toolbar that covers it.
const STRIP_SINK: f64 = 3.0;

impl Edge {
    /// How far in from this edge a point is, and how far along it, with the
    /// edge's length.
    fn measure(self, (x, y): (f64, f64), (width, height): (f64, f64)) -> (f64, f64, f64) {
        match self {
            Self::Left => (x, y, height),
            Self::Top => (y, x, width),
        }
    }
}

/// The pointer left the window at `pointer`, just past the edge: that
/// brings the tabs out as resting on the edge does.
pub fn brings_out(edge: Edge, pointer: (f64, f64), window: (f64, f64)) -> bool {
    let (depth, along, length) = edge.measure(pointer, window);
    (-OVERSHOOT..=0.0).contains(&depth) && (0.0..=length).contains(&along)
}

/// Whether the pointer is on the edge, `band` deep into the window or a
/// little past it.
pub fn on_edge(edge: Edge, pointer: (f64, f64), window: (f64, f64), band: f64) -> bool {
    let (depth, along, length) = edge.measure(pointer, window);
    (-OVERSHOOT..=band).contains(&depth) && (0.0..=length).contains(&along)
}

/// Whether the pointer is on tabs `size` deep, or near enough to them that
/// they stay.
pub fn holds(edge: Edge, pointer: (f64, f64), window: (f64, f64), size: f64) -> bool {
    let (depth, along, length) = edge.measure(pointer, window);
    (-OVERSHOOT..=size + SLACK).contains(&depth) && (-OVERSHOOT..=length + OVERSHOOT).contains(&along)
}

/// Where the tabs and the page's card are along the edge's axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EdgePlace {
    /// How far the tabs are from their place: 0 at rest, `-size` out of sight.
    pub tabs: f64,
    /// Where the card's own near side is. Its content is laid out from here.
    pub card: f64,
    /// Where the card shows from: past `card` while the tabs are over it.
    pub shows: f64,
    /// How strongly the tabs shade the card, 0 to 1.
    pub shade: f64,
}

impl EdgePlace {
    /// How much of the card the tabs have taken.
    pub fn taken(&self) -> f64 {
        self.shows - self.card
    }

    /// With the card on a whole point: a row of tabs is too thin to see
    /// half of one go by.
    pub fn whole(self) -> Self {
        let card = self.card.round();
        Self { card, shows: self.shows.max(card), ..self }
    }
}

/// How tabs along the top look with the card's top at `card`, on its way
/// between `rest` and `size`: how strongly they show, and how far the
/// selected one has sunk.
pub fn covered_strip(size: f64, rest: f64, card: f64) -> (f64, f64) {
    let risen = ((size - card) / (size - rest).max(1.0)).clamp(0.0, 1.0);
    let sink = STRIP_SINK * (1.0 - (1.0 - risen).powi(2));
    (((card - rest) / STRIP_FADE).clamp(0.0, 1.0), sink)
}

/// Tabs `size` deep, `docked` of the way to being kept in the window and
/// `out` of the way out of the edge, beside a card that rests at `rest`
/// with the tabs hidden.
///
/// At the `edge` they slide, the card uncovered as they come. Kept, they
/// stay still and the card moves over to them; hidden from there, the card
/// moves back over them.
pub fn place(size: f64, rest: f64, docked: f64, out: f64, edge: bool) -> EdgePlace {
    let card = rest + (size - rest) * docked;
    let tabs = if edge { -size * (1.0 - out) } else { 0.0 };
    let shows = if edge { card.max(size + tabs) } else { card };
    EdgePlace { tabs, card, shows, shade: (out * 3.0).min(1.0) * (1.0 - docked) }
}

/// The same for a sidebar that folds to a column of icons `rail` wide
/// rather than hiding: it never leaves, and `out` is how far its names have
/// come out over the card. It is as wide as `shows`.
pub fn fold(size: f64, rail: f64, docked: f64, out: f64) -> EdgePlace {
    let card = rail + (size - rail) * docked;
    let shows = card.max(rail + (size - rail) * out);
    EdgePlace { tabs: 0.0, card, shows, shade: (out * 3.0).min(1.0) * (1.0 - docked) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folded_sidebar_keeps_its_icons_and_opens_over_the_card() {
        let at = |docked, out| fold(200.0, 72.0, docked, out);
        assert_eq!(at(1.0, 0.0), EdgePlace { tabs: 0.0, card: 200.0, shows: 200.0, shade: 0.0 });
        assert_eq!(at(0.0, 0.0), EdgePlace { tabs: 0.0, card: 72.0, shows: 72.0, shade: 0.0 });
        // Its names out, the card gives up the room and stays where it is.
        assert_eq!(at(0.0, 1.0), EdgePlace { tabs: 0.0, card: 72.0, shows: 200.0, shade: 1.0 });
        assert_eq!(at(0.0, 1.0).taken(), 128.0);
        // Kept open from there it stays as wide while the card moves over.
        assert!((0..=10).all(|step| at(f64::from(step) / 10.0, 1.0).shows == 200.0));
        assert!((0..=10).all(|step| at(f64::from(step) / 10.0, 0.0).taken() == 0.0));
    }

    const WINDOW: (f64, f64) = (1100.0, 700.0);

    #[test]
    fn a_pointer_a_little_past_the_edge_brings_the_tabs_out() {
        assert!(brings_out(Edge::Left, (-1.0, 300.0), WINDOW));
        assert!(brings_out(Edge::Left, (-24.0, 300.0), WINDOW));
        assert!(!brings_out(Edge::Left, (-25.0, 300.0), WINDOW));
        // Out of another side of the window, or past a corner.
        assert!(!brings_out(Edge::Left, (400.0, -3.0), WINDOW));
        assert!(!brings_out(Edge::Left, (-3.0, -3.0), WINDOW));
        assert!(brings_out(Edge::Top, (400.0, -3.0), WINDOW));
        assert!(!brings_out(Edge::Top, (-3.0, 300.0), WINDOW));
    }

    #[test]
    fn the_tabs_stay_while_the_pointer_is_near_them() {
        for near in [(120.0, 300.0), (-24.0, 300.0), (290.0, 10.0), (100.0, 720.0)] {
            assert!(holds(Edge::Left, near, WINDOW, 250.0), "{near:?}");
        }
        for away in [(-25.0, 300.0), (291.0, 300.0), (100.0, 725.0), (-100_000.0, -100_000.0)] {
            assert!(!holds(Edge::Left, away, WINDOW, 250.0), "{away:?}");
        }
        assert!(holds(Edge::Top, (900.0, 82.0), WINDOW, 42.0));
        assert!(!holds(Edge::Top, (900.0, 83.0), WINDOW, 42.0));
    }

    #[test]
    fn out_of_the_edge_the_tabs_uncover_themselves_and_the_card_stays() {
        assert_eq!(place(250.0, 8.0, 0.0, 0.0, false), EdgePlace { tabs: 0.0, card: 8.0, shows: 8.0, shade: 0.0 });
        // The first few points come out beside the card, in the frame.
        assert_eq!(place(250.0, 8.0, 0.0, 0.02, true).shows, 8.0);
        let half = place(250.0, 8.0, 0.0, 0.5, true);
        assert_eq!((half.tabs, half.card, half.shows), (-125.0, 8.0, 125.0));
        let out = place(250.0, 8.0, 0.0, 1.0, true);
        assert_eq!((out.tabs, out.card, out.shows, out.shade), (0.0, 8.0, 250.0, 1.0));
        assert_eq!(out.taken(), 242.0);
    }

    #[test]
    fn kept_open_only_the_card_moves() {
        for step in 0..=10 {
            let kept = place(250.0, 8.0, f64::from(step) / 10.0, 1.0, true);
            assert_eq!((kept.tabs, kept.shows), (0.0, 250.0));
        }
        let docked = place(250.0, 8.0, 1.0, 1.0, true);
        assert_eq!((docked.card, docked.taken(), docked.shade), (250.0, 0.0, 0.0));
        // At rest it is all the same whether they came out of the edge.
        assert_eq!(docked, place(250.0, 8.0, 1.0, 0.0, false));
    }

    #[test]
    fn hidden_the_card_moves_back_over_still_tabs() {
        let mut last = f64::INFINITY;
        for step in (0..=10).rev() {
            let hiding = place(250.0, 8.0, f64::from(step) / 10.0, 0.0, false);
            assert_eq!((hiding.tabs, hiding.taken(), hiding.shade), (0.0, 0.0, 0.0));
            assert!(hiding.card < last);
            last = hiding.card;
        }
        assert_eq!(last, 8.0);
    }

    #[test]
    fn back_past_the_edge_the_tabs_are_not_under_the_card() {
        let fled = place(250.0, 8.0, 0.4, 0.0, true);
        assert_eq!((fled.tabs, fled.taken()), (-250.0, 0.0));
    }

    #[test]
    fn the_strip_sinks_as_it_is_covered_and_fades_at_the_end() {
        assert_eq!(covered_strip(46.0, 8.0, 46.0), (1.0, 0.0));
        assert_eq!(covered_strip(46.0, 8.0, 27.0), (1.0, 2.25));
        assert_eq!(covered_strip(46.0, 8.0, 11.0).0, 0.5);
        assert_eq!(covered_strip(46.0, 8.0, 8.0), (0.0, 3.0));
        let half = place(46.0, 8.0, 0.33, 0.0, false).whole();
        assert_eq!((half.card, half.taken()), (21.0, 0.0));
    }

    #[test]
    fn a_pointer_left_on_the_edge_is_on_it_a_little_past_it_too() {
        for on in [(0.0, 300.0), (8.0, 300.0), (-20.0, 300.0)] {
            assert!(on_edge(Edge::Left, on, WINDOW, 8.0), "{on:?}");
        }
        for off in [(9.0, 300.0), (-30.0, 300.0), (2.0, -4.0), (400.0, 2.0)] {
            assert!(!on_edge(Edge::Left, off, WINDOW, 8.0), "{off:?}");
        }
    }
}

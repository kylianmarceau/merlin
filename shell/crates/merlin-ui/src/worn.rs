//! What a new tab wears: the Space's colours, and which tabs have only just
//! opened.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::scenery::Looks;
use crate::shell_wash::hues;
use crate::spread::{Comes, Spread, Wear, Worn};
use merlin_state::space_colour;
use merlin_state::workspace_theme::WorkspaceTheme;
use merlin_theme::blend::{self, Blend, Hue, ramp};
use merlin_theme::space_tint::SpaceTint;
use merlin_theme::tokens::new_tab::plainest;
use merlin_theme::{Mode, Rgba, Theme, palette};

/// The colour of the Space `theme` was scoped to, or the one beside Merlin's
/// accent. Private windows' pages are grey, as Ardia's are.
pub fn tint(theme: &Theme, private: bool) -> SpaceTint {
    if private { SpaceTint::GREY } else { lead(theme).map_or(SpaceTint::GREY, SpaceTint::of) }
}

fn lead(theme: &Theme) -> Option<Rgba> {
    theme.glass.workspace_color.or_else(|| Rgba::parse(space_colour::beside(theme.accent).hex))
}

/// The colours of `space`, which way they run and how strong they are, or
/// without one the colour beside Merlin's accent.
fn stops(theme: &Theme, space: Option<&WorkspaceTheme>, private: bool) -> (Vec<Hue>, f64, f64) {
    let own = space.filter(|_| !private);
    let stops = own.map(hues).unwrap_or_else(|| lead(theme).filter(|_| !private).map(Hue::of).into_iter().collect());
    let (angle, strength) = own.map_or(blend::PLAIN, |space| (space.angle, space.intensity));
    (stops, angle, strength)
}

/// What the pictures of Merlin in Settings wear: `space`'s colours and the
/// accent beside them, the tabs in the `sidebar` or along the top, and how
/// much of the colour glass has, 0 to 1.
pub fn looks(theme: &Theme, space: Option<&WorkspaceTheme>, sidebar: bool, tint: f64) -> Looks {
    let (hues, angle, strength) = stops(theme, space, false);
    let accents = [Mode::Light, Mode::Dark].map(|mode| palette(mode, theme.accent).accent);
    Looks { hues, angle, strength, accents, side: f32::from(u8::from(sidebar)), tint: tint as f32 }
}

/// All a page wears of its Space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dress {
    /// The first colour, for what takes only one.
    pub tint: SpaceTint,
    /// Every colour in order, as the tulip's petals run.
    pub ramp: [Hue; 3],
    /// Them over the window, which the page shows its own part of.
    pub blend: Spread,
}

impl Wear for Dress {}

impl Dress {
    /// `space`'s colours, or without one the colour beside Merlin's accent.
    pub fn of(theme: &Theme, space: Option<&WorkspaceTheme>, private: bool) -> Self {
        let (stops, angle, strength) = stops(theme, space, private);
        Self { tint: tint(theme, private), ramp: ramp(&stops), blend: Blend::new(&stops, angle, strength, theme.mode).into() }
    }

    /// With `next` coming in over it.
    fn under(&self, next: &Self, comes: &Comes) -> Self {
        let t = comes.midway();
        Self {
            tint: self.tint.towards(next.tint, t),
            ramp: std::array::from_fn(|i| self.ramp[i].towards(next.ramp[i], t)),
            blend: self.blend.under(&next.blend, comes),
        }
    }

    /// The page's colour as one, for the toolbar's words to read on.
    pub fn surface(&self, mode: Mode) -> Rgba {
        plainest(self.blend.last(), mode)
    }
}

impl Worn<Dress> {
    /// What it has come to, all in one.
    pub fn dress(&self) -> Dress {
        self.as_one(|dress| *dress, |under, next, comes| under.under(&next, comes))
    }
}

/// Which tabs have been seen, so that only one opened just now arrives.
#[derive(Debug, Default)]
pub struct Arrivals {
    seen: Option<HashSet<String>>,
    last: Option<(String, Instant)>,
}

impl Arrivals {
    /// The tabs a window came with were open before; one alone is new.
    pub fn greet<'a>(&mut self, tabs: impl ExactSizeIterator<Item = &'a str>) {
        if self.seen.is_none() && tabs.len() > 0 {
            let alone = tabs.len() == 1;
            self.seen = Some(tabs.filter(|_| !alone).map(str::to_owned).collect());
        }
    }

    /// How long ago `tab`, the one shown, opened: nothing for one that was
    /// there before.
    pub fn since(&mut self, tab: &str, now: Instant) -> Option<Duration> {
        if self.seen.as_mut().is_some_and(|seen| seen.insert(tab.to_owned())) {
            self.last = Some((tab.to_owned(), now));
        }
        self.last.as_ref().filter(|(last, _)| last == tab).map(|(_, at)| now.saturating_duration_since(*at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spread::Wave;

    #[test]
    fn a_page_comes_from_one_spaces_colours_to_the_nexts() {
        let of = |hex| Dress::of(&Theme::default(), Some(&WorkspaceTheme::new(hex)), false);
        let (blue, red) = (of("#4691C3"), of("#C1575C"));
        let at = |comes| Worn { under: blue, over: vec![(red, comes)] }.dress();
        assert_eq!(at(Comes::Melting(0.0)), blue);
        let half = at(Comes::Melting(0.5));
        assert!(half != blue && half != red && half.blend.still().is_some());
        let (start, window) = (Instant::now(), (1000.0, 600.0));
        let front = Wave::new((0.0, 0.0), window, Mode::Dark, start).front(start + Duration::from_millis(300)).unwrap();
        let spreading = at(Comes::Spreading(front));
        assert_eq!(spreading.blend.at(0.0, 0.0), red.blend.at(0.0, 0.0), "red where it set out");
        assert_eq!(spreading.blend.at(1.0, 1.0), blue.blend.at(1.0, 1.0), "and not yet across the window");
        assert_eq!(spreading.surface(Mode::Dark), red.surface(Mode::Dark), "the toolbar's words go by what it ends up as");
    }

    #[test]
    fn only_a_tab_that_has_just_opened_arrives() {
        let start = Instant::now();
        let mut restored = Arrivals::default();
        restored.greet(["a", "b"].into_iter());
        assert_eq!(restored.since("a", start), None, "it was open already");
        assert_eq!(restored.since("c", start), Some(Duration::ZERO));
        let later = start + Duration::from_secs(1);
        assert_eq!(restored.since("c", later), Some(Duration::from_secs(1)), "and it doesn't open again");
        assert_eq!(restored.since("a", later), None);
        let mut fresh = Arrivals::default();
        fresh.greet(["only"].into_iter());
        assert!(fresh.since("only", start).is_some(), "a new window's");
    }

    #[test]
    fn the_page_goes_by_the_space_then_the_accent_and_private_ones_are_grey() {
        let mut theme = Theme::default();
        let blue = SpaceTint::of(Rgba::parse("#4691C3").unwrap());
        assert_eq!(tint(&theme, false), blue, "Ocean's");
        theme.glass.workspace_color = Rgba::parse("#C1575C");
        assert_eq!(tint(&theme, false), SpaceTint::of(Rgba::parse("#C1575C").unwrap()));
        assert_eq!(tint(&theme, true), SpaceTint::GREY);
        let three = WorkspaceTheme::new("#C1575C").with_added("#4691C3".into()).with_added("#E3AC38".into());
        let dress = Dress::of(&theme, Some(&three), false);
        assert_eq!(dress.ramp[1], Hue::of(Rgba::parse("#4691C3").unwrap()), "every colour of the Space's");
        assert_eq!(Dress::of(&theme, Some(&three), true).ramp, [Hue::GREY; 3]);
        assert_ne!(Dress::of(&theme, None, false).blend, dress.blend);
    }
}

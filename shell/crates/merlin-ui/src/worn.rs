//! What a new tab wears: the Space's colour, melting into the next one's
//! as the tabs' does, and which tabs have only just opened.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::motion::Tween;
use crate::shell_wash::hues;
use merlin_state::space_colour;
use merlin_state::workspace_theme::WorkspaceTheme;
use merlin_theme::blend::{self, Blend, Hue, ramp};
use merlin_theme::motion::{curve, duration};
use merlin_theme::space_tint::SpaceTint;
use merlin_theme::tokens::new_tab::plainest;
use merlin_theme::{Mode, Rgba, Theme};

/// The colour of the Space `theme` was scoped to, or the one beside Merlin's
/// accent. Private windows' pages are grey, as Ardia's are.
pub fn tint(theme: &Theme, private: bool) -> SpaceTint {
    if private { SpaceTint::GREY } else { lead(theme).map_or(SpaceTint::GREY, SpaceTint::of) }
}

fn lead(theme: &Theme) -> Option<Rgba> {
    theme.glass.workspace_color.or_else(|| Rgba::parse(space_colour::beside(theme.accent).hex))
}

/// All a page wears of its Space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dress {
    /// The first colour, for what takes only one.
    pub tint: SpaceTint,
    /// Every colour in order, as the falcon's feathers run.
    pub ramp: [Hue; 3],
    /// Them over the window, which the page shows its own part of.
    pub blend: Blend,
}

impl Dress {
    /// `space`'s colours, or without one the colour beside Merlin's accent.
    pub fn of(theme: &Theme, space: Option<&WorkspaceTheme>, private: bool) -> Self {
        let own = space.filter(|_| !private);
        let stops = own.map(hues).unwrap_or_else(|| lead(theme).filter(|_| !private).map(Hue::of).into_iter().collect());
        let (angle, strength) = own.map_or(blend::PLAIN, |space| (space.angle, space.intensity));
        Self { tint: tint(theme, private), ramp: ramp(&stops), blend: Blend::new(&stops, angle, strength, theme.mode) }
    }

    /// `self` on its way to `other`, 0 to 1.
    pub fn towards(&self, other: &Self, t: f32) -> Self {
        Self {
            tint: self.tint.towards(other.tint, t),
            ramp: std::array::from_fn(|i| self.ramp[i].towards(other.ramp[i], t)),
            blend: self.blend.towards(&other.blend, t),
        }
    }

    /// The page's colour as one, for the toolbar's words to read on.
    pub fn surface(&self, mode: Mode) -> Rgba {
        plainest(&self.blend, mode)
    }
}

/// A colour on its way in: all of it at 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worn {
    pub from: Dress,
    pub to: Dress,
    pub progress: f32,
}

impl Worn {
    /// What it has come to.
    pub fn dress(&self) -> Dress {
        if self.progress >= 1.0 { self.to } else { self.from.towards(&self.to, self.progress) }
    }
}

/// The colour the page wears now and the one before it.
#[derive(Debug)]
struct Wearing {
    space: Option<String>,
    from: Dress,
    to: Dress,
    run: Tween,
}

/// The page's colour, kept from one frame to the next.
#[derive(Debug, Default)]
pub struct Wardrobe(Option<Wearing>);

impl Wardrobe {
    /// `to` as worn at `now`, and whether it is still on its way. The first
    /// colour is simply there.
    pub fn wear(&mut self, space: Option<&str>, to: Dress, reduce: bool, now: Instant) -> (Worn, bool) {
        let worn = self.0.get_or_insert_with(|| Wearing { space: space.map(str::to_owned), from: to, to, run: Tween::at(1.0) });
        worn.run.tick(now);
        let moved = worn.space.as_deref() != space;
        if moved {
            worn.space = space.map(str::to_owned);
        }
        if reduce {
            worn.run = Tween::at(1.0);
        } else if worn.to != to && (moved || !worn.run.moving()) {
            // A colour dragged about in Settings goes on to where it is now;
            // another Space's sets out from what the page wears.
            worn.from = worn.from.towards(&worn.to, worn.run.value() as f32);
            worn.run = Tween::at(0.0);
            worn.run.aim(1.0, duration::SPACE_COLOR, curve::MOVE);
            worn.run.tick(now);
        }
        worn.to = to;
        (Worn { from: worn.from, to, progress: worn.run.value() as f32 }, worn.run.moving())
    }

    /// The page is gone: the next one starts in its own colour.
    pub fn leave(&mut self) {
        self.0 = None;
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

    #[test]
    fn another_space_melts_in_and_a_dragged_colour_keeps_up() {
        let of = |hex| Dress::of(&Theme::default(), Some(&WorkspaceTheme::new(hex)), false);
        let [blue, red, pink] = ["#4691C3", "#C1575C", "#D37B8B"].map(of);
        let start = Instant::now();
        let mut page = Wardrobe::default();
        assert_eq!(page.wear(Some("home"), blue, false, start), (Worn { from: blue, to: blue, progress: 1.0 }, false));
        assert_eq!(page.wear(Some("work"), red, false, start).0.dress(), blue, "it sets out from the last");
        let half = start + duration::SPACE_COLOR / 2;
        let (worn, moving) = page.wear(Some("work"), red, false, half);
        assert!(moving && worn.dress() != blue && worn.dress() != red);
        // Dragged on in the same Space: the same melt goes on, to there.
        let (dragged, _) = page.wear(Some("work"), pink, false, half);
        assert_eq!((dragged.from, dragged.to, dragged.progress), (blue, pink, worn.progress));
        let (done, moving) = page.wear(Some("work"), pink, false, start + duration::SPACE_COLOR);
        assert_eq!((done.dress(), moving), (pink, false));
        assert_eq!(page.wear(Some("home"), blue, true, half).0.dress(), blue, "Reduce Motion changes at once");
    }

    #[test]
    fn only_a_tab_that_has_just_opened_arrives() {
        let start = Instant::now();
        let mut restored = Arrivals::default();
        restored.greet(["a", "b"].into_iter());
        assert_eq!(restored.since("a", start), None, "it was open already");
        assert_eq!(restored.since("c", start), Some(Duration::ZERO));
        let later = start + duration::SPACE_COLOR;
        assert_eq!(restored.since("c", later), Some(duration::SPACE_COLOR), "and it doesn't open again");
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

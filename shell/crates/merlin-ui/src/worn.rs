//! What a new tab wears: the Space's colour, melting into the next one's
//! as the tabs' does, and the light around the field as a tab opens.

use std::collections::HashSet;
use std::time::Instant;

use crate::motion::Tween;
use merlin_state::space_colour;
use merlin_theme::motion::{curve, duration, new_tab as motion};
use merlin_theme::space_tint::SpaceTint;
use merlin_theme::{Rgba, Theme};

/// The colour of the Space `theme` was scoped to, or the one beside Merlin's
/// accent. Private windows' pages are grey, as Ardia's are.
pub fn tint(theme: &Theme, private: bool) -> SpaceTint {
    if private {
        return SpaceTint::GREY;
    }
    let beside = || Rgba::parse(space_colour::beside(theme.accent).hex);
    theme.glass.workspace_color.or_else(beside).map_or(SpaceTint::GREY, SpaceTint::of)
}

/// A colour on its way in: all of it at 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worn {
    pub from: SpaceTint,
    pub to: SpaceTint,
    pub progress: f32,
}

impl Worn {
    /// The colour it has come to.
    pub fn tint(self) -> SpaceTint {
        if self.progress >= 1.0 { self.to } else { self.from.towards(self.to, self.progress) }
    }
}

/// The colour the page wears now and the one before it.
#[derive(Debug)]
struct Wearing {
    space: Option<String>,
    from: SpaceTint,
    to: SpaceTint,
    run: Tween,
}

/// The page's colour, kept from one frame to the next.
#[derive(Debug, Default)]
pub struct Wardrobe(Option<Wearing>);

impl Wardrobe {
    /// `to` as worn at `now`, and whether it is still on its way. The first
    /// colour is simply there.
    pub fn wear(&mut self, space: Option<&str>, to: SpaceTint, reduce: bool, now: Instant) -> (Worn, bool) {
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
            worn.from = worn.from.towards(worn.to, worn.run.value() as f32);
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

/// Which tabs have been seen, so that only one opened just now lights up.
#[derive(Debug, Default)]
pub struct Arrivals {
    seen: Option<HashSet<String>>,
    lit: Option<(String, Instant)>,
}

impl Arrivals {
    /// The tabs a window came with were open before; one alone is new.
    pub fn greet<'a>(&mut self, tabs: impl ExactSizeIterator<Item = &'a str>) {
        if self.seen.is_none() && tabs.len() > 0 {
            let alone = tabs.len() == 1;
            self.seen = Some(tabs.filter(|_| !alone).map(str::to_owned).collect());
        }
    }

    /// How brightly the field of `tab`, the one shown, is lit, and whether
    /// that is still changing.
    pub fn light(&mut self, tab: &str, now: Instant) -> (f32, bool) {
        if self.seen.as_mut().is_some_and(|seen| seen.insert(tab.to_owned())) {
            self.lit = Some((tab.to_owned(), now));
        }
        let Some(since) = self.lit.as_ref().filter(|(lit, _)| lit == tab).map(|(_, at)| now.saturating_duration_since(*at))
        else {
            return (0.0, false);
        };
        (motion::glow(since), since < motion::GLOW_IN + motion::GLOW_OUT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_space_melts_in_and_a_dragged_colour_keeps_up() {
        let [blue, red, pink] = ["#4691C3", "#C1575C", "#D37B8B"].map(|hex| SpaceTint::of(Rgba::parse(hex).unwrap()));
        let start = Instant::now();
        let mut page = Wardrobe::default();
        assert_eq!(page.wear(Some("home"), blue, false, start), (Worn { from: blue, to: blue, progress: 1.0 }, false));
        assert_eq!(page.wear(Some("work"), red, false, start).0.tint(), blue, "it sets out from the last");
        let half = start + duration::SPACE_COLOR / 2;
        let (worn, moving) = page.wear(Some("work"), red, false, half);
        assert!(moving && worn.tint() != blue && worn.tint() != red);
        // Dragged on in the same Space: the same melt goes on, to there.
        let (dragged, _) = page.wear(Some("work"), pink, false, half);
        assert_eq!((dragged.from, dragged.to, dragged.progress), (blue, pink, worn.progress));
        let (done, moving) = page.wear(Some("work"), pink, false, start + duration::SPACE_COLOR);
        assert_eq!((done.tint(), moving), (pink, false));
        assert_eq!(page.wear(Some("home"), blue, true, half).0.tint(), blue, "Reduce Motion changes at once");
    }

    #[test]
    fn a_tab_lights_up_once_and_only_when_it_has_just_opened() {
        let start = Instant::now();
        let mut restored = Arrivals::default();
        restored.greet(["a", "b"].into_iter());
        assert_eq!(restored.light("a", start), (0.0, false), "it was open already");
        assert_eq!(restored.light("c", start), (0.0, true));
        assert_eq!(restored.light("c", start + motion::GLOW_IN).0, 1.0);
        let gone = start + motion::GLOW_IN + motion::GLOW_OUT;
        assert_eq!(restored.light("c", gone), (0.0, false));
        assert_eq!(restored.light("c", gone + motion::GLOW_IN), (0.0, false), "and not again");
        let mut fresh = Arrivals::default();
        fresh.greet(["only"].into_iter());
        assert!(fresh.light("only", start).1, "a new window's");
    }

    #[test]
    fn the_page_goes_by_the_space_then_the_accent_and_private_ones_are_grey() {
        let mut theme = Theme::default();
        let blue = SpaceTint::of(Rgba::parse("#4691C3").unwrap());
        assert_eq!(tint(&theme, false), blue, "Ocean's");
        theme.glass.workspace_color = Rgba::parse("#C1575C");
        assert_eq!(tint(&theme, false), SpaceTint::of(Rgba::parse("#C1575C").unwrap()));
        assert_eq!(tint(&theme, true), SpaceTint::GREY);
    }
}

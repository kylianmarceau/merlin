//! The pinned extensions' buttons over time: their order while one is
//! dragged, and how much of each shows as they come and go.

use std::time::Instant;

use merlin_protocol::types::PinnedExtension;
use merlin_theme::motion::{curve, duration, timed};

use crate::motion::Tween;

/// The pins in the order they are being given.
pub fn in_order(mut pins: Vec<PinnedExtension>, order: Option<&[String]>) -> Vec<PinnedExtension> {
    if let Some(order) = order {
        pins.sort_by_key(|pin| order.iter().position(|id| *id == pin.id).unwrap_or(usize::MAX));
    }
    pins
}

/// The buttons as last drawn, with how much of each shows.
#[derive(Debug, Default)]
pub struct Shown {
    begun: bool,
    pub pins: Vec<(PinnedExtension, Tween)>,
}

impl Shown {
    /// Takes the pins as they are now: new ones grow in, and those gone
    /// stay in their place until they have folded away.
    pub fn follow(&mut self, now: &[PinnedExtension], reduce: bool) {
        let mut next: Vec<(PinnedExtension, Tween)> = Vec::with_capacity(now.len());
        for pin in now {
            let mut tween = self
                .pins
                .iter()
                .find(|(old, _)| old.id == pin.id)
                .map_or_else(|| Tween::at(if self.begun { 0.0 } else { 1.0 }), |(_, tween)| tween.clone());
            tween.aim(1.0, timed(duration::SLOW, reduce), curve::GLIDE);
            next.push((pin.clone(), tween));
        }
        for (index, (old, tween)) in self.pins.iter().enumerate() {
            if now.iter().any(|pin| pin.id == old.id) || reduce {
                continue;
            }
            let mut tween = tween.clone();
            tween.aim(0.0, duration::FAST, curve::MOVE);
            next.insert(index.min(next.len()), (old.clone(), tween));
        }
        self.pins = next;
        self.begun = true;
    }

    /// Advances to `now`; whether another frame is needed.
    pub fn tick(&mut self, now: Instant) -> bool {
        for (_, tween) in &mut self.pins {
            tween.tick(now);
        }
        self.pins.retain(|(_, tween)| tween.moving() || tween.value() > 0.0);
        self.pins.iter().any(|(_, tween)| tween.moving())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(id: &str) -> PinnedExtension {
        PinnedExtension {
            id: id.into(),
            name: id.to_uppercase(),
            title: String::new(),
            icon: format!("{id}@1"),
            active: true,
            badge: None,
            badge_color: None,
        }
    }

    fn ids(shown: &Shown) -> Vec<&str> {
        shown.pins.iter().map(|(pin, _)| pin.id.as_str()).collect()
    }

    #[test]
    fn the_order_dragged_to_shows_before_chromium_has_it() {
        let order = ["b".to_owned(), "a".to_owned()];
        let pins = in_order(vec![pin("a"), pin("b"), pin("new")], Some(&order));
        assert_eq!(pins.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["b", "a", "new"]);
    }

    #[test]
    fn a_new_pin_grows_in_and_one_gone_folds_away_in_its_place() {
        let mut shown = Shown::default();
        shown.follow(&[pin("a"), pin("b")], false);
        assert!(!shown.tick(Instant::now()), "a window opens with them in place");
        shown.follow(&[pin("b"), pin("c")], false);
        assert_eq!(ids(&shown), ["a", "b", "c"]);
        let start = Instant::now();
        assert!(shown.tick(start));
        assert!(!shown.tick(start + duration::SLOW + duration::FAST));
        assert_eq!(ids(&shown), ["b", "c"]);
    }

    #[test]
    fn reduce_motion_puts_them_in_place_at_once() {
        let mut shown = Shown::default();
        shown.follow(&[pin("a")], true);
        shown.follow(&[pin("b")], true);
        assert!(!shown.tick(Instant::now()));
        assert_eq!(ids(&shown), ["b"]);
        assert_eq!(shown.pins[0].1.value(), 1.0);
    }
}

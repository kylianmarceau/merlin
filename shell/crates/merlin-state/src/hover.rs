//! The window's one hover pop-up (a control's tooltip, a tab's card), kept
//! in step with where the pointer is (`lib/hover.ts`). Each owner says when
//! the pointer enters and leaves it; the pop-up's place arrives later, once
//! the owner has been measured, and only opens if the pointer is still
//! there. A pointer that crossed a control faster than it could be measured
//! once left a pop-up that nothing would close.
//!
//! Time is passed in, in milliseconds, so the gate is plain state: call
//! [`HoverGate::tick`] at [`HoverGate::deadline`].

/// How a gate times its pop-up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoverTiming {
    /// How long the pointer rests before the first pop-up opens.
    pub open: u64,
    /// For how long after one closes the next opens at once.
    pub warm: u64,
    /// How long a pop-up stays after the pointer leaves its owner (0: it goes at once).
    pub close: u64,
}

#[derive(Clone, Debug, PartialEq)]
struct Waiting<O, P> {
    owner: O,
    place: P,
    at: u64,
}

/// The gate and the pop-up it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct HoverGate<O, P> {
    timing: HoverTiming,
    shown: Option<(O, P)>,
    /// What the pointer is on, as the owners' own enters and leaves say.
    pointer: Option<O>,
    on_popup: bool,
    /// Pressed, and quiet until the pointer leaves it.
    quiet: Option<O>,
    waiting: Option<Waiting<O, P>>,
    closing: Option<u64>,
    warm_until: u64,
}

impl<O: Clone + PartialEq, P: Clone> HoverGate<O, P> {
    pub fn new(timing: HoverTiming) -> Self {
        Self {
            timing,
            shown: None,
            pointer: None,
            on_popup: false,
            quiet: None,
            waiting: None,
            closing: None,
            warm_until: 0,
        }
    }

    /// The pop-up showing now and its owner.
    pub fn shown(&self) -> Option<&(O, P)> {
        self.shown.as_ref()
    }

    fn shown_owner(&self) -> Option<&O> {
        self.shown.as_ref().map(|(owner, _)| owner)
    }

    /// When [`Self::tick`] next has something to do.
    pub fn deadline(&self) -> Option<u64> {
        match (self.waiting.as_ref().map(|w| w.at), self.closing) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// Runs whatever is due by `now`, earliest first.
    pub fn tick(&mut self, now: u64) {
        loop {
            let wait = self.waiting.as_ref().map(|w| w.at).filter(|&at| at <= now);
            let close = self.closing.filter(|&at| at <= now);
            match (wait, close) {
                (Some(w), c) if c.is_none_or(|c| w <= c) => {
                    let Some(Waiting { owner, place, .. }) = self.waiting.take() else {
                        return;
                    };
                    if self.pointer.as_ref() == Some(&owner) && self.quiet.as_ref() != Some(&owner)
                    {
                        self.reveal(owner, place);
                    }
                }
                (_, Some(_)) => {
                    self.closing = None;
                    if self.stale() {
                        self.put(false, now);
                    }
                }
                _ => return,
            }
        }
    }

    /// The pop-up was cleared elsewhere (a key closed a card from the store).
    pub fn clear(&mut self) {
        self.shown = None;
    }

    fn put(&mut self, cool: bool, now: u64) {
        self.waiting = None;
        self.closing = None;
        // Gone, the pop-up can't have the pointer either.
        self.on_popup = false;
        let was = self.shown.take().is_some();
        self.warm_until = if cool {
            0
        } else if was {
            now + self.timing.warm
        } else {
            self.warm_until
        };
    }

    /// A pop-up whose owner no longer has the pointer, and which the
    /// pointer isn't on either.
    fn stale(&self) -> bool {
        self.shown_owner()
            .is_some_and(|owner| self.pointer.as_ref() != Some(owner) && !self.on_popup)
    }

    fn close_soon(&mut self, now: u64) {
        if self.closing.is_some() || !self.stale() {
            return;
        }
        if self.timing.close == 0 {
            self.put(false, now);
        } else {
            self.closing = Some(now + self.timing.close);
        }
    }

    fn reveal(&mut self, owner: O, place: P) {
        self.waiting = None;
        self.closing = None;
        if self.shown.is_none() {
            self.on_popup = false;
        }
        self.shown = Some((owner, place));
    }

    /// The pointer came to `owner`.
    pub fn enter(&mut self, owner: O) {
        if self.shown_owner() == Some(&owner) {
            self.closing = None;
        }
        self.pointer = Some(owner);
    }

    /// `owner` was measured: its pop-up opens after a rest (at once while
    /// one shows, or just did) if the pointer is still on it.
    pub fn place(&mut self, owner: O, place: P, now: u64) {
        if self.pointer.as_ref() != Some(&owner) || self.quiet.as_ref() == Some(&owner) {
            return;
        }
        if self.shown.is_some() || now < self.warm_until {
            self.reveal(owner, place);
            return;
        }
        self.waiting = Some(Waiting {
            owner,
            place,
            at: now + self.timing.open,
        });
    }

    /// The pointer left `owner`. Its pop-up closes (after `close`, so it
    /// can be reached); one waiting to open never does.
    pub fn leave(&mut self, owner: &O, now: u64) {
        if self.pointer.as_ref() == Some(owner) {
            self.pointer = None;
        }
        if self.quiet.as_ref() == Some(owner) {
            self.quiet = None;
        }
        if self.waiting.as_ref().is_some_and(|w| &w.owner == owner) {
            self.waiting = None;
        }
        self.close_soon(now);
    }

    /// `owner` was pressed: its pop-up goes at once and stays away until
    /// the pointer leaves it.
    pub fn press(&mut self, owner: O, now: u64) {
        if self.waiting.as_ref().is_some_and(|w| w.owner == owner) {
            self.waiting = None;
        }
        self.quiet = Some(owner);
        if self.shown.is_some() {
            self.put(false, now);
        }
    }

    /// `owner` is gone: it no longer holds the pointer or the pop-up.
    pub fn forget(&mut self, owner: &O, now: u64) {
        if self.pointer.as_ref() == Some(owner) {
            self.pointer = None;
        }
        if self.quiet.as_ref() == Some(owner) {
            self.quiet = None;
        }
        if self.waiting.as_ref().is_some_and(|w| &w.owner == owner) {
            self.waiting = None;
        }
        if self.shown_owner() == Some(owner) {
            self.put(false, now);
        }
    }

    /// The pointer is on the pop-up itself (a hover card): it stays.
    pub fn hold(&mut self) {
        self.on_popup = true;
        self.closing = None;
    }

    /// The pointer left the pop-up itself.
    pub fn release(&mut self, now: u64) {
        self.on_popup = false;
        self.close_soon(now);
    }

    /// A press elsewhere, a scroll, a drag, the window resizing or losing
    /// focus: the pop-up goes at once and the next one waits again.
    pub fn dismiss(&mut self, now: u64) {
        self.quiet = self.pointer.clone();
        self.on_popup = false;
        self.put(true, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Lab {
        gate: HoverGate<&'static str, &'static str>,
        now: u64,
    }

    impl Lab {
        fn new(close: u64) -> Self {
            Self {
                gate: HoverGate::new(HoverTiming {
                    open: 500,
                    warm: 300,
                    close,
                }),
                now: 0,
            }
        }
        fn advance(&mut self, ms: u64) {
            self.now += ms;
            self.gate.tick(self.now);
        }
        fn showing(&self) -> Option<(&'static str, &'static str)> {
            self.gate.shown().copied()
        }
        fn owner(&self) -> Option<&'static str> {
            self.showing().map(|(owner, _)| owner)
        }
        fn enter(&mut self, o: &'static str) {
            self.gate.enter(o);
        }
        fn place(&mut self, o: &'static str, p: &'static str) {
            self.gate.place(o, p, self.now);
        }
        fn leave(&mut self, o: &'static str) {
            self.gate.leave(&o, self.now);
        }
    }

    #[test]
    fn a_popup_opens_after_the_pointer_rests_and_goes_when_it_leaves() {
        let mut lab = Lab::new(0);
        lab.enter("new-tab");
        lab.place("new-tab", "below");
        lab.advance(499);
        assert_eq!(lab.showing(), None);
        lab.advance(1);
        assert_eq!(lab.showing(), Some(("new-tab", "below")));
        lab.leave("new-tab");
        assert_eq!(lab.showing(), None);
    }

    #[test]
    fn a_late_measurement_opens_nothing_ever() {
        for close in [0, 200] {
            let mut lab = Lab::new(close);
            lab.enter("new-tab");
            lab.leave("new-tab");
            lab.place("new-tab", "below");
            lab.advance(10_000);
            assert_eq!(lab.showing(), None);
            assert_eq!(lab.gate.deadline(), None);
        }
    }

    #[test]
    fn a_late_leave_from_the_last_owner_does_not_cancel_the_next() {
        let mut lab = Lab::new(0);
        lab.enter("a");
        lab.place("a", "a");
        lab.advance(500);
        lab.enter("b");
        lab.leave("a");
        assert_eq!(lab.showing(), None, "a goes");
        lab.place("b", "b");
        assert_eq!(
            lab.showing(),
            Some(("b", "b")),
            "b opens at once, the tooltips being warm"
        );
    }

    #[test]
    fn an_owner_never_measured_does_not_keep_the_last_popup() {
        let mut lab = Lab::new(200);
        lab.enter("a");
        lab.place("a", "a");
        lab.advance(500);
        lab.enter("b");
        lab.leave("a");
        lab.advance(200);
        assert_eq!(lab.showing(), None);
    }

    #[test]
    fn the_next_opens_at_once_just_after_and_waits_again_later() {
        let mut lab = Lab::new(0);
        lab.enter("a");
        lab.place("a", "a");
        lab.advance(500);
        lab.leave("a");
        lab.enter("b");
        lab.place("b", "b");
        assert_eq!(lab.owner(), Some("b"));
        lab.leave("b");
        lab.advance(301);
        lab.enter("c");
        lab.place("c", "c");
        assert_eq!(lab.showing(), None);
        lab.advance(500);
        assert_eq!(lab.owner(), Some("c"));
    }

    #[test]
    fn a_card_stays_while_the_pointer_is_on_it() {
        let mut lab = Lab::new(200);
        lab.enter("tab");
        lab.place("tab", "card");
        lab.advance(500);
        lab.leave("tab");
        lab.advance(100);
        lab.gate.hold();
        lab.advance(1000);
        assert_eq!(lab.owner(), Some("tab"));
        lab.gate.release(lab.now);
        lab.advance(199);
        assert_eq!(lab.owner(), Some("tab"));
        lab.advance(1);
        assert_eq!(lab.showing(), None);
    }

    #[test]
    fn coming_back_from_the_card_to_its_tab_keeps_it() {
        let mut lab = Lab::new(200);
        lab.enter("tab");
        lab.place("tab", "card");
        lab.advance(500);
        lab.leave("tab");
        lab.gate.hold();
        lab.gate.release(lab.now);
        lab.enter("tab");
        lab.advance(1000);
        assert_eq!(lab.owner(), Some("tab"));
    }

    #[test]
    fn a_press_puts_it_away_until_the_pointer_leaves() {
        let mut lab = Lab::new(0);
        lab.enter("tab");
        lab.place("tab", "card");
        lab.advance(500);
        lab.gate.press("tab", lab.now);
        assert_eq!(lab.showing(), None);
        lab.place("tab", "moved");
        lab.advance(10_000);
        assert_eq!(lab.showing(), None);
        lab.leave("tab");
        lab.enter("tab");
        lab.place("tab", "again");
        lab.advance(500);
        assert_eq!(lab.owner(), Some("tab"));
    }

    #[test]
    fn dismissing_closes_it_and_the_next_waits_again() {
        let mut lab = Lab::new(200);
        lab.enter("a");
        lab.place("a", "a");
        lab.advance(500);
        lab.gate.dismiss(lab.now);
        assert_eq!(lab.showing(), None);
        lab.place("a", "a");
        lab.advance(10_000);
        assert_eq!(
            lab.showing(),
            None,
            "the owner under the pointer stays quiet until entered again"
        );
        lab.leave("a");
        lab.enter("b");
        lab.place("b", "b");
        assert_eq!(lab.showing(), None, "not warm");
        lab.advance(500);
        assert_eq!(lab.owner(), Some("b"));
    }

    #[test]
    fn an_owner_that_goes_away_takes_its_popup() {
        let mut lab = Lab::new(200);
        lab.enter("a");
        lab.place("a", "a");
        lab.advance(500);
        lab.gate.forget(&"a", lab.now);
        assert_eq!(lab.showing(), None);
        lab.enter("b");
        lab.place("b", "b");
        lab.gate.forget(&"b", lab.now);
        lab.advance(10_000);
        assert_eq!(lab.showing(), None);
        assert_eq!(lab.gate.deadline(), None);
    }

    #[test]
    fn a_popup_cleared_elsewhere_is_not_counted_as_showing() {
        let mut lab = Lab::new(200);
        lab.enter("a");
        lab.place("a", "a");
        lab.advance(500);
        lab.gate.clear();
        lab.leave("a");
        lab.enter("b");
        lab.place("b", "b");
        assert_eq!(lab.showing(), None);
        lab.advance(500);
        assert_eq!(lab.owner(), Some("b"));
    }

    #[test]
    fn a_card_closed_under_the_pointer_does_not_keep_the_next_open() {
        let mut lab = Lab::new(200);
        lab.enter("a");
        lab.place("a", "a");
        lab.advance(500);
        lab.leave("a");
        lab.gate.hold();
        lab.gate.clear();
        lab.enter("b");
        lab.place("b", "b");
        lab.advance(500);
        assert_eq!(lab.owner(), Some("b"));
        lab.leave("b");
        lab.advance(200);
        assert_eq!(lab.showing(), None);
    }

    #[test]
    fn a_card_pressed_from_inside_goes_and_the_next_still_closes() {
        let mut lab = Lab::new(200);
        lab.enter("a");
        lab.place("a", "a");
        lab.advance(500);
        lab.leave("a");
        lab.gate.hold();
        lab.gate.dismiss(lab.now);
        lab.enter("b");
        lab.place("b", "b");
        lab.advance(500);
        lab.leave("b");
        lab.advance(200);
        assert_eq!(lab.showing(), None);
    }
}

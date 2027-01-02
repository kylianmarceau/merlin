//! Holding ⌘Q to quit: a pill fills while the keys are held, and drains when
//! they are let go, with nothing having happened.

use std::time::{Duration, Instant};

/// How long each part of it takes (`merlin_theme::motion::telling::dropped`).
#[derive(Clone, Copy, Debug)]
pub struct Times {
    pub fills: Duration,
    pub drains: Duration,
    pub says: Duration,
}

/// What the pill shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// How full it is, 0 to 1.
    pub full: f32,
    pub held: bool,
}

/// The keys that quit, held or just let go.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Quitting {
    #[default]
    Away,
    /// Held since then, when it was so full already.
    Held { since: Instant, full: f32 },
    /// Let go then.
    LetGo { at: Instant, full: f32 },
    /// Held long enough: Merlin is on its way out.
    Quits,
}

impl Quitting {
    fn full(self, times: Times, now: Instant) -> f32 {
        let share = |since: Instant, of: Duration| now.saturating_duration_since(since).as_secs_f32() / of.as_secs_f32();
        match self {
            Self::Away => 0.0,
            Self::Held { since, full } => (full + share(since, times.fills)).min(1.0),
            Self::LetGo { at, full } => (full - share(at, times.drains)).max(0.0),
            Self::Quits => 1.0,
        }
    }

    /// ⌘Q goes down. Pressed again soon, it goes on from where it was.
    pub fn press(&mut self, times: Times, now: Instant) {
        if matches!(self, Self::Away | Self::LetGo { .. }) {
            *self = Self::Held { since: now, full: self.full(times, now) };
        }
    }

    /// Either key comes up; true when it was held. After one that quits, a
    /// page may have asked to stay: it can be held again.
    pub fn let_go(&mut self, times: Times, now: Instant) -> bool {
        let held = matches!(self, Self::Held { .. });
        match self {
            Self::Held { .. } => *self = Self::LetGo { at: now, full: self.full(times, now) },
            Self::Quits => *self = Self::Away,
            _ => {}
        }
        held
    }

    /// How much longer it has to be held, while it is.
    pub fn left(self, times: Times, now: Instant) -> Option<Duration> {
        matches!(self, Self::Held { .. }).then(|| times.fills.mul_f32(1.0 - self.full(times, now)))
    }

    /// True once, when it has been held for long enough.
    pub fn quits(&mut self, times: Times, now: Instant) -> bool {
        let quits = matches!(self, Self::Held { .. }) && self.full(times, now) >= 1.0;
        if quits {
            *self = Self::Quits;
        }
        quits
    }

    /// What its pill shows; nothing once what it said has been read.
    pub fn look(&mut self, times: Times, now: Instant) -> Option<Look> {
        if let Self::LetGo { at, .. } = self
            && now.saturating_duration_since(*at) >= times.says
        {
            *self = Self::Away;
        }
        match self {
            Self::Away | Self::Quits => None,
            _ => Some(Look { full: self.full(times, now), held: matches!(self, Self::Held { .. }) }),
        }
    }

    /// It is filling or draining.
    pub fn moving(self, times: Times, now: Instant) -> bool {
        match self {
            Self::Held { .. } => true,
            Self::LetGo { .. } => self.full(times, now) > 0.0,
            _ => false,
        }
    }

    /// When it goes by itself.
    pub fn until(self, times: Times) -> Option<Instant> {
        match self {
            Self::LetGo { at, .. } => Some(at + times.says),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMES: Times =
        Times { fills: Duration::from_millis(900), drains: Duration::from_millis(260), says: Duration::from_millis(1100) };

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn held_long_enough_it_quits_once() {
        let (mut quitting, start) = (Quitting::default(), Instant::now());
        quitting.press(TIMES, start);
        let look = quitting.look(TIMES, start + ms(450)).unwrap();
        assert!(look.held && (look.full - 0.5).abs() < 1e-3);
        assert!(!quitting.quits(TIMES, start + ms(890)));
        let left = quitting.left(TIMES, start + ms(600)).unwrap();
        assert!(left.abs_diff(ms(300)) < ms(1), "{left:?}");
        assert!(quitting.quits(TIMES, start + ms(900)));
        assert!(!quitting.quits(TIMES, start + ms(950)), "once");
        assert_eq!(quitting.look(TIMES, start + ms(950)), None, "the pill leaves with it");
        quitting.press(TIMES, start + ms(960));
        assert_eq!(quitting, Quitting::Quits, "the keys are still down");
        quitting.let_go(TIMES, start + ms(990));
        quitting.press(TIMES, start + ms(3000));
        assert!(quitting.look(TIMES, start + ms(3000)).is_some(), "a page asked to stay");
    }

    #[test]
    fn let_go_it_drains_says_how_and_goes() {
        let (mut quitting, start) = (Quitting::default(), Instant::now());
        quitting.press(TIMES, start);
        assert!(quitting.let_go(TIMES, start + ms(450)));
        assert!(!quitting.let_go(TIMES, start + ms(460)), "only once");
        let look = quitting.look(TIMES, start + ms(515)).unwrap();
        assert!(!look.held && (look.full - 0.25).abs() < 1e-3, "{look:?}");
        assert!(!quitting.moving(TIMES, start + ms(800)));
        assert_eq!(quitting.until(TIMES), Some(start + ms(1550)));
        assert!(!quitting.quits(TIMES, start + ms(1500)));
        assert!(quitting.look(TIMES, start + ms(1549)).is_some());
        assert_eq!(quitting.look(TIMES, start + ms(1550)), None);
        assert_eq!(quitting, Quitting::Away);
    }

    #[test]
    fn pressed_again_it_goes_on_from_there() {
        let (mut quitting, start) = (Quitting::default(), Instant::now());
        quitting.press(TIMES, start);
        quitting.press(TIMES, start + ms(300));
        assert!((quitting.look(TIMES, start + ms(450)).unwrap().full - 0.5).abs() < 1e-3, "a repeated key changes nothing");
        quitting.let_go(TIMES, start + ms(450));
        quitting.press(TIMES, start + ms(515));
        assert!(quitting.quits(TIMES, start + ms(515 + 675)));
    }
}

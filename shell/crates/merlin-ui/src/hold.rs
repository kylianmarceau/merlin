//! A press that has to be held, for what can't be undone: it fills while the
//! button is down and drains when it is let go.

use std::time::{Duration, Instant};

use gpui::{App, Entity, Task, Window};
use merlin_theme::motion::marks::hold as motion;

/// How far a held button has come.
#[derive(Debug)]
pub struct Grip {
    /// What was filled when it was last pressed or let go, and when.
    filled: f64,
    since: Instant,
    held: bool,
    /// Held with a key rather than the pointer.
    by_key: bool,
    /// It was let go early, and still says what to do.
    left: bool,
    works: Option<Task<()>>,
}

impl Default for Grip {
    fn default() -> Self {
        Self { filled: 0.0, since: Instant::now(), held: false, by_key: false, left: false, works: None }
    }
}

impl Grip {
    /// How full it is at `now`, 0 to 1.
    pub fn filled(&self, now: Instant) -> f64 {
        let t = now.saturating_duration_since(self.since).as_secs_f64();
        if self.held {
            (self.filled + t / motion::FILLS.as_secs_f64()).min(1.0)
        } else {
            (self.filled - t / motion::DRAINS.as_secs_f64()).max(0.0)
        }
    }

    pub fn held(&self) -> bool {
        self.held
    }

    pub(crate) fn by_key(&self) -> bool {
        self.held && self.by_key
    }

    /// It tells what holding it does: while it is held, and a moment after.
    pub fn tells(&self) -> bool {
        self.held || self.left
    }

    /// Whether it still fills or drains.
    pub(crate) fn moving(&self, now: Instant) -> bool {
        self.held || self.filled(now) > 0.0
    }

    /// Pressed: how long until it is full.
    fn press(&mut self, by_key: bool, now: Instant) -> Duration {
        *self = Self { filled: self.filled(now), since: now, held: true, by_key, left: false, works: None };
        motion::FILLS.mul_f64(1.0 - self.filled)
    }

    fn let_go(&mut self, now: Instant) {
        *self = Self { filled: self.filled(now), since: now, held: false, by_key: false, left: true, works: None };
    }

    /// Full: it drains from there once its button is ready again.
    fn fulfil(&mut self, now: Instant) {
        *self = Self { filled: 1.0, since: now, ..Self::default() };
    }
}

/// Holds it down; if it is still held once it is full, `work` is done.
pub(crate) fn press(
    grip: &Entity<Grip>,
    by_key: bool,
    work: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    if grip.read(cx).held {
        return;
    }
    let weak = grip.downgrade();
    grip.update(cx, |grip, cx| {
        let wait = grip.press(by_key, Instant::now());
        grip.works = Some(window.spawn(cx, async move |cx| {
            cx.background_executor().timer(wait).await;
            let _ = cx.update(|window, cx| {
                let Some(grip) = weak.upgrade().filter(|grip| grip.read(cx).held) else { return };
                // Its own task is the one running, so it ends by itself.
                let task = grip.update(cx, |grip, cx| {
                    let task = grip.works.take();
                    grip.fulfil(Instant::now());
                    cx.notify();
                    task
                });
                work(window, cx);
                if let Some(task) = task {
                    task.detach();
                }
            });
        }));
        cx.notify();
    });
}

/// Lets it go; what it says stays a moment longer.
pub(crate) fn let_go(grip: &Entity<Grip>, cx: &mut App) {
    if !grip.read(cx).held {
        return;
    }
    grip.update(cx, |grip, cx| {
        grip.let_go(Instant::now());
        grip.works = Some(cx.spawn(async move |grip, cx| {
            cx.background_executor().timer(motion::SAYS).await;
            let _ = grip.update(cx, |grip, cx| {
                grip.left = false;
                cx.notify();
            });
        }));
        cx.notify();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(from: Instant, ms: u64) -> Instant {
        from + Duration::from_millis(ms)
    }

    #[test]
    fn it_fills_while_held_and_drains_when_let_go() {
        let start = Instant::now();
        let mut grip = Grip::default();
        assert_eq!(grip.press(false, start), motion::FILLS);
        assert!((grip.filled(after(start, 450)) - 0.5).abs() < 1e-6);
        assert!(grip.tells());
        grip.let_go(after(start, 450));
        assert!(grip.tells(), "it says what to do a moment longer");
        assert!(grip.filled(after(start, 450 + 65)) > 0.2);
        assert_eq!(grip.filled(after(start, 450 + 131)), 0.0, "half full, it is empty in half the time");
        assert!(!grip.moving(after(start, 1000)));
    }

    #[test]
    fn pressed_again_it_goes_on_from_what_is_left() {
        let start = Instant::now();
        let mut grip = Grip::default();
        grip.press(true, start);
        assert!(grip.by_key());
        grip.let_go(after(start, 900));
        let wait = grip.press(false, after(start, 900 + 130));
        assert!((wait.as_secs_f64() - motion::FILLS.as_secs_f64() / 2.0).abs() < 1e-3, "{wait:?}");
        grip.fulfil(after(start, 1500));
        assert!(!grip.held() && !grip.tells());
        assert_eq!(grip.filled(after(start, 1500)), 1.0);
    }
}

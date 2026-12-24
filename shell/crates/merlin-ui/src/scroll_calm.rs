//! Rows that stay calm while their list scrolls: passing under a still
//! pointer, none lights up. Once the list has rested a moment, the one the
//! pointer ended on does.

use std::time::{Duration, Instant};

use gpui::{AsyncApp, Context, Entity, Task, WeakEntity};
use merlin_theme::motion::duration;

/// A list's hovering, held back while it scrolls.
#[derive(Debug, Default)]
pub struct ScrollCalm {
    scrolled: Option<Instant>,
    /// The row the pointer came to since.
    waiting: Option<Entity<bool>>,
    timer: Option<Task<()>>,
}

impl ScrollCalm {
    /// How long the list has yet to rest at `now`.
    fn left(&self, now: Instant) -> Duration {
        self.scrolled.map_or(Duration::ZERO, |at| duration::ROWS_SETTLE.saturating_sub(now.saturating_duration_since(at)))
    }

    /// The list scrolled.
    pub fn scrolled(&mut self, cx: &mut Context<Self>) {
        self.scrolled = Some(Instant::now());
        if self.timer.is_some() {
            return;
        }
        // One timer sees out a whole scroll, however many events it has.
        self.timer = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                let Ok(left) = this.update(cx, |this, _| this.left(Instant::now())) else { return };
                if left.is_zero() {
                    break;
                }
                cx.background_executor().timer(left).await;
            }
            let _ = this.update(cx, |this, cx| {
                this.scrolled = None;
                this.timer = None;
                if let Some(row) = this.waiting.take() {
                    set(&row, true, cx);
                }
            });
        }));
    }

    /// The pointer came to `row`, or left it.
    pub(crate) fn hover(&mut self, row: &Entity<bool>, over: bool, cx: &mut Context<Self>) {
        if over && self.timer.is_some() {
            self.waiting = Some(row.clone());
            return;
        }
        if self.waiting.as_ref() == Some(row) {
            self.waiting = None;
        }
        set(row, over, cx);
    }
}

fn set(row: &Entity<bool>, over: bool, cx: &mut Context<ScrollCalm>) {
    row.update(cx, |held, cx| {
        if *held != over {
            *held = over;
            cx.notify();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext as _, TestAppContext};

    #[gpui::test]
    fn rows_passing_under_the_pointer_stay_dark_until_the_list_rests(cx: &mut TestAppContext) {
        let calm = cx.new(|_| ScrollCalm::default());
        let [first, second] = [cx.new(|_| false), cx.new(|_| false)];
        let lit = |cx: &TestAppContext| (first.read_with(cx, |on, _| *on), second.read_with(cx, |on, _| *on));
        calm.update(cx, |calm, cx| calm.hover(&first, true, cx));
        assert_eq!(lit(cx), (true, false), "at rest a row lights up at once");
        calm.update(cx, |calm, cx| {
            calm.scrolled(cx);
            calm.hover(&first, false, cx);
            calm.hover(&second, true, cx);
        });
        assert_eq!(lit(cx), (false, false), "one scrolled away goes dark, the next waits");
        calm.update(cx, |calm, cx| {
            calm.hover(&second, false, cx);
            calm.hover(&first, true, cx);
        });
        std::thread::sleep(duration::ROWS_SETTLE);
        cx.executor().advance_clock(duration::ROWS_SETTLE);
        cx.run_until_parked();
        assert_eq!(lit(cx), (true, false), "the one it ended on lights up");
        calm.update(cx, |calm, cx| {
            calm.hover(&first, false, cx);
            calm.hover(&second, true, cx);
        });
        assert_eq!(lit(cx), (false, true));
    }
}

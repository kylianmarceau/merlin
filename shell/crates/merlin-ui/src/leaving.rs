//! What an overlay does between being closed and being gone: it goes back
//! the way it came with what it showed still in it, and takes no more
//! presses, so whatever is under it answers from the moment it is closed.

use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, ContentMask, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels, Window, canvas, div,
    prelude::*,
};
use merlin_theme::motion::lists::swipe;
use merlin_theme::motion::{curve, duration};

use crate::style::pt;

/// What an overlay shows, and whether its owner has let it go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held<T> {
    pub value: T,
    pub leaving: bool,
}

/// The last value of something closed, kept until it is gone.
#[derive(Debug)]
pub struct Holding<T> {
    last: Option<T>,
    let_go: Option<Instant>,
}

impl<T> Default for Holding<T> {
    fn default() -> Self {
        Self { last: None, let_go: None }
    }
}

impl<T: Clone> Holding<T> {
    /// `value` while there is one, then the last one for `exit`.
    pub fn hold(&mut self, value: Option<T>, exit: Duration, now: Instant) -> Option<Held<T>> {
        if let Some(value) = value {
            (self.last, self.let_go) = (Some(value.clone()), None);
            return Some(Held { value, leaving: false });
        }
        let value = self.last.clone()?;
        let since = *self.let_go.get_or_insert(now);
        if now.duration_since(since) >= exit {
            *self = Self::default();
            return None;
        }
        Some(Held { value, leaving: true })
    }
}

/// What an overlay shows until it has left, which takes `exit`.
pub fn use_held<T: Clone + 'static>(
    id: impl Into<ElementId>,
    value: Option<T>,
    exit: Duration,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<Held<T>> {
    // Until just after the overlay's own way out, so it is never empty.
    let exit = if reduce { duration::INSTANT } else { exit + duration::FRAME };
    let holding = window.use_keyed_state(id, cx, |_, _| Holding::default());
    let held = holding.update(cx, |holding, _| holding.hold(value, exit, Instant::now()));
    if held.as_ref().is_some_and(|held| held.leaving) {
        window.request_animation_frame();
    }
    held
}

/// Draws its child as ever; while it is `gone` nothing in it can be
/// pressed, hovered or scrolled, and VoiceOver no longer finds it.
pub struct Ghost {
    gone: bool,
    child: AnyElement,
}

impl std::fmt::Debug for Ghost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ghost").field("gone", &self.gone).finish_non_exhaustive()
    }
}

impl Ghost {
    pub fn new(gone: bool, child: impl IntoElement) -> Self {
        Self { gone, child: child.into_any_element() }
    }
}

impl gpui::Element for Ghost {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn a11y_hidden(&self) -> bool {
        self.gone
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: gpui::Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // Areas that take the pointer are set down here, and only inside
        // the mask. Painting has its own.
        let mask = self.gone.then(ContentMask::default);
        window.with_content_mask(mask, |window| {
            self.child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: gpui::Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// How long a row takes to leave its list.
pub const ROW_LEAVES: Duration = duration::ROW_CLOSE_DELAY.saturating_add(duration::ROW_OFF);

/// A row on its way out of its list, or back into it, and since when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Passage {
    /// Taken out: it slides off, then the list closes up.
    Out(Duration),
    /// Pushed off to the side ([`crate::swipe_off`]): the list closes up.
    Pushed(Duration),
    /// Put back: the list makes room, and it comes back the way it went.
    Back { since: Duration, pushed: bool },
}

impl Passage {
    /// How far it has slid off, 0 to 1, how much of its height it has, and
    /// whether it is still on its way.
    fn standing(self) -> (f64, f64, bool) {
        let eased = |since: Duration| curve::GLIDE.ease((since.as_secs_f64() / duration::ROW_OFF.as_secs_f64()).min(1.0));
        let closes =
            |from: f64, to: f64, since: Duration| swipe::closes().sample(from, to, 0.0, since.as_secs_f64()).0.clamp(0.0, 1.0);
        match self {
            Self::Out(since) => (eased(since), 1.0 - eased(since.saturating_sub(duration::ROW_CLOSE_DELAY)), since < ROW_LEAVES),
            Self::Pushed(since) if since >= swipe::GONE => (0.0, 0.0, false),
            Self::Pushed(since) => (0.0, closes(1.0, 0.0, since.saturating_sub(swipe::CLOSES_AFTER)), true),
            Self::Back { since, .. } if since >= swipe::GONE => (0.0, 1.0, false),
            Self::Back { since, pushed } => {
                let off = if pushed { 0.0 } else { 1.0 - eased(since) };
                (off, closes(0.0, 1.0, since), true)
            }
        }
    }

    /// It has been taken out, and takes no more presses.
    pub fn gone(self) -> bool {
        !matches!(self, Self::Back { .. })
    }

    /// It is where it will stay: out of the list, or in it.
    pub fn over(self) -> bool {
        !self.standing().2
    }
}

/// A row of a list: itself, or on its way out of it or back. Its owner
/// drops it once it is out; until then it takes no room at the end.
pub fn departing(
    id: impl Into<ElementId>,
    passage: Option<Passage>,
    reduce: bool,
    row: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(passage) = passage.filter(|passage| passage.gone() || !(reduce || passage.over())) else {
        return row.into_any_element();
    };
    // Its own height, seen while it only slides.
    let height = window.use_keyed_state((id.into(), "height"), cx, |_, _| None::<f32>);
    let known = *height.read(cx);
    let (off, tall, moving) = if reduce { (1.0, 0.0, false) } else { passage.standing() };
    if moving {
        window.request_animation_frame();
    }
    if tall <= 0.0 && (!moving || passage.gone()) {
        return div().flex_none().w_full().h_0().into_any_element();
    }
    let measure = canvas(
        move |bounds, _, cx| {
            if height.read(cx).is_none() {
                height.update(cx, |height, _| *height = Some(bounds.size.height.into()));
            }
        },
        |_, (), _, _| (),
    );
    let row = div()
        .relative()
        .left(pt((merlin_theme::motion::ROW_OFF_REACH * off) as f32))
        .opacity(1.0 - off as f32)
        .child(row)
        .child(measure.absolute().inset_0());
    let slot = div().relative().flex_none().w_full().overflow_hidden();
    let reach = pt((merlin_theme::motion::ROW_OFF_REACH * off) as f32);
    let slot = match known {
        _ if tall >= 1.0 => slot.child(row),
        // Not seen yet, a row coming back takes no room in its first frame.
        known => {
            let room = known.unwrap_or_default() * tall as f32;
            slot.h(gpui::px(room)).child(row.absolute().top_0().left(reach).w_full())
        }
    };
    Ghost::new(passage.gone(), slot).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_slides_off_before_its_list_closes_up() {
        assert_eq!(Passage::Out(Duration::ZERO).standing(), (0.0, 1.0, true));
        let (off, tall, _) = Passage::Out(duration::ROW_CLOSE_DELAY).standing();
        assert!(off > 0.5 && tall == 1.0, "{off} {tall}");
        assert_eq!(Passage::Out(ROW_LEAVES).standing(), (1.0, 0.0, false));
        assert!(Passage::Out(ROW_LEAVES).over());
    }

    #[test]
    fn a_row_pushed_off_leaves_a_gap_that_closes_and_opens_again() {
        let ms = Duration::from_millis;
        assert_eq!(Passage::Pushed(swipe::CLOSES_AFTER).standing(), (0.0, 1.0, true));
        let half = Passage::Pushed(ms(260)).standing().1;
        assert!(half > 0.0 && half < 1.0 && Passage::Pushed(ms(260)).gone(), "{half}");
        assert_eq!(Passage::Pushed(swipe::GONE).standing(), (0.0, 0.0, false));
        let back = |since, pushed| Passage::Back { since: ms(since), pushed };
        assert_eq!(back(0, true).standing(), (0.0, 0.0, true));
        assert_eq!(back(0, false).standing(), (1.0, 0.0, true), "it comes from where it slid to");
        assert_eq!(back(900, false).standing(), (0.0, 1.0, false));
        assert!(!back(0, true).gone(), "it can be pressed at once");
    }

    #[test]
    fn what_was_shown_stays_until_the_overlay_has_left() {
        let (mut holding, start, exit) = (Holding::default(), Instant::now(), Duration::from_millis(100));
        let at = |ms| start + Duration::from_millis(ms);
        assert_eq!(holding.hold(None, exit, start), None);
        assert_eq!(holding.hold(Some(1), exit, start), Some(Held { value: 1, leaving: false }));
        assert_eq!(holding.hold(None, exit, at(500)), Some(Held { value: 1, leaving: true }));
        assert_eq!(holding.hold(None, exit, at(590)), Some(Held { value: 1, leaving: true }));
        // Opened again on its way out, it is itself again.
        assert_eq!(holding.hold(Some(2), exit, at(595)), Some(Held { value: 2, leaving: false }));
        assert_eq!(holding.hold(None, exit, at(600)), Some(Held { value: 2, leaving: true }));
        assert_eq!(holding.hold(None, exit, at(700)), None);
        assert_eq!(holding.hold(None, exit, at(701)), None);
        // Nothing is kept with Reduce Motion.
        holding.hold(Some(3), Duration::ZERO, at(800));
        assert_eq!(holding.hold(None, Duration::ZERO, at(800)), None);
    }
}

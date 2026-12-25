//! What an overlay does between being closed and being gone: it goes back
//! the way it came with what it showed still in it, and takes no more
//! presses, so whatever is under it answers from the moment it is closed.

use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, ContentMask, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels, Window, canvas, div,
    prelude::*,
};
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
/// pressed, hovered or scrolled.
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

/// How far a row has slid off, and how much of its height is left, `since`
/// it was taken out.
fn departed(since: Duration) -> (f64, f64) {
    let along = |since: Duration| curve::GLIDE.ease((since.as_secs_f64() / duration::ROW_OFF.as_secs_f64()).min(1.0));
    (along(since), 1.0 - along(since.saturating_sub(duration::ROW_CLOSE_DELAY)))
}

/// A row of a list: itself, or `since` it was taken out, on its way. It
/// slides off, then the list closes up. Its owner drops it once
/// [`ROW_LEAVES`] has passed; until then it takes no room at the end.
pub fn departing(
    id: impl Into<ElementId>,
    since: Option<Duration>,
    reduce: bool,
    row: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(since) = since else { return row.into_any_element() };
    let (off, tall) = if reduce { (1.0, 0.0) } else { departed(since) };
    if tall > 0.0 {
        window.request_animation_frame();
    }
    // Its own height, seen while it only slides.
    let height = window.use_keyed_state((id.into(), "height"), cx, |_, _| None::<f32>);
    let known = *height.read(cx);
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
    let slot = match known {
        Some(height) if tall < 1.0 => slot
            .h(gpui::px(height * tall as f32))
            .child(row.absolute().top_0().left(pt((merlin_theme::motion::ROW_OFF_REACH * off) as f32)).w_full()),
        _ if tall <= 0.0 => slot.h_0(),
        _ => slot.child(row),
    };
    Ghost::new(true, slot).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_slides_off_before_its_list_closes_up() {
        assert_eq!(departed(Duration::ZERO), (0.0, 1.0));
        let (off, tall) = departed(duration::ROW_CLOSE_DELAY);
        assert!(off > 0.5 && tall == 1.0, "{off} {tall}");
        assert_eq!(departed(ROW_LEAVES), (1.0, 0.0));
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

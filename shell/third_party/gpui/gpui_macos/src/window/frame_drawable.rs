//! Drawables for frames drawn outside a display link's update.
//!
//! `nextDrawable` blocks while every drawable is in flight, so it runs with
//! the window's lock released: AppKit hit testing and other callbacks only try
//! the lock and would otherwise fail for as long as it blocks.

use super::{MacWindowState, renderer::Renderer};
use objc2::{Message, class, msg_send, rc::Retained, runtime::ProtocolObject};
use objc2_quartz_core::CAMetalDrawable;
use parking_lot::Mutex;

pub(super) type Drawable = Retained<ProtocolObject<dyn CAMetalDrawable>>;

/// What a frame drawn outside a display link's update draws into.
pub(super) enum FrameDrawable {
    /// A display link supplies the drawable, or the renderer has no layer.
    Supplied,
    /// A drawable taken from the layer with the lock released.
    Acquired(Drawable),
    /// The layer had no drawable to give.
    Unavailable,
}

/// Runs `prepare` with `state` locked and then `acquire` with it unlocked.
/// Returns `None` when `prepare` does.
pub(super) fn with_unlocked<S, L, R>(
    state: &Mutex<S>,
    prepare: impl FnOnce(&mut S) -> Option<L>,
    acquire: impl FnOnce(L) -> R,
) -> Option<R> {
    let prepared = prepare(&mut state.lock())?;
    Some(acquire(prepared))
}

// Core Animation may still own the drawable on screen. Pending transaction
// presents need this thread to release theirs, so never block it waiting
// for the last slot. Delivery requests another frame after presenting.
fn can_acquire(pending: usize, in_callback: bool, maximum: impl FnOnce() -> usize) -> bool {
    pending == 0 || (!in_callback && pending < maximum().saturating_sub(1))
}

enum DrawableNeed {
    Supplied,
    Unavailable,
    Acquire(Retained<objc2_quartz_core::CAMetalLayer>),
}

pub(super) fn next_drawable(window_state: &Mutex<MacWindowState>) -> FrameDrawable {
    let need = {
        let state = window_state.lock();
        if state.renderer.is_display_link_attached() {
            DrawableNeed::Supplied
        } else if let Some(layer) = state.renderer.layer() {
            if can_acquire(state.deferred_presents.len(), state.in_frame_callback, || layer.maximumDrawableCount()) {
                DrawableNeed::Acquire(layer.retain())
            } else {
                DrawableNeed::Unavailable
            }
        } else {
            DrawableNeed::Supplied
        }
    };
    match need {
        DrawableNeed::Supplied => FrameDrawable::Supplied,
        DrawableNeed::Unavailable => FrameDrawable::Unavailable,
        DrawableNeed::Acquire(layer) => match layer.nextDrawable() {
            Some(drawable) => FrameDrawable::Acquired(drawable),
            None => FrameDrawable::Unavailable,
        },
    }
}

/// Draws `scene` into `drawable` the way a display link's frame would, then
/// leaves the renderer detached again.
pub(super) fn draw_into(renderer: &mut Renderer, drawable: Drawable, scene: &gpui::Scene) -> bool {
    renderer.set_display_link_attached(true);
    renderer.set_frame_drawable(Some(drawable));
    let drew = renderer.draw(scene).is_some();
    renderer.set_frame_drawable(None);
    renderer.set_display_link_attached(false);
    drew
}

/// Runs `f` in an explicit Core Animation transaction, so that a drawable
/// presented with the transaction and the layer changes made after it reach
/// the display together.
pub(super) fn in_transaction<R>(f: impl FnOnce() -> R) -> R {
    unsafe {
        let _: () = msg_send![class!(CATransaction), begin];
    }
    let result = f();
    unsafe {
        let _: () = msg_send![class!(CATransaction), commit];
    }
    result
}

pub(super) fn flush_transaction() {
    unsafe {
        let _: () = msg_send![class!(CATransaction), flush];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_transactions_leave_room_for_the_displayed_frame() {
        assert!(can_acquire(0, true, || unreachable!()));
        assert!(can_acquire(0, false, || unreachable!()));
        assert!(!can_acquire(1, true, || unreachable!()));
        assert!(!can_acquire(1, false, || 2));
        assert!(can_acquire(1, false, || 3));
        assert!(!can_acquire(2, false, || 3));
        assert!(!can_acquire(3, false, || 3));
    }

    #[test]
    fn the_drawable_is_acquired_with_the_lock_released() {
        let state = Mutex::new(1);
        let acquired = with_unlocked(
            &state,
            |value| {
                *value += 1;
                Some(*value)
            },
            |prepared| {
                assert!(
                    state.try_lock().is_some(),
                    "acquiring must not hold the lock"
                );
                prepared * 10
            },
        );
        assert_eq!(acquired, Some(20));
    }

    #[test]
    fn nothing_is_acquired_when_preparation_declines() {
        let state = Mutex::new(());
        let acquired = with_unlocked(&state, |_| None::<()>, |_| unreachable!());
        assert_eq!(acquired, None);
    }
}

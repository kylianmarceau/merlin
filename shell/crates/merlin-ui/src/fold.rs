//! Content that unrolls from under its heading and rolls back up: a list
//! that folds away, or options that open where they are asked for.

use gpui::{AnyElement, App, ElementId, Window, canvas, div, prelude::*};
use merlin_theme::motion::{curve, duration};

use crate::motion::use_tween;
use crate::style::pt;

/// `content` while it is open, or on its way. Closed it isn't built at all.
/// What is under it moves with its foot; at rest it takes whatever height
/// it has. One already open when first drawn is simply there.
pub fn fold(
    id: impl Into<ElementId>,
    open: bool,
    reduce: bool,
    window: &mut Window,
    cx: &mut App,
    content: impl FnOnce(&mut Window, &mut App) -> AnyElement,
) -> Option<AnyElement> {
    let id = id.into();
    let height = window.use_keyed_state((id.clone(), "height"), cx, |_, _| 0f32);
    let known = *height.read(cx) > 0.0;
    // It starts once its height is known, a frame after it is first built.
    let target = if open && (known || reduce) { 1.0 } else { 0.0 };
    let first = window.use_keyed_state((id.clone(), "first"), cx, |_, _| true);
    let there = first.update(cx, |first, _| std::mem::take(first)) && open;
    if there {
        height.update(cx, |height, _| *height = 1.0);
    }
    let shown = use_tween(id, if there { 1.0 } else { target }, duration::SLOW, curve::GLIDE, reduce, window, cx) as f32;
    if !open && shown <= 0.0 {
        return None;
    }
    if open && !known && !there {
        window.request_animation_frame();
    }
    let tall = *height.read(cx) * shown;
    let measure = canvas(
        move |bounds, _, cx| {
            let now = f32::from(bounds.size.height);
            if *height.read(cx) != now {
                height.update(cx, |height, _| *height = now);
            }
        },
        |_, (), _, _| {},
    );
    let whole = div().relative().child(content(window, cx)).child(measure.absolute().inset_0());
    if open && shown >= 1.0 {
        return Some(whole.into_any_element());
    }
    Some(
        div()
            .relative()
            .flex_none()
            .w_full()
            .h(pt(tall))
            .overflow_hidden()
            .opacity(shown.clamp(0.0, 1.0))
            .child(whole.absolute().bottom_0().left_0().right_0())
            .into_any_element(),
    )
}

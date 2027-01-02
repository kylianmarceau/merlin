//! Picking several rows of a list: a row's icon gives way to a ring as the
//! row is pointed at, the ring fills once it is picked, and a wash of the
//! accent lies behind it. The washes of rows that touch grow into one.

use std::rc::Rc;

use gpui::{
    AnyElement, App, DispatchPhase, ElementId, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Point, Role as AxRole,
    SharedString, Window, canvas, div, prelude::*,
};
use merlin_theme::motion::lists::pick as motion;
use merlin_theme::tokens::lists as shape;
use merlin_theme::{Role, Theme};

use crate::glyph::{tick, tick_at};
use crate::icon::IconSize;
use crate::motion::{use_since, use_spring};
use crate::style::{Radius, Tokens, color, pt};

/// Given whether everything from the row pressed last is wanted.
pub type OnPick = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// What a row's icon becomes.
pub struct PickMark {
    pub id: ElementId,
    /// "Pick The Hay Wain".
    pub label: SharedString,
    pub icon: AnyElement,
    pub picked: bool,
    /// The ring is there to be pressed: the row is pointed at, say.
    pub offered: bool,
    pub on_pick: OnPick,
}

impl std::fmt::Debug for PickMark {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PickMark").field("id", &self.id).field("picked", &self.picked).finish_non_exhaustive()
    }
}

/// How a mark `turned` so far from icon to ring looks: how strongly each
/// shows and how large it is.
fn turning(turned: f64) -> ((f32, f32), (f32, f32)) {
    let icon = (1.0 - turned * motion::ICON_GOES).clamp(0.0, 1.0);
    let ring = (turned * motion::ICON_GOES - motion::RING_LATE).clamp(0.0, 1.0);
    let shrinks = 1.0 - motion::ICON_SHRINKS * turned.clamp(0.0, 1.0);
    let grows = motion::RING_FROM + (1.0 - motion::RING_FROM) * turned;
    ((icon as f32, shrinks as f32), (ring as f32, grows as f32))
}

/// The mark, which takes up no more room than the icon.
pub fn pick_mark(mark: PickMark, theme: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let PickMark { id, label, icon, picked, offered, on_pick } = mark;
    let reduce = theme.reduce_motion;
    let part = |name: &'static str| ElementId::from((id.clone(), name));
    let on = |is: bool| f64::from(u8::from(is));
    let turned = use_spring(part("turn"), motion::ring(), on(picked || offered), reduce, window, cx);
    let full = use_spring(part("disc"), motion::disc(), on(picked), reduce, window, cx);
    let since = use_since(part("tick"), picked, true, window, cx);
    let (drawn, ticking) = match since {
        Some(since) if picked => tick_at(since, reduce),
        _ => (on(picked), false),
    };
    if ticking {
        window.request_animation_frame();
    }
    let ((icon_shown, icon_size), (ring_shown, ring_size)) = turning(turned);
    let out = -(shape::RING_PRESS - shape::RING) / 2.0;
    let ring = (ring_shown > 0.0).then(|| {
        div().absolute().inset_0().flex().items_center().justify_center().opacity(ring_shown).child(
            div()
                .relative()
                .flex_none()
                .size(pt(shape::RING))
                .scale(ring_size.max(0.0))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_full()
                        .border(pt(shape::RING_LINE))
                        .border_color(color(theme.colors.get(Role::TextSecondary))),
                )
                .when(full > 0.0, |ring| {
                    ring.child(div().absolute().inset_0().rounded_full().fill(Role::Accent, theme).scale(full.max(0.0) as f32))
                })
                .when(picked, |ring| {
                    ring.child(div().absolute().inset_0().flex().items_center().justify_center().child(tick(
                        drawn,
                        IconSize::Tiny,
                        Role::TextOnAccent,
                        theme,
                    )))
                }),
        )
    });
    let (press, ask) = (on_pick.clone(), on_pick);
    div()
        .id(id)
        .role(AxRole::CheckBox)
        .aria_label(label)
        .aria_toggled(if picked { gpui::Toggled::True } else { gpui::Toggled::False })
        .relative()
        .flex_none()
        .size(pt(shape::RING_PRESS))
        .m(pt(out))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            // The row under it isn't opened.
            cx.stop_propagation();
            window.prevent_default();
            press(event.modifiers.shift, window, cx);
        })
        .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| ask(false, window, cx))
        .child(div().flex_none().opacity(icon_shown).scale(icon_size).child(icon))
        .children(ring)
        .into_any_element()
}

/// How far in from its list's sides a row's plate is, and its corners.
#[derive(Clone, Copy, Debug)]
pub struct RowEdge {
    pub inset: f32,
    pub round: Radius,
}

impl Default for RowEdge {
    fn default() -> Self {
        Self { inset: 0.0, round: Radius::Row }
    }
}

/// The wash behind a picked row, which goes before what the row holds.
/// `above` and `below` are whether those next to it are picked too.
#[allow(clippy::too_many_arguments, reason = "the row's state, each part read once")]
pub fn pick_wash(
    id: impl Into<ElementId>,
    picked: bool,
    (above, below): (bool, bool),
    edge: RowEdge,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let (id, reduce) = (id.into(), theme.reduce_motion);
    let on = |is: bool| f64::from(u8::from(is));
    let shown = use_spring((id.clone(), "wash"), motion::wash(), on(picked), reduce, window, cx).clamp(0.0, 1.0) as f32;
    let apart = |with: f64| (1.0 - with.clamp(0.0, 1.0)) as f32;
    let top = apart(use_spring((id.clone(), "above"), motion::joins(), on(picked && above), reduce, window, cx));
    let bottom = apart(use_spring((id, "below"), motion::joins(), on(picked && below), reduce, window, cx));
    if shown <= 0.0 {
        return None;
    }
    let round = edge.round.value();
    let gap = shape::PICKED_GAP / 2.0;
    let ink = theme.colors.get(Role::Accent).with_alpha(motion::WASH);
    Some(
        div()
            .absolute()
            .left(pt(edge.inset))
            .right(pt(edge.inset))
            .top(pt(gap * top))
            .bottom(pt(gap * bottom))
            .rounded_t(pt(round * top))
            .rounded_b(pt(round * bottom))
            .bg(color(ink))
            .opacity(shown)
            .into_any_element(),
    )
}

/// Once for the whole list while rows are being drawn over: hears where the
/// pointer is, and the button let go.
pub fn stroke_ends(
    on_move: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static,
    on_end: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let on_end = Rc::new(on_end);
    canvas(
        |_, _, _| {},
        move |_, (), window, _| {
            let lost = on_end.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                // Let go where the window couldn't see it.
                if event.dragging() { on_move(event.position, window, cx) } else { lost(window, cx) }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    on_end(window, cx);
                }
            });
        },
    )
    .absolute()
    .size_0()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_has_gone_before_the_ring_is_there() {
        assert_eq!(turning(0.0), ((1.0, 1.0), (0.0, 0.55)));
        let ((icon, _), (ring, _)) = turning(0.625);
        assert!(icon < 1e-6 && ring > 0.6);
        let (_, (ring, size)) = turning(1.0);
        assert_eq!((ring, size), (1.0, 1.0));
        // A little past its place the ring is only a little larger.
        assert!(turning(1.1).1.1 > 1.0 && turning(1.1).0.0 == 0.0);
    }
}

//! A bar that comes up at the foot of a list: what can be done to the rows
//! picked there, then what was done and whether it can be undone. It fits
//! itself to what it says, and goes back down with it.

use std::time::{Duration, Instant};

use gpui::{AnyElement, App, ElementId, Window, div, prelude::*};
use merlin_theme::Role;
use merlin_theme::chrome::GlassRole;
use merlin_theme::motion::lists::bar as motion;
use merlin_theme::tokens::lists as shape;

use crate::aside::{Manner, Saying};
use crate::glide::natural_width;
use crate::leaving::Ghost;
use crate::motion::SpringValue;
use crate::style::{Radius, pt, theme};
use crate::surface::{Elevation, Panel};

const MANNER: Manner = Manner {
    leaves: motion::GOES,
    fades: motion::GOES,
    after: Duration::ZERO,
    arrives: motion::COMES,
    from: 0.0,
    widens: motion::width,
    folds: motion::width,
};

#[derive(Debug)]
struct Bar<T> {
    saying: Saying<T>,
    rise: SpringValue,
    /// What it says, or said last on its way down.
    says: Option<(u64, T)>,
}

/// The bar, over the foot of the box it is put in, which has to clip what
/// goes past it. `says` comes with a number that tells one thing it says
/// from the next; its words may change while it says it. `draw` draws that.
/// It can only be pressed while it says something. `on_look` hears the
/// pointer come over it, and go.
#[allow(clippy::too_many_arguments, reason = "what it says, how that is drawn, and who listens")]
pub fn foot_bar<T: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    label: &'static str,
    says: Option<(u64, T)>,
    on_look: impl Fn(bool, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
    draw: impl Fn(&T, u64, &mut Window, &mut App) -> AnyElement,
) -> Option<AnyElement> {
    let theme = theme(cx);
    let (id, reduce, now) = (id.into(), theme.reduce_motion, Instant::now());
    let state = window.use_keyed_state((id.clone(), "bar"), cx, |_, _| Bar {
        saying: Saying::new(MANNER, now),
        rise: SpringValue::at(motion::rises(), 0.0),
        says: None,
    });
    let up = says.is_some();
    let shown = says.or_else(|| state.read(cx).says.clone())?;
    let face = |says: &T, key: u64, window: &mut Window, cx: &mut App| {
        div()
            .h(pt(shape::BAR))
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(shape::BAR_GAP))
            .pl(pt(shape::BAR_LEFT))
            .pr(pt(shape::BAR_RIGHT))
            .child(draw(says, key, window, cx))
    };
    let wanted = window
        .with_element_namespace("foot-bar-measure", |window| {
            let words = face(&shown.1, shown.0, window, cx);
            natural_width(div().flex().child(words), window, cx)
        })
        .max(shape::BAR_LEAST);
    let (faces, width, rise, moving) = state.update(cx, |bar, _| {
        if bar.says.is_none() {
            bar.saying.open(shown.clone(), wanted, now);
        } else {
            bar.saying.say(Some(shown.clone()), reduce, now);
        }
        bar.says = Some(shown.clone());
        let to = f64::from(u8::from(up));
        if reduce {
            bar.rise.jump(to)
        } else {
            bar.rise.aim(to)
        }
        let rise = bar.rise.tick(now) as f32;
        let width = bar.saying.widen(wanted, reduce, now);
        let moving = bar.rise.moving() || bar.saying.moving(reduce, now);
        if !up && !bar.rise.moving() {
            bar.says = None;
        }
        (bar.saying.faces(reduce, now), width, rise, moving)
    });
    if moving {
        window.request_animation_frame();
    }
    if !up && !moving {
        return None;
    }
    let words = faces.into_iter().map(|seen| {
        let words = face(&seen.says, seen.key, window, cx);
        let place = div().absolute().inset_0().flex().justify_center().opacity(seen.strength).child(words);
        Ghost::new(seen.going, place).into_any_element()
    });
    let plate = Panel::new()
        .glass(GlassRole::Popover)
        .fill(Role::SurfacePopoverSolid)
        .radius(Radius::Pill)
        .elevation(Elevation::Menu)
        .w(pt(width))
        .h(pt(shape::BAR))
        .relative()
        .overflow_hidden()
        .children(words.collect::<Vec<_>>());
    let bar = div()
        .id(id)
        .role(gpui::Role::Toolbar)
        .aria_label(label)
        .flex_none()
        .relative()
        .top(pt(shape::BAR_RISES * (1.0 - rise)))
        .occlude()
        .on_hover(move |over, window, cx| on_look(*over, window, cx))
        .child(plate);
    Some(
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(pt(shape::BAR_FOOT))
            .flex()
            .justify_center()
            .child(Ghost::new(!up, bar))
            .into_any_element(),
    )
}

//! A list that is still loading: its rows have their places from the start,
//! grey bars stand for their words, and one light crosses them all. As the
//! rows arrive each bar stretches to its words and gives way to them.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, App, Bounds, ElementId, Pixels, Window, canvas, div, fill, prelude::*};
use merlin_theme::motion::waiting::rows as motion;
use merlin_theme::motion::{Curve, curve, spring};
use merlin_theme::tokens::waiting as shape;
use merlin_theme::{Role, Theme};

use crate::motion::use_since;
use crate::style::{Tokens, color, pt, theme};

/// The light that crosses a list, and the list it crosses.
#[derive(Clone, Debug)]
pub struct ListLight {
    list: Rc<Cell<Bounds<Pixels>>>,
    /// How far through its round it is, 0 to 1; still with Reduce Motion.
    round: Option<f64>,
}

impl ListLight {
    /// The light as it is now. Another frame follows while it moves.
    pub fn now(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Self {
        let id = id.into();
        let list =
            window.use_keyed_state((id.clone(), "list"), cx, |_, _| Rc::new(Cell::new(Bounds::default()))).read(cx).clone();
        let since = use_since((id, "light"), (), false, window, cx).unwrap_or_default();
        let still = theme(cx).reduce_motion;
        if !still {
            window.request_animation_frame();
        }
        Self { list, round: (!still).then(|| (since.as_secs_f64() / motion::ROUND.as_secs_f64()).fract()) }
    }

    /// Put in the list it crosses, to fill it.
    pub fn frame(&self) -> impl IntoElement + use<> {
        let list = self.list.clone();
        canvas(move |bounds, _, _| list.set(bounds), |_, (), _, _| {}).absolute().inset_0()
    }

    /// How strong it is on something at `bounds`. It leans: what is further
    /// down is lit a little later.
    fn on(&self, bounds: Bounds<Pixels>) -> f32 {
        let Some(round) = self.round else { return motion::REST as f32 };
        let list = self.list.get();
        let (x, y) = (bounds.center().x - list.left(), bounds.center().y - list.top());
        let (wide, tall) = (f32::from(list.size.width), f32::from(list.size.height));
        let reach = shape::LIGHT;
        let place = -reach + (wide + tall * shape::LIGHT_LEANS + 2.0 * reach) * round as f32;
        let far = (f32::from(x) + f32::from(y) * shape::LIGHT_LEANS - place).abs() / reach;
        motion::REST as f32 + (1.0 - motion::REST as f32) * (1.0 - far).max(0.0)
    }
}

/// A bar that stands for words, `width` by `height`.
pub fn bone(width: f32, height: f32, light: &ListLight, theme: &Theme) -> impl IntoElement + use<> {
    let (ink, light) = (theme.colors.get(Role::FillTrack), light.clone());
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let ink = ink.with_alpha(ink.a * light.on(bounds));
            window.paint_quad(fill(bounds, color(ink)).corner_radii(bounds.size.height / 2.0));
        },
    )
    .flex_none()
    .w(pt(width))
    .h(pt(height))
}

/// A bar that stands for a line of words, `width` wide.
pub fn bar(width: f32, light: &ListLight, theme: &Theme) -> AnyElement {
    bone(width, shape::BAR, light, theme).into_any_element()
}

/// A row that has only just arrived where a bar stood, and how long ago.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arriving(Option<Duration>);

/// A list's first rows arrive one after another, each this long after the
/// one before, and only so many of them.
const NEXT: Duration = merlin_theme::motion::duration::FRAME.saturating_mul(3);
const ROWS: u32 = 14;

impl Arriving {
    /// It is there, as it will stay.
    pub const SETTLED: Self = Self(None);

    /// Row `index` of a list whose rows came `since`.
    pub fn row(index: usize, since: Option<Duration>, reduce: bool) -> Self {
        let Some(since) = since.filter(|_| !reduce) else { return Self::SETTLED };
        let own = since.saturating_sub(NEXT * u32::try_from(index).unwrap_or(ROWS).min(ROWS));
        Self(Some(own).filter(|own| *own < motion::SETTLES))
    }

    /// Another frame follows.
    pub fn moving(self) -> bool {
        self.0.is_some()
    }

    /// How bright what stood there is: as at rest until the row's turn
    /// comes, then as under the light.
    fn lit(since: Duration) -> f32 {
        let along = (since.as_secs_f64() / motion::LIT.as_secs_f64()).min(1.0);
        (motion::REST + (1.0 - motion::REST) * along) as f32
    }

    fn crossed(since: Duration) -> f32 {
        Curve::Bezier(0.45, 0.0, 0.55, 1.0).ease((since.as_secs_f64() / motion::CROSS.as_secs_f64()).min(1.0)) as f32
    }

    /// `words`, which are `own` points wide, where a bar `stood` wide was.
    pub fn words(self, words: AnyElement, own: f32, stood: f32, theme: &Theme) -> AnyElement {
        let Some(since) = self.0 else { return words };
        let seen = Self::crossed(since);
        let wide = motion::width().sample(f64::from(stood), f64::from(own), 0.0, since.as_secs_f64()).0.max(0.0) as f32;
        let bar = div().absolute().left_0().top_0().bottom_0().w(pt(wide)).max_w_full().flex().items_center();
        let bar = bar.opacity((1.0 - seen) * Self::lit(since));
        div()
            .relative()
            .min_w_0()
            .child(div().min_w_0().opacity(seen).child(words))
            .when(seen < 1.0, |row| {
                row.child(bar.child(div().w_full().h(pt(shape::BAR)).rounded_full().fill(Role::FillTrack, theme)))
            })
            .into_any_element()
    }

    /// Its icon, popping in where a dot stood.
    pub fn icon(self, icon: AnyElement, theme: &Theme) -> AnyElement {
        let Some(since) = self.0 else { return icon };
        let size = spring::pop().sample(motion::ICON_FROM, 1.0, 0.0, since.as_secs_f64()).0;
        let left = 1.0 - curve::MOVE.ease((since.as_secs_f64() / motion::DOT_FADES.as_secs_f64()).min(1.0)) as f32;
        let dot = div().absolute().inset_0().rounded_full().fill(Role::FillTrack, theme).opacity(left * Self::lit(since));
        div()
            .relative()
            .flex_none()
            .when(left > 0.0, |place| place.child(dot))
            .child(div().flex_none().opacity(Self::crossed(since)).scale(size as f32).child(icon))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};

    use super::*;

    #[test]
    fn rows_arrive_one_after_another_and_then_are_only_rows() {
        let at = |index, ms| Arriving::row(index, Some(Duration::from_millis(ms)), false);
        assert!(at(0, 10).0 > at(3, 10).0 && at(40, 900).0.is_some() == at(ROWS as usize, 900).0.is_some());
        assert_eq!(at(0, 5000), Arriving::SETTLED);
        assert_eq!(Arriving::row(0, None, false), Arriving::SETTLED);
        assert_eq!(Arriving::row(0, Some(Duration::ZERO), true), Arriving::SETTLED, "at once with Reduce Motion");
    }

    #[test]
    fn the_light_reaches_what_is_further_down_later() {
        let list = Rc::new(Cell::new(Bounds::new(point(pt(0.0), pt(0.0)), size(pt(600.0), pt(300.0)))));
        let bar = |y: f32| Bounds::new(point(pt(100.0), pt(y)), size(pt(80.0), pt(8.0)));
        let brightest = |y: f32| {
            let lit = |step: u32| ListLight { list: list.clone(), round: Some(f64::from(step) / 200.0) }.on(bar(y));
            (0..200).max_by(|a, b| lit(*a).total_cmp(&lit(*b))).unwrap()
        };
        assert!(brightest(200.0) > brightest(10.0));
        let still = ListLight { list, round: None };
        assert_eq!(still.on(bar(10.0)), motion::REST as f32);
    }
}

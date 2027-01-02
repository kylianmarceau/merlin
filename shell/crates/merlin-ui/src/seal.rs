//! The seal of a big moment: it pops in turning, and then its tick draws.

use std::f32::consts::PI;
use std::time::Duration;

use gpui::{AnyElement, PathBuilder, Window, canvas, div, point, prelude::*};
use merlin_theme::chrome::ink_on;
use merlin_theme::motion::{curve, marks::seal as motion, spring};
use merlin_theme::tokens::marks as shape;
use merlin_theme::{Role, Theme};

use crate::glyph::tick_ink;
use crate::style::{color, pt};

/// Its size, how far back it is turned in radians, and how much of its tick
/// is drawn `since` it came; and whether that goes on.
fn stands(since: Duration) -> (f32, f32, f64, bool) {
    let (size, speed) = spring::pop().sample(0.0, 1.0, 0.0, since.as_secs_f64());
    let drawn = since.saturating_sub(motion::TICK_AFTER).as_secs_f64() / motion::TICK.as_secs_f64();
    let turn = (1.0 - size) * -motion::TURNS.to_radians();
    let still = (1.0 - size).abs() < 1e-3 && speed.abs() < 1e-2;
    (size.max(0.0) as f32, turn as f32, curve::SLIDE.ease(drawn.min(1.0)), drawn < 1.0 || !still)
}

/// The seal, `points` across, `since` it came. Without that it just is there.
pub fn seal(since: Option<Duration>, points: f32, theme: &Theme, window: &mut Window) -> AnyElement {
    let (size, turn, drawn, moving) = since.map_or((1.0, 0.0, 1.0, false), stands);
    if moving {
        window.request_animation_frame();
    }
    let ground = theme.colors.get(Role::TextSuccess);
    let plate = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let unit = bounds.size.width / shape::SEAL_UNITS;
            let corner = |index: usize| {
                let out = if index.is_multiple_of(2) { shape::SEAL_OUT } else { shape::SEAL_IN };
                let round = index as f32 * PI / shape::SEAL_WAVES as f32;
                bounds.center() + point(unit * (out * round.sin()), unit * (-out * round.cos()))
            };
            let between = |index: usize| (corner(index) + corner(index + 1)) * 0.5;
            let mut path = PathBuilder::fill();
            path.move_to(between(0));
            for index in 1..=2 * shape::SEAL_WAVES {
                path.curve_to(between(index), corner(index));
            }
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, color(ground));
            }
        },
    );
    let tick = points * shape::SEAL_TICK / shape::SEAL_UNITS;
    div()
        .flex_none()
        .relative()
        .size(pt(points))
        .scale(size)
        .rotate(gpui::Radians(turn))
        .child(plate.absolute().inset_0())
        .child(div().absolute().inset_0().flex().items_center().justify_center().child(tick_ink(
            drawn,
            tick,
            ink_on(ground, theme),
        )))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_from_nothing_and_settles_with_its_tick() {
        let (size, turn, drawn, moving) = stands(Duration::ZERO);
        assert_eq!((size, drawn, moving), (0.0, 0.0, true));
        assert!(turn < 0.0);
        assert_eq!(stands(motion::TICK_AFTER).2, 0.0, "the tick waits for it");
        let (size, turn, drawn, moving) = stands(Duration::from_secs(3));
        assert!((size - 1.0).abs() < 1e-3 && turn.abs() < 1e-3);
        assert_eq!((drawn, moving), (1.0, false));
    }
}

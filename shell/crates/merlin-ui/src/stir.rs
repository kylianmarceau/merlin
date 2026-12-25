//! What an icon does as the pointer reaches it: one small move of its own.
//! A gear turns, books lean, a plus spins, an arrow sets off the way it
//! points. The button around it stays where it is.

use gpui::{AnyElement, App, ElementId, SharedString, Window, div, prelude::*};
use merlin_theme::motion::spring;
use merlin_theme::{Role, Theme};

use crate::icon::{IconSize, IconWeight, icon, turned_icon};
use crate::motion::use_spring;
use crate::style::pt;

/// Where an icon is from its rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stir {
    /// Whole turns, clockwise.
    pub turn: f32,
    /// Points right and down.
    pub shift: (f32, f32),
    /// How much larger, 0 for its own size.
    pub grow: f32,
}

impl Stir {
    /// Turned by `turns`.
    pub const fn turned(turns: f32) -> Self {
        Self { turn: turns, shift: (0.0, 0.0), grow: 0.0 }
    }

    const fn moved(x: f32, y: f32) -> Self {
        Self { turn: 0.0, shift: (x, y), grow: 0.0 }
    }

    const fn grown(by: f32) -> Self {
        Self { turn: 0.0, shift: (0.0, 0.0), grow: by }
    }

    /// This much of it.
    pub fn times(self, by: f32) -> Self {
        Self { turn: self.turn * by, shift: (self.shift.0 * by, self.shift.1 * by), grow: self.grow * by }
    }

    /// Both at once.
    pub fn and(self, other: Self) -> Self {
        Self {
            turn: self.turn + other.turn,
            shift: (self.shift.0 + other.shift.0, self.shift.1 + other.shift.1),
            grow: self.grow + other.grow,
        }
    }

    /// `symbol`'s move with the pointer on it; none for one that only says
    /// something, or that a crowded row repeats (×).
    pub fn of(symbol: &str) -> Option<Self> {
        Some(match symbol {
            "gearshape" => Self::turned(1.0 / 6.0),
            "plus" => Self::turned(0.25),
            "arrow.clockwise" => Self::turned(1.0 / 9.0),
            "safari" => Self::turned(1.0 / 8.0),
            "books.vertical" => Self { turn: -0.025, shift: (0.0, -0.5), grow: 0.0 },
            "trash" => Self { turn: -0.02, shift: (0.0, -0.5), grow: 0.0 },
            "puzzlepiece" | "shippingbox" => Self { turn: 7.0 / 360.0, shift: (1.0, -1.5), grow: 0.0 },
            "bookmark" | "bookmark.fill" => Self { turn: 0.0, shift: (0.0, -1.0), grow: 0.12 },
            "link" | "square.on.square" => Self::moved(1.0, -1.0),
            "chevron.left" => Self::moved(-2.0, 0.0),
            "chevron.right" => Self::moved(2.0, 0.0),
            "sidebar.left" => Self::moved(-1.5, 0.0),
            "rectangle.topthird.inset.filled" => Self::moved(0.0, -1.5),
            "command" | "ellipsis" | "speaker.wave.2.fill" | "speaker.slash.fill" => Self::grown(0.1),
            _ => return None,
        })
    }
}

/// `symbol`'s move as the pointer comes (`over`) and goes, on the pop spring.
pub fn use_stir(id: impl Into<ElementId>, symbol: &str, over: bool, reduce: bool, window: &mut Window, cx: &mut App) -> Stir {
    let Some(whole) = Stir::of(symbol) else { return Stir::default() };
    let shown = use_spring((id.into(), "stir"), spring::pop(), if over { 1.0 } else { 0.0 }, reduce, window, cx);
    whole.times(shown as f32)
}

/// [`icon`] where its move has it.
#[allow(clippy::too_many_arguments, reason = "an icon's look, and where it is")]
pub fn stirred_icon(
    symbol: impl Into<SharedString>,
    tone: Role,
    size: IconSize,
    weight: IconWeight,
    stir: Stir,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let glyph = if stir.turn == 0.0 {
        icon(symbol, tone, size, weight, theme, window, cx).into_any_element()
    } else {
        turned_icon(symbol, tone, size, weight, stir.turn, theme, window, cx).into_any_element()
    };
    if stir.shift == (0.0, 0.0) && stir.grow == 0.0 {
        return glyph;
    }
    div()
        .relative()
        .left(pt(stir.shift.0))
        .top(pt(stir.shift.1))
        .when(stir.grow != 0.0, |glyph| glyph.scale(1.0 + stir.grow))
        .child(glyph)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_moves_its_own_way_and_comes_all_the_way_back() {
        assert_eq!(Stir::of("xmark"), None);
        let (back, forward) = (Stir::of("chevron.left").unwrap(), Stir::of("chevron.right").unwrap());
        assert_eq!(back.shift.0, -forward.shift.0, "each sets off the way it points");
        assert_eq!(back.times(0.0).and(Stir::default()), Stir::default());
        assert_eq!(Stir::turned(0.25).and(Stir::turned(0.25)).turn, 0.5);
    }
}

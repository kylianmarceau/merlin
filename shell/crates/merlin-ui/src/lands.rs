//! A link opened behind the page lands in the tabs. A chip with its words
//! lifts off it, flies to the new tab, sideways first and then up, and folds
//! away into the tab's icon. The tab is there at once and opens meanwhile,
//! empty; its icon and title show as the chip arrives.

use std::time::Duration;

use gpui::{AnyElement, IntoElement, SharedString, Window, div, prelude::*};
use merlin_theme::motion::curve;
use merlin_theme::motion::passing::lands as motion;
use merlin_theme::tokens::telling as token;
use merlin_theme::{Role, Theme};

use crate::style::{Radius, TextVariant, Tokens, Weight, pt, text_width};
use crate::surface::{Elevation, Panel};

/// The chip on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chip {
    /// The middle of its icon.
    pub at: (f32, f32),
    pub width: f32,
    pub scale: f32,
    pub shown: f32,
    /// How much of its words shows.
    pub words: f32,
    /// How far along its flight it is, 0 to 1.
    pub along: f32,
}

/// Where the chip that left `from` is after `flown`; it is `width` wide as it
/// leaves. `None` once it has landed at `to`.
pub fn chip_at(flown: Duration, from: (f32, f32), to: (f32, f32), width: f32) -> Option<Chip> {
    if flown >= motion::LIFTS + motion::FLIES {
        return None;
    }
    let share = |of: Duration, length: Duration| (of.as_secs_f64() / length.as_secs_f64()).min(1.0);
    let up = curve::SLIDE.ease(share(flown, motion::LIFTS));
    let along = share(flown.saturating_sub(motion::LIFTS), motion::FLIES);
    let (folds, folded) = motion::FOLDS;
    let slim = curve::SINE_IN_OUT.ease(((along - folds) / (folded - folds)).clamp(0.0, 1.0));
    let mix = |from: f64, to: f64, t: f64| from + (to - from) * t;
    let (x, y) = (f64::from(from.0), f64::from(from.1) - f64::from(token::CHIP_LIFTS) * up);
    Some(Chip {
        at: (
            mix(x, f64::from(to.0), 1.0 - (1.0 - along).powf(motion::SIDEWAYS)) as f32,
            mix(y, f64::from(to.1), along.powf(motion::UPWARD)) as f32,
        ),
        width: mix(f64::from(width), f64::from(token::CHIP), slim) as f32,
        scale: (mix(motion::FROM_SCALE, 1.0, up) * mix(1.0, motion::LANDS_SCALE, along)) as f32,
        shown: up as f32,
        words: (1.0 - slim) as f32,
        along: along as f32,
    })
}

/// A new tab while its chip is in the air, and as it settles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrival {
    /// Its icon is there, its title this much.
    pub icon: f32,
    pub title: f32,
    /// How far down it has been knocked.
    pub dip: f32,
}

impl Arrival {
    /// A tab like any other.
    pub const REST: Self = Self { icon: 1.0, title: 1.0, dip: 0.0 };

    /// The tab `flown` after its chip set off; `None` once it rests.
    pub fn after(flown: Duration) -> Option<Self> {
        let Some(since) = flown.checked_sub(motion::LIFTS + motion::FLIES) else {
            return Some(Self { icon: 0.0, title: 0.0, dip: 0.0 });
        };
        let title = curve::SLIDE.ease((since.as_secs_f64() / motion::TITLE.as_secs_f64()).min(1.0));
        let dip = motion::dips().sample(0.0, 0.0, motion::DIP_SPEED, since.as_secs_f64()).0;
        (since < motion::SETTLED).then_some(Self { icon: 1.0, title: title as f32, dip: dip as f32 })
    }

    /// How far its title is from its place.
    pub fn title_shift(&self) -> f32 {
        -motion::TITLE_FROM * (1.0 - self.title)
    }
}

/// How wide a chip with `words` is before it folds.
pub fn chip_width(words: &SharedString, window: &Window) -> f32 {
    let room = token::CHIP_WORDS + text_width(words, TextVariant::Label, window).ceil() + token::CHIP_END;
    room.clamp(token::CHIP, token::CHIP_MOST)
}

/// The chip itself, over everything else.
pub fn chip(chip: &Chip, icon: impl IntoElement, words: SharedString, theme: &Theme) -> AnyElement {
    let (half, middle) = (token::CHIP / 2.0, chip.width / 2.0);
    // It grows about its icon, which a scale about its own middle would move.
    let left = chip.at.0 - middle - (half - middle) * chip.scale;
    div()
        .absolute()
        .left(pt(left))
        .top(pt(chip.at.1 - half))
        .w(pt(chip.width))
        .h(pt(token::CHIP))
        .opacity(chip.shown)
        .scale(chip.scale)
        .child(
            Panel::new()
                .fill(Role::SurfacePopoverSolid)
                .radius(Radius::Pill)
                .elevation(Elevation::Menu)
                .border(Some(Role::TabActiveBorder))
                .absolute()
                .inset_0(),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .overflow_hidden()
                .child(div().flex_none().w(pt(token::CHIP)).flex().justify_center().child(icon))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pl(pt(token::CHIP_WORDS - token::CHIP))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .opacity(chip.words)
                        .type_style(TextVariant::Label)
                        .weight(Weight::Medium)
                        .tone(Role::TextPrimary, theme)
                        .child(crate::fade::fade_text(words)),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: (f32, f32) = (400.0, 500.0);
    const TO: (f32, f32) = (200.0, 20.0);

    fn at(ms: u64) -> Option<Chip> {
        chip_at(Duration::from_millis(ms), FROM, TO, 160.0)
    }

    #[test]
    fn it_lifts_off_the_link_and_lands_on_the_icon() {
        let start = at(0).expect("it has just left");
        assert_eq!((start.at, start.shown, start.words, start.width), (FROM, 0.0, 1.0, 160.0));
        let lifted = at(90).expect("it is up");
        assert!((lifted.at.1 - (FROM.1 - token::CHIP_LIFTS)).abs() < 0.01 && lifted.at.0 == FROM.0);
        assert!(lifted.shown > 0.99 && (lifted.scale - 1.0).abs() < 0.01);
        let last = at(439).expect("nearly there");
        assert!((last.at.0 - TO.0).abs() < 0.1 && (last.at.1 - TO.1).abs() < 3.0);
        assert!(last.width == token::CHIP && last.words == 0.0);
        assert!(at(440).is_none());
    }

    #[test]
    fn it_goes_sideways_first_and_then_up() {
        let half = at(90 + 175).expect("half-way");
        let across = (half.at.0 - FROM.0) / (TO.0 - FROM.0);
        let upward = (half.at.1 - FROM.1) / (TO.1 - FROM.1);
        assert!(across > 0.75 && upward < 0.3, "{across} across, {upward} up");
    }

    #[test]
    fn its_tab_is_empty_until_it_lands_and_then_dips_two_points() {
        let after = |ms: u64| Arrival::after(Duration::from_millis(ms));
        assert_eq!(after(0), Some(Arrival { icon: 0.0, title: 0.0, dip: 0.0 }));
        assert_eq!(after(439).map(|tab| tab.icon), Some(0.0));
        let landed = after(440).expect("it has landed");
        assert_eq!((landed.icon, landed.title, landed.title_shift()), (1.0, 0.0, -motion::TITLE_FROM));
        let dips = (440..900).filter_map(after).map(|tab| tab.dip).fold(0.0f32, f32::max);
        assert!((1.8..2.2).contains(&dips), "it dips {dips}");
        assert_eq!(after(440 + 170).map(|tab| tab.title), Some(1.0));
        assert_eq!(after(2000), None);
    }
}

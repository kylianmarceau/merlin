//! What is wrong with something just typed, said where it was typed: a line
//! unfolds under the field, offers what would do instead when there is such a
//! thing, and folds away as soon as it is being put right.

use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, App, ElementId, Role as AxRole, SharedString, Window, canvas, div, prelude::*};
use merlin_theme::motion::telling::mistake as motion;
use merlin_theme::tokens::telling as shape;
use merlin_theme::{Role, Theme};

use crate::button::{Button, ButtonSize};
use crate::icon::{IconSize, IconWeight, icon};
use crate::motion::{use_latest, use_spring};
use crate::rows::RunAction;
use crate::style::{TextVariant, pt, text};

/// What is wrong, and what would do instead.
#[derive(Clone)]
pub struct Wrong {
    says: SharedString,
    instead: Option<(SharedString, RunAction)>,
}

impl std::fmt::Debug for Wrong {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let instead = self.instead.as_ref().map(|(label, _)| label);
        f.debug_struct("Wrong").field("says", &self.says).field("instead", &instead).finish()
    }
}

impl Wrong {
    pub fn new(says: impl Into<SharedString>) -> Self {
        Self { says: says.into(), instead: None }
    }

    /// A button after the words that puts it right.
    pub fn instead(mut self, label: impl Into<SharedString>, take: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.instead = Some((label.into(), Rc::new(take)));
        self
    }
}

/// The line itself, `inset` from both sides, or `None` once it has folded
/// away. What is under it moves with its foot.
pub fn mistake(
    id: impl Into<ElementId>,
    wrong: Option<Wrong>,
    inset: f32,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let id = id.into();
    let open = wrong.is_some();
    let said = use_latest((id.clone(), "said"), wrong, window, cx);
    let spring = motion::fold();
    let way = use_spring((id.clone(), "way"), spring, if open { 1.0 } else { 0.0 }, theme.reduce_motion, window, cx).max(0.0);
    let height = window.use_keyed_state((id.clone(), "height"), cx, |_, _| shape::MISTAKE);
    let said = said.filter(|_| open || way > 0.0)?;
    let tall = *height.read(cx);
    let (strength, late) = motion::WORDS_SHOW;
    let measure = canvas(
        move |bounds, _, cx| {
            let now = f32::from(bounds.size.height);
            if *height.read(cx) != now {
                height.update(cx, |height, _| *height = now);
            }
        },
        |_, (), _, _| {},
    );
    let take = said.instead.map(|(label, take)| {
        Button::new((id.clone(), "instead"), label).size(ButtonSize::Small).on_click(move |_, window, cx| take(window, cx))
    });
    let line = div()
        .id(id)
        .role(AxRole::Status)
        .aria_label(said.says.clone())
        .absolute()
        .left_0()
        .right_0()
        .top(pt((-motion::WORDS_FROM * (1.0 - way.min(1.0))) as f32))
        .min_h(pt(shape::MISTAKE))
        .px(pt(inset))
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(shape::MISTAKE_GAP))
        .opacity((way * strength + late).clamp(0.0, 1.0) as f32)
        .child(icon("exclamationmark.triangle", Role::TextDanger, IconSize::Small, IconWeight::Medium, theme, window, cx))
        .child(div().min_w_0().flex_shrink_1().child(text(said.says, TextVariant::Body, None, theme)))
        .children(take)
        .child(measure.absolute().inset_0());
    Some(div().relative().flex_none().w_full().h(pt(tall * way as f32)).overflow_hidden().child(line).into_any_element())
}

/// `to` typing itself in over `from`, `since` it began, and whether it is
/// all there.
pub fn typed(from: &str, to: &str, since: Duration, reduce: bool) -> (String, bool) {
    let way = if reduce { 1.0 } else { (since.as_secs_f64() / motion::TYPED.as_secs_f64()).min(1.0) };
    let (begin, all) = (from.chars().count() as f64, to.chars().count() as f64);
    let shown = (begin + (all - begin) * way).round() as usize;
    (to.chars().take(shown).collect(), way >= 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_types_itself_in_over_what_was_there() {
        let at = |ms| typed("Reading", "Reading 2", Duration::from_millis(ms), false);
        assert_eq!(at(0), ("Reading".to_owned(), false));
        assert_eq!(at(110), ("Reading ".to_owned(), false));
        assert_eq!(at(220), ("Reading 2".to_owned(), true));
        assert_eq!(typed("été", "été 2", Duration::ZERO, true), ("été 2".to_owned(), true));
    }
}

//! The space sliding with the fingers (`useSpaceSlide` and `SpaceHint` in
//! `tabs/Spaces.tsx`), as Arc's and Zen's do: two fingers sideways move the
//! space showing; let go past a quarter of the width (a quick flick counts)
//! and it slides out as the next one slides in, and past the last space a
//! new one is made. A space chosen any other way slides in a little from
//! its side. Where it goes is `merlin_state::spaces`' to say.

use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, ElementId, Entity, IntoElement, ParentElement, SharedString, Styled, Window, div, prelude::FluentBuilder,
};
use merlin_macos::system::{Haptic, haptic};
use merlin_state::space_menu::next_swatch;
use merlin_state::spaces::{SlideGo, SlideHint, slide_hint, swipe_end, swipe_offset};
use merlin_theme::Role;
use merlin_theme::motion::spring;
use merlin_theme::tokens::{geometry, space};
use merlin_ui::gesture::{Swipe, SwipePhase, swipe_area};
use merlin_ui::icon::IconSize;
use merlin_ui::motion::SpringValue;
use merlin_ui::style::{Radius, TextVariant, Tokens, pt, spoken, text, theme};

use crate::model::WindowModel;
use crate::prefs;
use crate::spaces::{space_icon, space_swatches};

/// One area's slide: where the space is, the hint at its edge, and a
/// swipe's space waiting until the one showing has slid out.
struct Slide {
    x: SpringValue,
    /// The last move the window made that this area slid for.
    seen: u64,
    hint: Option<SlideHint>,
    leaving: Option<SlideGo>,
    /// A swipe slides its own spaces in: a click's slide waits for it.
    swiping: bool,
}

/// What an area shows of its slide.
pub struct SlideView {
    pub x: f32,
    pub opacity: f32,
    hint: Option<SlideHint>,
}

fn go(model: &Entity<WindowModel>, to: SlideGo, cx: &mut App) {
    model.update(cx, |model, cx| match to {
        SlideGo::Switch { id, direction } => {
            model.with_spaces(cx, |manager, facts| manager.switch_to(facts, &id, Some(direction)));
        }
        SlideGo::Create => {
            let theme = next_swatch(&prefs::get(cx).spaces, &space_swatches(&theme(cx)));
            model.with_spaces(cx, |manager, facts| manager.create(facts, None, theme, None));
        }
    });
}

/// Hears two-finger swipes over `child`, an area `width` wide whose space
/// slides: `child` is drawn by `draw` with the slide's offset and opacity.
pub fn space_slide(
    id: &'static str,
    model: &Entity<WindowModel>,
    width: f32,
    enabled: bool,
    draw: impl FnOnce(&SlideView, &mut Window, &mut App) -> AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let reduce = theme(cx).reduce_motion;
    let moved = model.read(cx).state().space_move;
    let state = window.use_keyed_state(ElementId::from(id), cx, |_, _| Slide {
        x: SpringValue::at(spring::space(), 0.0),
        seen: moved.map_or(0, |m| m.serial),
        hint: None,
        leaving: None,
        swiping: false,
    });
    let width = f64::from(width.max(0.0));
    let (x, hint, arrived, moving) = state.update(cx, |slide, _| {
        if let Some(moved) = moved.filter(|m| m.serial != slide.seen) {
            slide.seen = moved.serial;
            if !slide.swiping && !reduce {
                slide.x.jump(f64::from(moved.direction) * f64::from(geometry::SPACE_SLIDE));
                slide.x.aim(0.0);
            }
        }
        let x = slide.x.tick(Instant::now());
        // Out of sight: the next space comes in from the other side.
        let arrived = (!slide.x.moving()).then(|| slide.leaving.take()).flatten();
        if let Some(to) = &arrived {
            slide.x.jump(f64::from(to.direction()) * width);
            slide.x.aim(0.0);
        }
        if slide.leaving.is_none() && arrived.is_none() && !slide.x.moving() {
            slide.swiping = false;
        }
        (x, slide.hint.clone(), arrived, slide.x.moving())
    });
    if moving || arrived.is_some() {
        window.request_animation_frame();
    }
    if let Some(to) = arrived {
        let model = model.clone();
        window.defer(cx, move |_, cx| go(&model, to, cx));
    }
    let span = width.max(1.0);
    let view = SlideView { x: x as f32, opacity: (1.0 - (x.abs() / span)).clamp(0.0, 1.0) as f32, hint };
    // Clip only during a slide. At rest the joined tab's ears must extend
    // past the lane to meet the toolbar.
    let child = div()
        .relative()
        .size_full()
        .when(view.x != 0.0, |slide| slide.overflow_hidden())
        .child(draw(&view, window, cx))
        .children(space_hint(&view, width as f32, window, cx));
    let (slide, model) = (state.clone(), model.clone());
    let on_swipe = Rc::new(move |swipe: Swipe, window: &mut Window, cx: &mut App| {
        let spaces = prefs::get(cx).spaces.clone();
        let Some(active) = model.read(cx).state().active_space.clone() else { return };
        let Some(index) = spaces.iter().position(|s| s.id == active) else { return };
        if width <= 0.0 {
            return;
        }
        let dx = f64::from(swipe.dx);
        let to = slide.update(cx, |slide, _| match swipe.phase {
            SwipePhase::Begin | SwipePhase::Move => {
                slide.x.jump(swipe_offset(dx, index, spaces.len(), width));
                slide.hint = slide_hint(dx, &spaces, index);
                None
            }
            SwipePhase::End | SwipePhase::Cancel => {
                slide.hint = None;
                let to = if swipe.phase == SwipePhase::End {
                    swipe_end(dx, f64::from(swipe.velocity), width, &spaces, index)
                } else {
                    None
                };
                let Some(to) = to else {
                    slide.x.aim(0.0);
                    return None;
                };
                if reduce {
                    slide.x.jump(0.0);
                    return Some(to);
                }
                slide.swiping = true;
                slide.x.aim(-f64::from(to.direction()) * width);
                slide.leaving = Some(to);
                None
            }
        });
        if swipe.phase == SwipePhase::End && (to.is_some() || slide.read(cx).leaving.is_some()) {
            haptic(Haptic::Alignment);
        }
        if let Some(to) = to {
            go(&model, to, cx);
        }
        window.refresh();
    });
    swipe_area(SharedString::from(format!("{id}-swipe")), enabled, on_swipe, child, window, cx)
}

/// Where the fingers are taking the space: the next one's name at the edge
/// it comes from, or New Space past the last.
fn space_hint(view: &SlideView, width: f32, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let hint = view.hint.as_ref()?;
    if width <= 0.0 {
        return None;
    }
    let theme = theme(cx);
    let reach = width * 0.25;
    let shown = if hint.side > 0 { -view.x / reach } else { view.x / reach }.clamp(0.0, 1.0);
    let name = hint.space.as_ref().map_or_else(|| "New Space".to_owned(), |s| s.name.clone());
    let icon = hint.space.as_ref().map_or("plus", |s| s.icon.as_str()).to_owned();
    let pill = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::XS))
        .h(pt(geometry::SPACE_BUTTON))
        .max_w(pt((width - 2.0 * space::XS).max(0.0)))
        .px(pt(space::SM))
        .radius(Radius::Pill)
        .fill(Role::TabActive, &theme)
        .border(pt(geometry::HAIRLINE))
        .border_color(merlin_ui::style::color(theme.colors.get(Role::TabActiveBorder)))
        .child(space_icon(&icon, Role::IconSecondary, IconSize::Small, &theme, window, cx))
        .child(spoken(
            text(name.clone(), TextVariant::Caption, Some(Role::TextSecondary), &theme).min_w_0().truncate(),
            "space-hint",
            name,
        ));
    Some(
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .flex()
            .items_center()
            .opacity(shown)
            .when(hint.side > 0, |hint| hint.right(pt(space::XS)))
            .when(hint.side < 0, |hint| hint.left(pt(space::XS)))
            .child(pill)
            .into_any_element(),
    )
}

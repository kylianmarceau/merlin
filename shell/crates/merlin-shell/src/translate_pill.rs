//! Over the top of a page in a language the person doesn't read: what it is
//! in, with the button that translates it. While that is done its line shows
//! how far it is, and afterwards the same pill shows the original again.

use gpui::{AnyElement, App, Entity, IntoElement, ParentElement, SharedString, Styled, Window, div, prelude::*, relative};
use merlin_state::store::AnchorName;
use merlin_state::translation::{Phase, Translation};
use merlin_theme::chrome::{GlassRole, panel_theme};
use merlin_theme::motion::{curve, duration};
use merlin_theme::tokens::translate_pill as token;
use merlin_theme::{Role, Theme};
use merlin_ui::button::{Button, ButtonSize, ButtonVariant, IconButton, IconButtonSize};
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::motion::{use_shown, use_tween};
use merlin_ui::style::{Radius, Space, TextVariant, ThemeScope, Tokens, Weight, color, pt, text, theme};
use merlin_ui::surface::{Elevation, Level, Panel, layer};
use merlin_ui::tooltip::{TooltipSpec, forget_tooltip};

use crate::model::WindowModel;

/// The pill, or `None` when there is nothing to say of the page in front.
pub fn translate_pill(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let theme = panel_theme(&theme(cx));
    let (page, shown) = {
        let model = model.read(cx);
        (model.state().anchors.get(&AnchorName::Page).copied()?, model.translation().filter(|page| !page.closed).cloned())
    };
    let coming = shown.is_some();
    // A button leaves from under a pointer that rests on it, with its tip.
    let working = shown.as_ref().map(Translation::working);
    for (button, here) in [
        ("translate-stop", working == Some(true)),
        ("translate-more", working == Some(false)),
        ("translate-close", working == Some(false)),
    ] {
        if !here {
            forget_tooltip(button, window, cx);
        }
    }
    let lengths = (duration::DROP_IN, duration::FAST);
    let (shown, there) = use_shown("translate-pill", shown, lengths, curve::GLIDE, theme.reduce_motion, window, cx)?;
    // It comes down into place, but only fades as it goes.
    let above = if coming { token::DROP * (1.0 - there as f32) } else { 0.0 };
    let pill = pill(model, &shown, page.width as f32 >= token::ROOM_FOR_WORDS, &theme, window, cx);
    let place = div()
        .absolute()
        .left(pt(page.x as f32 + Space::Md.value()))
        .top(pt(page.y as f32 + token::UNDER - above))
        .w(pt((page.width as f32 - 2.0 * Space::Md.value()).max(0.0)))
        .flex()
        .flex_row()
        .justify_center()
        .child(pill.opacity(there as f32));
    Some(layer(Level::Activity, ThemeScope::new(theme, place)).into_any_element())
}

fn pill(
    model: &Entity<WindowModel>,
    page: &Translation,
    roomy: bool,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<gpui::Div> {
    let act = |work: fn(&mut WindowModel, &mut gpui::Context<WindowModel>)| {
        let model = model.clone();
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| model.update(cx, work)
    };
    let round = |id: &'static str, label: &'static str, symbol: &'static str| {
        IconButton::new(id, label, symbol).size(IconButtonSize::Small).radius(Radius::Pill).tip(Some(TooltipSpec::new(label)))
    };
    let words = SharedString::from(page.said());
    let mut content = Vec::new();
    if roomy || page.working() {
        let mark = icon("translate", Role::TextPrimary, IconSize::Regular, IconWeight::Medium, theme, window, cx);
        content.push(mark.into_any_element());
    }
    let said = text(words.clone(), TextVariant::Body, None, theme).weight(Weight::Medium).truncate();
    content.push(div().min_w_0().flex_shrink_1().mr(pt(token::APART)).child(said).into_any_element());
    if page.working() {
        content.push(round("translate-stop", "Stop", "xmark").on_click(act(WindowModel::show_original)).into_any_element());
    } else {
        let button = match page.phase {
            Phase::Done => Button::new("translate-undo", "Show original").on_click(act(WindowModel::show_original)),
            Phase::Failed(_) => {
                Button::new("translate-again", "Try again").on_click(act(|model, cx| model.translate_page(None, cx)))
            }
            _ => Button::new("translate-go", "Translate")
                .variant(ButtonVariant::Accent)
                .on_click(act(|model, cx| model.translate_page(None, cx))),
        };
        content.push(button.size(ButtonSize::Small).into_any_element());
        let options = model.clone();
        let more = round("translate-more", "Translation options", "chevron.down");
        content.push(more.on_click(move |_, _, cx| crate::translate::options(&options, cx)).into_any_element());
        content.push(round("translate-close", "Close", "xmark").on_click(act(WindowModel::close_translation)).into_any_element());
    }
    let line = page.progress().map(|share| {
        let share = use_tween("translate-line", f64::from(share), duration::GROW, curve::GLIDE, theme.reduce_motion, window, cx);
        div().absolute().left(pt(token::HEIGHT / 2.0)).right(pt(token::HEIGHT / 2.0)).bottom_0().h(pt(token::LINE)).child(
            div().h_full().w(relative(share as f32)).rounded(pt(token::LINE / 2.0)).bg(color(theme.colors.get(Role::Accent))),
        )
    });
    div().id("translate-pill").role(gpui::Role::Status).aria_label(words).max_w_full().occlude().child(
        Panel::new()
            .glass(GlassRole::Popover)
            .fill(Role::SurfacePopoverSolid)
            .radius(Radius::Pill)
            .elevation(Elevation::Menu)
            .max_w_full()
            .h(pt(token::HEIGHT))
            .pl(pt(token::LEAD))
            .pr(pt(token::END))
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(token::GAP))
            .children(content)
            .children(line),
    )
}

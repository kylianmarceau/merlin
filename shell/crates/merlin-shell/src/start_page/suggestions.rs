//! The page owns the list's appearance. Chromium still decides its order,
//! default item and destination, including when a result switches tabs.

use gpui::{
    AnyElement, App, Bounds, Div, Entity, Keystroke, Modifiers, Role, ScrollHandle, Window, canvas, div, fill, linear_color_stop,
    linear_gradient, point, prelude::*, relative, rgb, rgba, size,
};
use merlin_protocol::{Suggestion, SuggestionKind};
use merlin_state::format::display_host;
use merlin_state::omnibox::{current_suggestions, suggestion_detail};
use merlin_state::prefs::NewTabDesign::{self, Echo, Keycap, Merlin98, Signal};
use merlin_theme::motion::{duration, new_tab::GLIDE};
use merlin_theme::space_tint::SpaceTint;
use merlin_theme::tokens::{
    font, geometry, merlin98 as retro,
    new_tab::{self, results as t},
    opacity, space,
};
use merlin_theme::{Mode, Rgba};
use merlin_ui::enter_choice::{ChoiceLook, enter_choice};
use merlin_ui::icon::{IconWeight, icon_ink};
use merlin_ui::motion::{use_eased, use_tween};
use merlin_ui::style::{Tokens, Weight, color, pt, theme};
use merlin_ui::surface::shadow_of;

use super::{keycap, merlin98};
use crate::model::WindowModel;
use crate::search_field::{SearchField, kind_icon};

/// Only the numbered design uses Option+number. Leave other key chords
/// and any number with no matching row to the editor.
pub(super) fn key_index(key: &Keystroke) -> Option<usize> {
    if key.modifiers != Modifiers::alt() || key.key.len() != 1 {
        return None;
    }
    key.key.parse::<usize>().ok()?.checked_sub(1)
}

struct Layout {
    design: NewTabDesign,
    mode: Mode,
    tint: SpaceTint,
    compact: bool,
    step: f32,
    inset: f32,
    gap: f32,
    title: f32,
    detail: f32,
    visible: usize,
}

impl Layout {
    fn new(design: NewTabDesign, mode: Mode, tint: SpaceTint, width: f32, height: f32) -> Self {
        let compact = if design == Merlin98 { retro::layout(width).globe_scale < 1. } else { width < new_tab::COMPACT_WIDTH };
        let title = if compact { font::size::CALLOUT } else { font::size::TITLE };
        let small = if width < new_tab::COMPACT_WIDTH - space::XL { font::size::CAPTION } else { font::size::BODY };
        // Reserve the bottom of the field and the list's surrounding trim.
        // On short pages only the results scroll when navigating the list.
        let (step, inset, gap, title, detail, trim) = match design {
            Echo => (
                t::STEP,
                if compact { t::INSET } else { t::GUTTER },
                if compact { t::RADIUS } else { t::GAP },
                title,
                small,
                new_tab::echo::HEIGHT / 2. + 2. * t::INSET,
            ),
            Keycap => (
                t::KEY_STEP,
                if compact { space::XS } else { t::INSET },
                if compact { space::MD } else { t::KEY_GAP },
                if compact { title } else { t::KEY_SIZE },
                small,
                keycap::height(width) / 2. + t::TRAY_GAP + 2. * t::RADIUS,
            ),
            Merlin98 => {
                let pad = if compact { t::INSET } else { space::MD };
                (
                    if compact { t::RETRO_COMPACT } else { t::RETRO_STEP },
                    pad,
                    pad,
                    if compact { font::size::INPUT } else { font::size::HEADLINE },
                    if compact { font::size::TITLE } else { font::size::INPUT },
                    retro::layout(width).height - retro::search_center(width) + font::size::INPUT,
                )
            }
            Signal => (
                t::STEP,
                if compact { space::HAIR } else { space::SM },
                if compact { space::SM } else { t::KEY_GAP },
                title,
                small.min(font::size::LABEL),
                new_tab::signal::HEIGHT / 2. + space::MD + 2. * t::GUTTER,
            ),
        };
        let available = height - new_tab::field_center(height) - trim - space::LG;
        let visible = ((available / step).floor() as usize).max(2);
        Self { design, mode, tint, compact, step, inset, gap, title, detail, visible }
    }

    #[allow(clippy::too_many_arguments, reason = "a row's facts, each read once")]
    fn row(
        &self,
        item: &Suggestion,
        index: usize,
        active: bool,
        still: bool,
        again: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui::Stateful<Div> {
        let title = if item.title.is_empty() { &item.url } else { &item.title };
        let detail = suggestion_detail(item, &display_host(&item.url));
        let label = detail.as_ref().map_or_else(|| title.clone(), |detail| format!("{title}, {detail}"));
        let mut row = div()
            .id(("start-row", index))
            .role(Role::MenuItem)
            .aria_label(label)
            .aria_selected(active)
            .relative()
            .flex_none()
            .h(pt(self.step))
            .flex()
            .items_center()
            .px(pt(self.inset))
            .gap(pt(self.gap))
            .when(self.design != Merlin98, |row| row.cursor_pointer());
        let (ink, secondary) = match self.design {
            Echo => {
                let colors = new_tab::echo::colors(self.mode, self.tint);
                let symbol = if active { colors.accent } else { colors.symbol };
                row = row.child(icon_ink(kind_icon(item.kind), symbol, t::LOUPE, IconWeight::Regular, window, cx));
                if active { (colors.active, colors.accent) } else { (colors.text, colors.detail) }
            }
            Keycap => {
                let colors = new_tab::keycap::colors(self.mode, self.tint);
                let travel = use_eased(("start-key", index), active, still, window, cx);
                row = row.child(number_key(index, active, travel as f32, &colors));
                (if active { colors.active } else { colors.text }, colors.detail)
            }
            Merlin98 => {
                let colors = retro::colors(self.mode, self.tint);
                row = row
                    .when(active, |row| {
                        row.bg(color(colors.selected)).child(
                            div()
                                .absolute()
                                .inset(pt(geometry::HAIRLINE))
                                .border(pt(geometry::HAIRLINE))
                                .border_color(color(retro::WHITE))
                                .border_dashed(),
                        )
                    })
                    .child(merlin98::suggestion_icon(item.kind, self.compact));
                if active { (retro::WHITE, retro::WHITE) } else { (colors.ink, colors.detail) }
            }
            Signal => {
                let colors = new_tab::signal::colors(self.mode, self.tint);
                let accent = Rgba::hex(colors.page.caret);
                row = row.font_family(font::MONO).child(cursor(active, colors));
                if active { (accent, accent) } else { (colors.text, colors.detail) }
            }
        };
        let text = |value: String, size, ink| {
            div().min_w_0().truncate().text_color(color(ink)).text_size(pt(size)).line_height(pt(size + space::XS)).child(value)
        };
        let title = text(title.clone(), self.title, ink)
            .when(self.design == Keycap, |title| title.weight(Weight::Medium))
            .when(self.design != Keycap, |title| title.flex_1());
        if active && item.kind == SuggestionKind::Tab {
            let look = ChoiceLook::new(secondary).narrow(self.compact).square(self.design == Merlin98);
            let choice = enter_choice(format!("start-{index}-enter"), look, again, &theme(cx), window, cx);
            return row.child(title.flex_1()).child(choice);
        }
        let detail = detail.filter(|_| item.kind != SuggestionKind::Search || !matches!(self.design, Echo | Merlin98));
        row.child(title).children(detail.map(|value| {
            let inline = self.design == Keycap;
            let value = if inline { format!("·  {value}") } else { value };
            text(value, self.detail, secondary).flex_none().max_w(relative(0.43)).when(inline, |detail| detail.ml(pt(-space::XS)))
        }))
    }

    fn panel(&self, list: impl IntoElement, reveal: f32) -> AnyElement {
        let panel = div()
            .relative()
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .opacity(reveal)
            .when(matches!(self.design, Keycap | Signal), |panel| panel.top(pt(space::XS * (reveal - 1.))));
        match self.design {
            Echo => panel.p(pt(t::INSET)).child(
                div()
                    .absolute()
                    .top_0()
                    .left(pt(new_tab::echo::INSET))
                    .right(pt(new_tab::echo::INSET))
                    .h(pt(geometry::HAIRLINE))
                    .bg(rgba(new_tab::echo::colors(self.mode, self.tint).rule)),
            ),
            Keycap => {
                let colors = new_tab::keycap::colors(self.mode, self.tint);
                panel
                    .mt(pt(t::TRAY_GAP))
                    .px(pt(if self.compact { space::MD } else { t::TRAY_GAP }))
                    .py(pt(t::RADIUS))
                    .rounded(pt(t::TRAY_RADIUS))
                    .bg(gradient(95., colors.tray))
                    .border_t(pt(geometry::HAIRLINE))
                    .border_color(color(colors.rim))
                    .shadow(
                        [shadow_of(t::KEY_SHADOW, colors.edge, false), shadow_of(t::TRAY_SHADOW, Rgba::BLACK, false)].concat(),
                    )
            }
            Merlin98 => {
                let colors = retro::colors(self.mode, self.tint);
                panel.p(pt(space::XS)).child(merlin98::bevel(colors.inset(), colors.field))
            }
            Signal => {
                let line = new_tab::signal::colors(self.mode, self.tint).line;
                panel
                    .max_w(pt(new_tab::signal::RESULT_WIDTH))
                    .mt(pt(space::MD))
                    .py(pt(t::GUTTER))
                    .child(rule(line).absolute().top_0())
                    .child(rule(line).absolute().bottom_0())
            }
        }
        .child(list)
        .into_any_element()
    }
}

fn gradient(degrees: f32, [a, b]: [u32; 2]) -> gpui::Background {
    linear_gradient(degrees, linear_color_stop(rgb(a), 0.), linear_color_stop(rgb(b), 1.))
}

fn number_key(index: usize, active: bool, travel: f32, colors: &new_tab::keycap::Colors) -> Div {
    let (face, base, ink) =
        if active { (colors.action, colors.action_base, Rgba::WHITE) } else { (colors.face, colors.base, colors.digit) };
    div()
        .flex_none()
        .relative()
        .w(pt(t::KEY_WIDTH))
        .h(pt(space::XL))
        .top(pt(geometry::HAIRLINE * travel - space::HAIR))
        .rounded(pt(t::KEY_RADIUS))
        .border(pt(geometry::HAIRLINE))
        .border_color(color(base))
        .bg(gradient(160., face))
        .shadow(shadow_of(t::KEY_SHADOW, base, false))
        .flex()
        .items_center()
        .justify_center()
        .text_size(pt(font::size::BODY))
        .line_height(pt(font::line::BODY))
        .text_color(color(ink))
        .weight(Weight::Medium)
        .child((index + 1).to_string())
}

fn cursor(active: bool, colors: new_tab::signal::Colors) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let center = bounds.center();
            let mut dot = |x: f32, y: f32, d: f32, ink| {
                let side = pt(d);
                let origin = center + point(pt(x * space::XS - d / 2.), pt(y * space::XS - d / 2.));
                window.paint_quad(fill(Bounds::new(origin, size(side, side)), rgb(ink)).corner_radii(side / 2.));
            };
            if active {
                for x in -1i32..=1 {
                    let depth = 1 - x;
                    for y in -depth..=depth {
                        dot(x as f32, y as f32, t::LED_SIZE, colors.page.caret);
                    }
                }
            } else {
                dot(0., 0., space::XS, colors.dot);
            }
        },
    )
    .flex_none()
    .w(pt(t::GUTTER))
    .h(pt(font::line::TITLE))
}

fn rule(ink: u32) -> impl IntoElement + Styled {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let side = pt(space::HAIR);
            for x in 0..(f32::from(bounds.size.width) / t::LED_PITCH) as usize {
                let origin = bounds.origin + point(pt(x as f32 * t::LED_PITCH + space::HAIR), pt(0.));
                window.paint_quad(fill(Bounds::new(origin, size(side, side)), rgb(ink)).corner_radii(side / 2.));
            }
        },
    )
    .w_full()
    .h(pt(space::HAIR))
}

#[allow(clippy::too_many_arguments, reason = "the list's facts, each read once")]
pub(super) fn render(
    search: &SearchField,
    model: &Entity<WindowModel>,
    design: NewTabDesign,
    tint: SpaceTint,
    (width, height): (f32, f32),
    still: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let omnibox = model.read(cx).state().omnibox.clone();
    let rows = search.results("start", omnibox.as_ref(), window, cx);
    let shown = !rows.items.is_empty();
    let reveal = use_eased("start-results-open", shown, !shown || still || design == Merlin98, window, cx);
    if !shown {
        return None;
    }
    let omnibox = omnibox.as_ref()?;
    let layout = Layout::new(design, theme(cx).mode, tint, width, height);
    let mut list = div()
        .id("start-suggestions")
        .role(Role::Menu)
        .aria_label("Suggestions")
        .relative()
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .when(rows.stale, |list| list.opacity(opacity::DISABLED));
    let glide = design == Echo && rows.selected >= 0;
    if glide {
        let position = use_tween("echo-result", rows.selected as f64, duration::BASE, GLIDE, still, window, cx);
        list = list.child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(pt(position as f32 * layout.step))
                .h(pt(layout.step))
                .rounded(pt(t::RADIUS))
                .bg(gradient(103., new_tab::echo::colors(layout.mode, layout.tint).highlight)),
        );
    }
    if rows.items.len() > layout.visible {
        let state = window.use_keyed_state("start-results-scroll", cx, |_, _| (ScrollHandle::new(), None));
        let scroll = state.update(cx, |(handle, previous), _| {
            let key = (rows.selected, layout.visible, glide);
            if *previous != Some(key) {
                handle.scroll_to_item(rows.selected.max(0) as usize + usize::from(glide));
                *previous = Some(key);
            }
            handle.clone()
        });
        list = list.h(pt(layout.step * layout.visible as f32)).track_scroll(&scroll).overflow_y_scroll();
    }
    for (index, item) in rows.items.iter().enumerate() {
        let active = rows.selected == index as isize;
        let again = {
            let (model, query, pending) = (model.clone(), omnibox.query_id.clone(), rows.pending);
            move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                model.update(cx, |model, cx| {
                    if !pending && model.state().omnibox.as_ref().is_some_and(|o| o.query_id == query) {
                        model.open_suggestion(index, true, true, cx);
                    }
                });
            }
        };
        let row = layout.row(item, index, active, still, again, window, cx).aria_disabled(rows.pending);
        list = list.child(row.when(!rows.pending, |row| {
            let hover = model.clone();
            let open = model.clone();
            let query = omnibox.query_id.clone();
            let click_query = query.clone();
            row.on_mouse_move(move |event, _, cx| {
                if active || event.dragging() {
                    return;
                }
                hover.update(cx, |model, cx| {
                    let current = model.state().omnibox.as_ref();
                    if current.is_some_and(|o| o.query_id == query && o.selected != index as isize)
                        && index < current_suggestions(current).len()
                    {
                        model.update_state(cx, |s| {
                            if let Some(o) = &mut s.omnibox {
                                o.selected = index as isize;
                            }
                        });
                    }
                });
            })
            .on_click(move |_, _, cx| {
                open.update(cx, |model, cx| {
                    if model.state().omnibox.as_ref().is_some_and(|o| o.query_id == click_query) {
                        model.open_suggestion(index, false, false, cx);
                    }
                });
            })
        }));
    }
    Some(layout.panel(list, reveal as f32))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_option_and_a_positive_digit_address_a_key() {
        let key = |value: &str, modifiers| key_index(&Keystroke { key: value.into(), modifiers, ..Default::default() });
        assert_eq!(key("1", Modifiers::alt()), Some(0));
        assert_eq!(key("8", Modifiers::alt()), Some(7));
        assert_eq!(key("0", Modifiers::alt()), None);
        assert_eq!(key("1", Modifiers::default()), None);
        assert_eq!(key("1", Modifiers { shift: true, ..Modifiers::alt() }), None);
    }

    #[test]
    fn short_windows_scroll_the_results_instead_of_moving_the_field() {
        for design in [Echo, Keycap, Merlin98, Signal] {
            assert_eq!(Layout::new(design, Mode::Dark, SpaceTint::GREY, 320., 240.).visible, 2);
            assert!(Layout::new(design, Mode::Light, SpaceTint::GREY, 560., 900.).visible >= 8);
        }
    }
}

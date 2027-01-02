//! Echo: Merlin's tulip in all the Space's colours, coming out of a field of
//! glass that opens into the panel the address field has: the suggestions
//! are in it, and the flower's foot shows through.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Entity, Focusable, PathBuilder, Pixels, Role as AxRole, Window, canvas, div, point, prelude::*, rgb,
};
use merlin_theme::chrome::{GlassRole, page_field_theme};
use merlin_theme::motion::{curve, duration};
use merlin_theme::tokens::{
    address_panel, font,
    new_tab::{echo as token, field_center, tulip},
    space,
};
use merlin_theme::{Mode, Role, Theme};
use merlin_ui::address_panel::{RowShape, row_list};
use merlin_ui::blend_picture::blend_page;
use merlin_ui::bloom::Pose;
use merlin_ui::field::FieldInk;
use merlin_ui::field_light::field_light;
use merlin_ui::motion::use_tween;
use merlin_ui::painted_tulip::{Canvas, Flower};
use merlin_ui::press::Interaction;
use merlin_ui::style::{TextVariant, ThemeScope, color, pt, theme};
use merlin_ui::surface::{Elevation, PopoverSurface, shadow_of};
use merlin_ui::worn::Dress;

use super::Lit;
use crate::model::WindowModel;
use crate::search_field::SearchField;
use crate::suggestions::{Around, Listed, PanelList};

const MARK: &str = "echo-tulip";

/// The field's middle, from the top of the page's column: the flower is over it.
pub(super) const BASELINE: f32 = token::HEIGHT / 2.;

/// How the field is drawn, and what is in it.
pub(super) struct Look {
    /// The system's glass, which only lets through what other views of the
    /// system's show (`page_under_glass`). A clear painted field without.
    glass: bool,
    colors: token::Colors,
    theme: Theme,
}

impl Look {
    pub fn of(dress: &Dress, private: bool, window: &Window, cx: &App) -> Self {
        let theme = theme(cx);
        let glass = theme.glass.on && window.composites_liquid_glass();
        let colors = token::colors(theme.mode, dress.tint);
        let hue = theme.glass.workspace_color.filter(|_| !private);
        Self { glass, colors, theme: page_field_theme(&theme, glass, hue, &colors) }
    }

    /// The editor's inks: on glass the panel's own, with the page's caret.
    pub fn ink(&self, page: FieldInk) -> FieldInk {
        if !self.glass {
            return page;
        }
        let role = |role| color(self.theme.colors.get(role));
        FieldInk { text: role(Role::TextPrimary), placeholder: role(Role::TextSecondary), ..page }
    }
}

/// The flower on a page `height` tall, as it stands this frame. All of it is
/// drawn if the field is `glass`, down to its foot behind that.
fn flower(height: f32, pose: &Pose, dress: &Dress, lit: Lit, mode: Mode, glass: bool) -> Flower {
    let mark = (height * 0.12).clamp(token::MARK_MIN, token::MARK_MAX);
    let tall = mark * token::MARK_SIZE;
    let shown = (tall * (1. - token::MARK_TUCK) + token::MARK_ROOM).round();
    let behind = if glass { token::BEHIND } else { 0. };
    // The light under it is the one round the field, where it starts.
    let glow = lit.light.map_or(0., |light| light.at(0.).clamp(0., 1.));
    Flower {
        tall,
        width: mark.round() * 2.,
        height: shown + behind,
        foot: shown + tall * (token::MARK_TUCK + token::MARK_SINK * pose.sunk),
        behind: if glass { token::SEEN + behind } else { 0. },
        open: pose.open,
        below: pose.below,
        lean: pose.lean,
        paints: std::array::from_fn(|i| tulip::paint(mode, i, pose.hues[i])),
        lamp: tulip::lamp(dress.ramp[0]),
        lit: glow * tulip::lit(mode),
        cast: tulip::cast(mode, dress.ramp[0]),
    }
}

fn prompt(ink: u32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, (), window, _| {
            let p = |x, y| bounds.origin + point(pt(x), pt(y));
            let mut path = PathBuilder::stroke(pt(token::STROKE));
            if let gpui::PathStyle::Stroke(style) = &mut path.style {
                style.line_cap = gpui::LineCap::Round;
                style.line_join = gpui::LineJoin::Round;
            }
            path.move_to(p(3., 5.));
            path.line_to(p(9., 11.));
            path.line_to(p(3., 17.));
            path.move_to(p(11., 17.));
            path.line_to(p(19., 17.));
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(ink));
            }
        },
    )
    .size(pt(token::PROMPT))
    .flex_none()
}

fn rows() -> RowShape {
    RowShape::new(token::ICON, token::TEXT, token::ROW, TextVariant::Callout)
}

/// How tall the list may be on a page `height` tall: whole rows, at least
/// two of them. The field stays where it is, and the rest scroll.
fn room(height: f32) -> f32 {
    let shape = rows();
    let free = height - field_center(height) - token::HEIGHT / 2. - address_panel::FOOT - space::LG;
    shape.list(((free / shape.step()).floor() as usize).max(2))
}

/// The page's column, and what goes under the page for the glass to see.
#[allow(clippy::too_many_arguments, reason = "the editor and results share one continuous surface")]
pub(super) fn render(
    search: &SearchField,
    model: &Entity<WindowModel>,
    tab: &str,
    look: &Look,
    dress: &Dress,
    (tulip, pose): (&mut Canvas, &Pose),
    lit: Lit,
    height: f32,
    window: &mut Window,
    cx: &mut App,
) -> (AnyElement, Option<AnyElement>) {
    let Look { glass, colors, theme } = look;
    let (glass, mode, reduce) = (*glass, theme.mode, theme.reduce_motion);
    let flower = flower(height, pose, dress, lit, mode, glass);
    let field = &search.field;
    let focus = field.focus_handle(cx);
    // It opens to the pointer and leans that way, so the page is drawn again
    // as the pointer moves. A mouse event has no current view to ask a frame of.
    let page = window.current_view();
    let place = place(window, cx);
    let behind = if glass { token::BEHIND } else { 0. };
    let (press, tall) = ((flower.width / 2. * token::MARK_PRESS).round(), flower.height - behind - token::MARK_ROOM);
    let painted = tulip.flower(flower, cx);
    // Where the glass is to see it: known once the page has been laid out,
    // which all of it is before any of it is painted.
    let seen_at = Rc::new(Cell::new(None::<Bounds<Pixels>>));
    let under = tulip.behind_glass(&dress.blend, mode, lit.here, seen_at.clone()).map(IntoElement::into_any_element);
    let mark = div()
        .id(MARK)
        .relative()
        .flex_none()
        .w(pt(press))
        .h(pt(tall))
        .on_mouse_move(move |_, _, cx| cx.notify(page))
        .on_click({
            let focus = focus.clone();
            move |_, window, cx| window.focus(&focus, cx)
        })
        .child(
            canvas(move |bounds: Bounds<Pixels>, _, cx| place.update(cx, |place, _| *place = Some(bounds)), |_, _, _, _| {})
                .absolute()
                .size_full(),
        )
        .child(
            div()
                .absolute()
                .bottom(pt(-behind))
                .left(pt((press - flower.width) / 2.))
                .child(
                    canvas(move |bounds: Bounds<Pixels>, _, _| seen_at.set(Some(bounds)), |_, _, _, _| {}).absolute().size_full(),
                )
                .child(painted),
        );
    let mark = Interaction::of(&MARK.into(), window, cx).watch_hover(mark);
    // The field's edge cuts it off: it comes out from behind.
    let mark = div()
        .absolute()
        .top(pt(-tall))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .when(glass, |mark| mark.opacity(lit.here))
        .child(mark);

    // What its list was doing is one tab's own.
    let own = gpui::SharedString::from(format!("echo-{tab}"));
    let (list, typing) = window.with_element_namespace(own, |window| {
        let omnibox = model.read(cx).state().omnibox.clone();
        let found = search.results("start", omnibox.as_ref(), window, cx);
        let listed = Listed {
            items: found.items.to_vec(),
            typed: omnibox.as_ref().map(|omnibox| omnibox.text.clone()).unwrap_or_default(),
            selected: usize::try_from(found.selected).ok(),
            pending: found.pending,
            stale: found.stale,
        };
        let list = PanelList::new(listed, Some(&Around { shape: rows(), room: room(height), leaving: false }), window, cx);
        let typing = if search.typing() { 1. } else { 0. };
        (list, use_tween("echo-lead", typing, duration::GROW, curve::ENTER, reduce, window, cx) as f32)
    });
    let ink = theme.colors.get(Role::IconSecondary);
    // The prompt, and once something is typed the icon of what it opens.
    let lead = |shown: f32, icon: AnyElement| {
        let from = token::LEAD_FROM;
        div()
            .absolute()
            .left_0()
            .top_0()
            .w(pt(token::LEAD))
            .h(pt(token::HEIGHT))
            .flex()
            .items_center()
            .justify_center()
            .opacity(shown)
            .child(div().scale(from + (1. - from) * shown).child(icon))
    };
    let prompt = (typing < 1.).then(|| lead(1. - typing, prompt(colors.page.caret).into_any_element()));
    let icon = (typing > 0.).then(|| lead(typing, list.lead(Some(model), (address_panel::LEAD, ink), window, cx)));
    let opener = model.clone();
    let on_open = move |&(index, command): &(usize, bool), _: &mut Window, cx: &mut App| {
        opener.update(cx, |model, cx| model.open_suggestion(index, command, command, cx));
    };
    let results = list.rows(Some(model), rows(), (token::GLYPH, ink), on_open, window, cx);
    let bar = div()
        .id("echo-search")
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .h(pt(token::HEIGHT))
        .flex_none()
        .pl(pt(token::TEXT))
        .pr(pt(address_panel::END))
        .on_click({
            let focus = focus.clone();
            move |_, window, cx| window.focus(&focus, cx)
        })
        .children(prompt)
        .children(icon)
        .child(
            div()
                .min_w_0()
                .flex_1()
                .overflow_hidden()
                .text_size(pt(font::size::INPUT))
                .line_height(pt(token::LINE))
                .child(field.clone()),
        );
    let results = (!results.is_empty()).then(|| {
        row_list("start-suggestions-scroll", (list.height, &list.scroll, &list.highlight), results, theme)
            .id("start-suggestions")
            .role(AxRole::Menu)
            .aria_label("Suggestions")
            .flex_none()
    });
    let light = lit.light.map(|light| div().absolute().inset_0().child(field_light(light, dress.ramp, mode, token::RADIUS)));
    let content = div().relative().w_full().flex_none().flex().flex_col().child(bar).children(results);
    let field = div().relative().w_full().flex_none();
    let field = if glass {
        // Glass that is part clear is painted instead, so it is all there from
        // the start, and what the page has there fades off it.
        let veil = (lit.here < 1.).then(|| {
            let page = blend_page(&dress.blend, mode, gpui::Corners::all(pt(token::RADIUS)), cx);
            div().absolute().inset_0().opacity(1. - lit.here).child(page)
        });
        let surface =
            PopoverSurface::new().role(GlassRole::Page).elevation(Elevation::Menu).radius(token::RADIUS).shade(lit.here);
        field.child(mark).child(surface).children(veil).child(content.opacity(lit.here)).children(light)
    } else {
        let edge = if focus.is_focused(window) { colors.focused } else { colors.border };
        let surface = div()
            .absolute()
            .inset_0()
            .rounded(pt(token::RADIUS))
            .border(pt(token::EDGE))
            .border_color(color(edge))
            .bg(color(colors.field))
            .shadow(shadow_of(token::SHADOW, colors.shadow, false))
            // The page's colours show through it, but not its own shadow.
            .shadow_outside_only();
        field.child(surface).child(content).children(light).child(mark)
    };
    // The flower comes up with the field it is behind.
    (ThemeScope::new(theme.clone(), lit.arriving(field, !glass)).into_any_element(), under)
}

/// Where the flower was last drawn.
fn place(window: &mut Window, cx: &mut App) -> Entity<Option<Bounds<Pixels>>> {
    window.use_keyed_state("echo-place", cx, |_, _| None)
}

/// Where the pointer is across the flower, -1 to 1, while it is over it.
pub(super) fn pointer(window: &mut Window, cx: &mut App) -> Option<f32> {
    let hovered = Interaction::of(&MARK.into(), window, cx).hovered(cx);
    let bounds = place(window, cx).read(cx).filter(|bounds| hovered && bounds.size.width > Pixels::ZERO)?;
    Some((window.mouse_position().x - bounds.center().x) / (bounds.size.width / 2.))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_keeps_whole_rows_inside_the_page() {
        let step = rows().step();
        for height in [520., 640., 860., 1200., 1600.] {
            let list = room(height);
            let rows = (list - rows().list(0)) / step;
            assert!((rows - rows.round()).abs() < 0.01, "{height}: {rows} rows");
            assert!(field_center(height) + token::HEIGHT / 2. + list <= height, "{height}: it ends on the page");
        }
        assert_eq!(room(200.), rows().list(2), "two rows, however short the page is");
    }
}

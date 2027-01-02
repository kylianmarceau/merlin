//! The panel the address field opens into while it is typed in: one sheet
//! round the field, with Chromium's suggestions under it. The field itself
//! stays where it is, so its text never moves; its owner draws it on top.
//! Echo's field on a new tab page is a panel too, and lists the same rows a
//! size up ([`RowShape`]).
//!
//! Its shape, and a line of one row's title and address, are adapted from
//! Ardia's omnibox. Copyright 2026 Mantra Patel. Licensed under Apache-2.0
//! (see NOTICE).

use std::rc::Rc;

use gpui::{AnyElement, App, ClickEvent, Div, ElementId, Role as AxRole, ScrollHandle, SharedString, Window, div, prelude::*};
use merlin_theme::chrome::{GlassRole, GlassState, address_theme};
use merlin_theme::tokens::address_panel as token;
use merlin_theme::tokens::{geometry, opacity, radius, space};
use merlin_theme::{Role, Theme};

use crate::dismiss::{self, CloseReason, OnClose};
use crate::highlight::Highlight;
use crate::leaving::Ghost;
use crate::popover::Frame;
use crate::press::Interaction;
use crate::results::Stand;
use crate::rows::row_state;
use crate::style::{Radius, TextVariant, ThemeScope, Tokens, Weight, color, pt, text, theme};
use crate::surface::{Elevation, PopoverSurface};

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// How a panel's rows are laid out, all of them alike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowShape {
    /// Where their icons start, from the panel's left, and the space after them.
    icon: f32,
    gap: f32,
    height: f32,
    text: TextVariant,
}

impl RowShape {
    /// Icons in the middle of `icon`, and titles from `text` on.
    pub fn new(icon: f32, text: f32, height: f32, variant: TextVariant) -> Self {
        let icon = icon - geometry::FAVICON / 2.0;
        Self { icon, gap: (text - icon - geometry::FAVICON).max(space::XS), height, text: variant }
    }

    /// From one row to the next.
    pub const fn step(&self) -> f32 {
        self.height + 2.0 * token::ROW_GAP
    }

    /// How tall a list is with `rows` in it, all of them showing.
    pub fn list(&self, rows: usize) -> f32 {
        if rows == 0 { 0.0 } else { rows as f32 * self.step() + token::FOOT }
    }
}

/// A list of rows as tall as it is now, with the highlight they share under
/// them. `id` names what scrolls.
pub fn row_list(
    id: &'static str,
    (height, scroll, highlight): (f32, &ScrollHandle, &Highlight),
    rows: Vec<AnyElement>,
    theme: &Theme,
) -> Div {
    let rows = div().id(id).overflow_y_scroll().h(pt((height - token::FOOT).max(0.0))).track_scroll(scroll).children(rows);
    div()
        .w_full()
        .h(pt(height))
        .overflow_hidden()
        .child(div().relative().child(highlight.wash(Role::SuggestionSelected, Radius::Panel, theme)).child(rows))
}

/// Where the panel is, in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelPlace {
    /// The field, to its outer edges.
    field: Frame,
    /// The panel's first line, which the field is in the middle of.
    line: Frame,
    /// There is room before the field for an icon.
    icon: bool,
    /// How tall the list under it may be.
    room: f32,
}

impl PanelPlace {
    /// Round the toolbar's field and over the button before it. They end
    /// together, at the toolbar's own end.
    pub fn toolbar(field: Frame, bounds: (f32, f32)) -> Self {
        let end = (field.x + field.width).min(bounds.0 - space::HAIR);
        let left = (field.x - token::BEFORE).max(space::HAIR);
        // As far above as below, inside a window whose toolbar is at its top.
        let rise = token::RISE.min(field.y - space::HAIR).max(0.0);
        Self::new(field, (left, end), rise, true, bounds)
    }

    /// Round the sidebar's field and out over the page, wide enough to read.
    pub fn sidebar(field: Frame, bounds: (f32, f32)) -> Self {
        let left = (field.x - token::SIDE).max(space::HAIR);
        let width = (field.width + 2.0 * token::SIDE).max(geometry::DIALOG_WIDE);
        let end = (left + width).min(bounds.0 - space::SM);
        Self::new(field, (left, end), token::SIDE, false, bounds)
    }

    fn new(field: Frame, (left, end): (f32, f32), rise: f32, icon: bool, bounds: (f32, f32)) -> Self {
        let line = Frame::new(left, field.y - rise, (end - left).max(0.0), field.height + 2.0 * rise);
        Self { field, line, icon, room: (bounds.1 - line.y - line.height - space::MD).max(0.0) }
    }

    /// Whether it lies over the toolbar's buttons beside the field.
    pub const fn covers_buttons(&self) -> bool {
        self.icon
    }

    /// The corners of the field it opens from.
    const fn field_radius(&self) -> f32 {
        if self.icon { radius::ADDRESS } else { radius::FIELD }
    }

    /// How wide the field may be in it.
    pub fn editor_width(&self) -> f32 {
        (self.line.x + self.line.width - self.field.x - token::END).max(0.0)
    }

    /// Where the field's text starts, from the panel's left.
    fn text(&self) -> f32 {
        self.field.x + geometry::HAIRLINE + space::MD - self.line.x
    }

    /// Its rows: under the icon and the text, or without an icon with their
    /// own under the text.
    pub fn rows(&self) -> RowShape {
        let (height, text) = (token::ROW, TextVariant::Row);
        if self.icon {
            RowShape::new(token::ICON, self.text(), height, text)
        } else {
            RowShape { icon: self.text(), gap: space::MD, height, text }
        }
    }

    /// The panel with `list` points of rows, `shown` of the way out of the field.
    fn at(&self, list: f32, shown: f32) -> Frame {
        let on_the_way = |from: f32, to: f32| from + (to - from) * shown;
        let (field, line) = (self.field, self.line);
        Frame::new(
            on_the_way(field.x, line.x),
            on_the_way(field.y, line.y),
            on_the_way(field.width, line.width),
            on_the_way(field.height, line.height + list),
        )
    }
}

/// The panel. Its owner draws the field over it.
#[derive(IntoElement)]
pub struct AddressPanel {
    place: PanelPlace,
    shown: f32,
    leaving: bool,
    icon: Option<AnyElement>,
    list: f32,
    scroll: ScrollHandle,
    highlight: Highlight,
    rows: Vec<AnyElement>,
    on_close: OnClose,
}

debug_fields!(AddressPanel { place, shown, leaving, list });

impl AddressPanel {
    /// `shown` of the way open. `list` is how tall its rows are now.
    pub fn new(
        place: PanelPlace,
        shown: f32,
        (list, scroll, highlight): (f32, ScrollHandle, Highlight),
        rows: Vec<AnyElement>,
        on_close: impl Fn(CloseReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self { place, shown, leaving: false, icon: None, list, scroll, highlight, rows, on_close: Rc::new(on_close) }
    }

    /// It has been closed: it goes back into the field, and takes no more presses.
    pub fn leaving(mut self, leaving: bool) -> Self {
        self.leaving = leaving;
        self
    }

    /// What Return goes to, before the text. The sidebar's has no room for it.
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }
}

impl RenderOnce for AddressPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { place, shown, leaving, .. } = self;
        let close = self.on_close;
        if !leaving {
            // Escape is the field's own.
            dismiss::register("address-panel-dismiss", false, close.clone(), window, cx);
        }
        let theme = address_theme(&theme(cx));
        let list = self.list.min(place.room);
        let frame = place.at(list, shown);
        let line = place.line;
        let round = token::RADIUS.min(frame.height / 2.0);
        let from = place.field_radius();
        let round = from + (round - from) * shown;
        let surface = PopoverSurface::new().role(GlassRole::Command).elevation(Elevation::Menu).radius(round);
        let icon = self.icon.filter(|_| place.icon).map(|icon| {
            div()
                .absolute()
                .left_0()
                .top_0()
                .w(pt(token::LEAD_SLOT))
                .h(pt(line.height))
                .flex()
                .items_center()
                .justify_center()
                .opacity(shown)
                .child(icon)
        });
        let rows = (!self.rows.is_empty()).then(|| {
            row_list("address-suggestions-scroll", (list, &self.scroll, &self.highlight), self.rows, &theme)
                .id("address-suggestions")
                .role(AxRole::Menu)
                .aria_label("Suggestions")
                .absolute()
                .left_0()
                .top(pt(line.height))
        });
        // What is in it stays where it is while the panel grows round it.
        let content = div()
            .absolute()
            .left(pt(line.x - frame.x))
            .top(pt(line.y - frame.y))
            .w(pt(line.width))
            .h(pt(line.height + list))
            .children(icon)
            .children(rows);
        let panel = div()
            .id("address-panel")
            .absolute()
            .left(pt(frame.x))
            .top(pt(frame.y))
            .w(pt(frame.width))
            .h(pt(frame.height))
            .when(leaving, |panel| panel.opacity(shown))
            .occlude()
            .on_mouse_down_out(move |_, window, cx| {
                if !leaving {
                    close(CloseReason::Press, window, cx);
                }
            })
            .child(surface)
            .child(div().absolute().inset_0().overflow_hidden().child(content));
        Ghost::new(leaving, ThemeScope::new(theme, panel))
    }
}

/// A suggestion: its icon, its title and its address on one line, and what
/// Return does where that isn't simply to open it.
#[derive(IntoElement)]
pub struct AddressRow {
    id: ElementId,
    shape: RowShape,
    title: SharedString,
    detail: Option<SharedString>,
    icon: AnyElement,
    hint: Option<(SharedString, Option<SharedString>)>,
    selected: bool,
    disabled: bool,
    stand: Option<Stand>,
    highlight: Highlight,
    on_click: OnClick,
}

debug_fields!(AddressRow { id, title, detail, selected, disabled });

impl AddressRow {
    pub fn new(
        id: impl Into<ElementId>,
        shape: RowShape,
        icon: impl IntoElement,
        title: impl Into<SharedString>,
        highlight: &Highlight,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            shape,
            title: title.into(),
            detail: None,
            icon: icon.into_any_element(),
            hint: None,
            selected: false,
            disabled: false,
            stand: None,
            highlight: highlight.clone(),
            on_click: Rc::new(on_click),
        }
    }
    pub fn detail(mut self, detail: Option<impl Into<SharedString>>) -> Self {
        self.detail = detail.map(Into::into);
        self
    }
    /// What Return does, with its keys while the row is the one it would open.
    pub fn hint(mut self, does: impl Into<SharedString>, keys: Option<&'static str>) -> Self {
        self.hint = Some((does.into(), keys.map(Into::into)));
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Where it is on its way to its place ([`crate::results`]).
    pub fn stand(mut self, stand: Stand) -> Self {
        self.stand = Some(stand);
        self
    }
}

impl RenderOnce for AddressRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let enabled = !self.disabled;
        let stand = self.stand.unwrap_or(Stand::still(self.selected));
        let hovered = interaction.hovered(cx) && enabled && !self.selected && !stand.calm;
        let wash = match row_state(hovered, interaction.pressed(cx), false) {
            GlassState::Pressed => Some(Role::RowPressed),
            GlassState::Lit => Some(Role::RowHover),
            _ => None,
        };
        let RowShape { icon, gap, height, text: variant } = self.shape;
        let ink = |rest: Role, lit: Role| color(theme.colors.get(rest).towards(theme.colors.get(lit), stand.lit));
        let quiet = ink(Role::TextSecondary, Role::TextPrimary);
        let title = ink(Role::TextPrimary, Role::SuggestionSelectedText);
        let label = [Some(&self.title), self.detail.as_ref(), self.hint.as_ref().map(|(does, _)| does)];
        let label = label.into_iter().flatten().map(SharedString::as_ref).collect::<Vec<_>>().join(", ");
        // A long address gives way before its title does.
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_row()
            .items_center()
            .child(text(self.title, variant, None, &theme).text_color(title).flex_shrink(1.0).min_w_0().truncate())
            .children(self.detail.map(|detail| {
                const APART: f32 = 4.0;
                div()
                    .flex_shrink(APART)
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .child(text("\u{2002}–\u{2002}", variant, None, &theme).text_color(quiet).flex_none())
                    .child(text(detail, variant, None, &theme).text_color(quiet).min_w_0().truncate())
            }));
        let hint = self.hint.map(|(does, keys)| {
            let word = |word: SharedString| {
                text(word, TextVariant::Label, None, &theme).text_color(quiet).weight(Weight::Regular).whitespace_nowrap()
            };
            div().flex_none().flex().flex_row().items_center().gap(pt(space::SM)).child(word(does)).children(keys.map(word))
        });
        let body = div()
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .h(pt(height))
            .pl(pt(icon - token::INSET))
            .pr(pt(space::MD))
            .gap(pt(gap))
            .radius(Radius::Panel)
            .children(wash.map(|wash| div().absolute().inset_0().radius(Radius::Panel).fill(wash, &theme)))
            .child(self.icon)
            .child(words)
            .children(hint);
        let handler = self.on_click;
        let row = div()
            .id(self.id)
            .role(AxRole::MenuItem)
            .aria_label(label)
            .aria_disabled(self.disabled)
            .aria_selected(self.selected)
            .relative()
            .top(pt(stand.shift))
            .px(pt(token::INSET))
            .py(pt(token::ROW_GAP))
            .opacity(stand.opacity * if self.disabled { opacity::DISABLED } else { 1.0 })
            .child(body);
        let row = interaction.wire(row, enabled);
        let row = if enabled { row.on_click(move |event, window, cx| handler(event, window, cx)) } else { row };
        // What is lit is its place, not the row.
        let lit = self.selected.then(|| {
            let (side, end) = (pt(token::INSET), pt(token::ROW_GAP));
            div().absolute().left(side).right(side).top(end).bottom(end).child(self.highlight.mark())
        });
        div().relative().children(lit).child(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: (f32, f32) = (1200.0, 800.0);
    const FIELD: Frame = Frame::new(130.0, 48.0, 980.0, 34.0);

    #[test]
    fn a_rows_corners_follow_the_panels() {
        assert_eq!(Radius::Panel.value(), token::RADIUS - token::INSET);
        assert_eq!(token::FOOT + token::ROW_GAP, token::INSET);
    }

    #[test]
    fn the_toolbars_panel_ends_where_the_field_does_and_its_text_stays() {
        let place = PanelPlace::toolbar(FIELD, WINDOW);
        assert_eq!(place.line, Frame::new(94.0, 36.5, 1016.0, 57.0));
        // The titles of its rows start under the text, their icons before it.
        let rows = place.rows();
        assert_eq!(place.line.x + rows.icon + geometry::FAVICON + rows.gap, FIELD.x + geometry::HAIRLINE + space::MD);
        assert_eq!(FIELD.x + place.editor_width(), FIELD.x + FIELD.width - token::END);
        // It starts as the field and ends round it and its rows.
        assert_eq!(place.at(rows.list(3), 0.0), FIELD);
        assert_eq!(place.at(rows.list(3), 1.0), Frame { height: 57.0 + 126.0, ..place.line });
        assert_eq!(rows.list(0), 0.0);
    }

    #[test]
    fn it_stays_inside_the_window_with_the_text_in_the_middle() {
        // No frame round the page, so the toolbar is at the window's top.
        let place = PanelPlace::toolbar(Frame::new(130.0, 6.0, 500.0, 34.0), (640.0, 300.0));
        assert_eq!((place.line.y, place.line.height), (2.0, 42.0));
        assert_eq!(place.line.x + place.line.width, 630.0);
        assert!(place.line.y + place.line.height + place.room <= 300.0);
    }

    #[test]
    fn the_sidebars_panel_reaches_over_the_page() {
        let field = Frame::new(8.0, 44.0, 220.0, 36.0);
        let place = PanelPlace::sidebar(field, WINDOW);
        assert_eq!(place.line, Frame::new(2.0, 38.0, geometry::DIALOG_WIDE, 48.0));
        // Its rows' icons start where the text does.
        assert_eq!(place.line.x + place.rows().icon, field.x + geometry::HAIRLINE + space::MD);
        assert_eq!(PanelPlace::sidebar(field, (400.0, 800.0)).line.width, 390.0);
    }
}

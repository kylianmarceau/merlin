//! Rows (`Menu.tsx`, `ListRow.tsx`, `rowActions.ts`): popover and menu
//! rows after Ardia's panels (text 16 pt from the panel's edge; rows inset
//! 6 pt with 10 pt of their own padding and a concentric 6 pt corner), and
//! list rows whose secondary actions need no pointer.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, KeyDownEvent, Keystroke, Role as AxRole, SharedString, Window, div,
    prelude::*,
};
use merlin_theme::chrome::GlassState;
use merlin_theme::tokens::{font, geometry, opacity, space};
use merlin_theme::{Role, Theme};
use smallvec::SmallVec;

use crate::highlight::Highlight;
use crate::icon::{IconSize, IconWeight, icon};
use crate::motion::use_eased;
use crate::press::Interaction;
use crate::skeleton::Arriving;
use crate::style::{Radius, Space, TextVariant, Tokens, color, pt, text, text_width, theme};
use crate::waiting::lit;

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
/// Runs a row action.
pub type RunAction = Rc<dyn Fn(&mut Window, &mut App)>;

/// Popover content is inset this far from the panel's sides.
pub const POPOVER_INSET: f32 = space::LG;

/// Follow keyboard selection using the actual row bounds. Reapply on
/// resize, but leave manual scrolling alone between selection changes.
pub fn selection_scroll(
    id: impl Into<ElementId>,
    selected: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) -> gpui::ScrollHandle {
    let size = window.viewport_size();
    window.use_keyed_state(id, cx, |_, _| (gpui::ScrollHandle::new(), None)).update(cx, |(handle, previous), _| {
        let current = selected.map(|index| (index, size));
        if current != *previous {
            if let Some(index) = selected {
                if index == 0 {
                    handle.set_offset(gpui::Point::default());
                } else {
                    handle.scroll_to_item(index);
                }
            }
            *previous = current;
        }
        handle.clone()
    })
}

/// A row's highlight state from hover, press and selection.
pub const fn row_state(hovered: bool, pressed: bool, selected: bool) -> GlassState {
    if pressed {
        GlassState::Pressed
    } else if selected {
        GlassState::Active
    } else if hovered {
        GlassState::Lit
    } else {
        GlassState::Rest
    }
}

/// The panel supplies the material. Rows paint one wash over it.
pub fn row_fill(state: GlassState, selected_role: Role, theme: &Theme) -> Option<AnyElement> {
    let wash = match state {
        GlassState::Rest => return None,
        GlassState::Lit => Role::RowHover,
        GlassState::Pressed => Role::RowPressed,
        GlassState::Active => selected_role,
    };
    Some(div().absolute().inset_0().radius(Radius::BubbleRow).fill(wash, theme).into_any_element())
}

/// A command inside a popover or menu: its label first, then a shortcut or
/// value. Icons are optional and only for rows where they say something.
#[derive(IntoElement)]
pub struct MenuRow {
    id: ElementId,
    label: SharedString,
    icon: Option<SharedString>,
    shortcut: Option<SharedString>,
    detail: Option<SharedString>,
    trailing: Option<AnyElement>,
    disabled: bool,
    destructive: bool,
    selected: bool,
    highlight: Option<Highlight>,
    on_click: Option<OnClick>,
}

debug_fields!(MenuRow { id, label, shortcut, detail, disabled, destructive, selected });

impl MenuRow {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            shortcut: None,
            detail: None,
            trailing: None,
            disabled: false,
            destructive: false,
            selected: false,
            highlight: None,
            on_click: None,
        }
    }
    pub fn icon(mut self, symbol: impl Into<SharedString>) -> Self {
        self.icon = Some(symbol.into());
        self
    }
    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    /// The highlight its list shares, which its popover draws.
    pub fn highlight(mut self, highlight: &Highlight) -> Self {
        self.highlight = Some(highlight.clone());
        self
    }
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for MenuRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let enabled = !self.disabled;
        let mark = self.highlight.as_ref().filter(|_| self.selected).map(Highlight::mark);
        let hovered = interaction.hovered(cx) && enabled && mark.is_none();
        let state = row_state(hovered, interaction.pressed(cx), self.selected && mark.is_none());
        let tone = if self.destructive {
            Role::TextDanger
        } else if self.selected {
            Role::SuggestionSelectedText
        } else {
            Role::TextPrimary
        };
        let mut words = div().flex_1().min_w_0().child(text(self.label.clone(), TextVariant::Row, Some(tone), &theme).truncate());
        if let Some(detail) = self.detail.clone() {
            words = words.child(text(detail, TextVariant::RowDetail, None, &theme).truncate());
        }
        let body = div()
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(geometry::PANEL_ICON_GAP))
            .min_h(pt(geometry::PANEL_ROW))
            .px(pt(geometry::PANEL_ROW_PADDING))
            .when(self.detail.is_some(), |row| row.pad_y(Space::Xs))
            .radius(Radius::BubbleRow)
            .children(mark)
            .children(row_fill(state, Role::SuggestionSelected, &theme))
            .when_some(self.icon.clone(), |row, name| {
                row.child(icon(
                    name,
                    if self.destructive { Role::TextDanger } else { Role::IconSecondary },
                    IconSize::Small,
                    IconWeight::Medium,
                    &theme,
                    window,
                    cx,
                ))
            })
            .child(words)
            .when_some(self.shortcut.clone(), |row, keys| {
                row.child(
                    text(keys, TextVariant::Label, Some(Role::TextTertiary), &theme)
                        .font_weight(FontWeight(font::weight::REGULAR)),
                )
            })
            .children(self.trailing);
        let mut row = div()
            .id(self.id.clone())
            .role(AxRole::MenuItem)
            .aria_label(self.label)
            .aria_disabled(self.disabled)
            .aria_selected(self.selected)
            .mx(pt(geometry::PANEL_ROW_INSET))
            .when(self.disabled, |row| row.opacity(opacity::DISABLED))
            .child(body);
        row = interaction.wire(row, enabled);
        if let (Some(handler), true) = (self.on_click, enabled) {
            row = row.on_click(move |event, window, cx| handler(event, window, cx));
        }
        row
    }
}

/// A hairline between groups of menu rows.
pub fn menu_separator(theme: &Theme) -> impl IntoElement {
    div()
        .h(pt(geometry::HAIRLINE / 2.0))
        .bg(color(theme.colors.get(Role::BorderDefault)))
        .my(pt(geometry::PANEL_SEPARATOR_GAP))
        .mx(pt(POPOVER_INSET))
}

/// An uppercase heading over a group of rows, with an optional quiet action
/// at its end ("Clear").
pub fn menu_section(title: impl Into<SharedString>, trailing: Option<AnyElement>, theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .h(pt(geometry::PANEL_HEADER))
        .pl(pt(POPOVER_INSET))
        .pr(pt(POPOVER_INSET - space::SM))
        .gap_t(Space::Xs)
        .child(div().flex_1().min_w_0().child(text(title, TextVariant::Section, Some(Role::TextSecondary), theme).truncate()))
        .children(trailing)
}

/// A quiet text button: a section header's Clear, or (`footer`) the
/// "View all …  ›" row that ends a popover.
#[derive(IntoElement)]
pub struct MenuTextButton {
    id: ElementId,
    label: SharedString,
    footer: bool,
    on_click: OnClick,
}

debug_fields!(MenuTextButton { id, label, footer });

impl MenuTextButton {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self { id: id.into(), label: label.into(), footer: false, on_click: Rc::new(on_click) }
    }

    /// The row that ends a popover, with a chevron.
    pub fn footer(mut self) -> Self {
        self.footer = true;
        self
    }
}

impl RenderOnce for MenuTextButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let hovered = interaction.hovered(cx);
        let state = row_state(hovered, interaction.pressed(cx), false);
        let tone = if hovered { Role::TextPrimary } else { Role::TextSecondary };
        let label = text(self.label.clone(), TextVariant::Row, Some(tone), &theme).truncate();
        let body = if self.footer {
            div()
                .relative()
                .flex()
                .flex_row()
                .items_center()
                .h(pt(geometry::PANEL_ROW))
                .px(pt(geometry::PANEL_ROW_PADDING))
                .radius(Radius::BubbleRow)
                .children(row_fill(state, Role::RowHover, &theme))
                .child(div().flex_1().min_w_0().child(label))
                .child(icon("chevron.right", Role::TextTertiary, IconSize::Chevron, IconWeight::Semibold, &theme, window, cx))
        } else {
            div()
                .relative()
                .flex()
                .items_center()
                .h(pt(geometry::PANEL_HEADER))
                .pad_x(Space::Sm)
                .radius(Radius::BubbleRow)
                .children(row_fill(state, Role::RowHover, &theme))
                .child(label)
        };
        let handler = self.on_click;
        let row = div()
            .id(self.id.clone())
            .role(AxRole::Button)
            .aria_label(self.label)
            .when(self.footer, |row| row.mx(pt(geometry::PANEL_ROW_INSET)))
            .child(body)
            .on_click(move |event, window, cx| handler(event, window, cx));
        interaction.wire(row, true)
    }
}

/// One item in a popover: something on the left (a file, a profile, a
/// site), a title with a detail line, and actions on the right.
/// `hover_trailing` shows only while the row is hovered, its own buttons
/// included.
#[derive(IntoElement)]
pub struct PopoverRow {
    id: ElementId,
    title: SharedString,
    detail: Option<SharedString>,
    leading: Option<AnyElement>,
    trailing: Option<AnyElement>,
    hover_trailing: Option<AnyElement>,
    children: SmallVec<[AnyElement; 1]>,
    selected: bool,
    title_tone: Role,
    detail_tone: Role,
    wrap: bool,
    strike: bool,
    busy: bool,
    label: Option<SharedString>,
    /// It only just came where bars of these widths stood.
    arriving: Option<(Arriving, f32, f32)>,
    on_click: Option<OnClick>,
    on_space: Option<RunAction>,
    with_press: Option<WithPress>,
}

/// More for a row's own pressable element, such as a drag: a press there
/// never reaches the elements around the row.
type WithPress = Box<dyn FnOnce(gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div>>;

debug_fields!(PopoverRow { id, title, detail, selected, wrap, strike });

impl PopoverRow {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: None,
            leading: None,
            trailing: None,
            hover_trailing: None,
            children: SmallVec::new(),
            selected: false,
            title_tone: Role::TextPrimary,
            detail_tone: Role::TextSecondary,
            wrap: false,
            strike: false,
            busy: false,
            label: None,
            arriving: None,
            on_click: None,
            on_space: None,
            with_press: None,
        }
    }
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_any_element());
        self
    }
    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }
    pub fn hover_trailing(mut self, trailing: impl IntoElement) -> Self {
        self.hover_trailing = Some(trailing.into_any_element());
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    /// The title says what is being waited for: a light passes over it.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }
    pub fn tones(mut self, title: Role, detail: Role) -> Self {
        self.title_tone = title;
        self.detail_tone = detail;
        self
    }
    /// Lets the title and detail run onto more lines.
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }
    /// The file is gone: the title is struck through.
    pub fn strike(mut self, strike: bool) -> Self {
        self.strike = strike;
        self
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
    /// Bars `title` and `detail` points wide stood for its words.
    pub fn arriving(mut self, arriving: Arriving, title: f32, detail: f32) -> Self {
        self.arriving = arriving.moving().then_some((arriving, title, detail));
        self
    }
    /// Space picks the row that has the keyboard; Return still opens it.
    pub fn on_space(mut self, run: Option<RunAction>) -> Self {
        self.on_space = run;
        self
    }
    pub fn with_press(mut self, add: impl FnOnce(gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div> + 'static) -> Self {
        self.with_press = Some(Box::new(add));
        self
    }
}

impl ParentElement for PopoverRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for PopoverRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let pressable = self.on_click.is_some();
        let hovered = interaction.hovered(cx);
        let show_actions = hovered || interaction.focus_within(window, cx);
        let state = row_state(pressable && hovered, pressable && interaction.pressed(cx), self.selected);
        let words = self.title.clone();
        let title = move |theme: &Theme| {
            let title = text(words.clone(), TextVariant::Row, Some(self.title_tone), theme);
            title.when(!self.wrap, Styled::truncate).when(self.strike, Styled::line_through)
        };
        let own = text_width(&self.title, TextVariant::Row, window);
        let mut title = lit((self.id.clone(), "title"), self.busy, title, window, cx);
        if let Some((arriving, stood, _)) = self.arriving {
            title = arriving.words(title, own, stood, &theme);
        }
        let mut words = div().flex_1().min_w_0().child(title).children(self.children);
        if let Some(detail) = self.detail {
            let own = text_width(&detail, TextVariant::RowDetail, window);
            let mut line = text(detail, TextVariant::RowDetail, Some(self.detail_tone), &theme);
            if !self.wrap {
                line = line.truncate();
            }
            words = words.child(match self.arriving {
                Some((arriving, _, stood)) => arriving.words(line.into_any_element(), own, stood, &theme),
                None => line.into_any_element(),
            });
        }
        let hover_trailing = self.hover_trailing.map(|trailing| {
            div()
                .w(pt(geometry::ROW_BUTTON))
                .flex_none()
                .mr(pt(-(geometry::ROW_BUTTON - geometry::ROW_GLYPH) / 2.0))
                .when(!show_actions, |slot| slot.opacity(0.0))
                .child(trailing)
        });
        let body = div()
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(geometry::PANEL_ICON_GAP))
            .min_h(pt(geometry::DOWNLOAD_ROW))
            .px(pt(geometry::PANEL_ROW_PADDING))
            .pad_y(Space::Xs)
            .radius(Radius::BubbleRow)
            .children(row_fill(state, Role::RowHover, &theme))
            .children(self.leading)
            .child(words)
            .children(self.trailing)
            .children(hover_trailing);
        let mut row = div().id(self.id.clone()).mx(pt(geometry::PANEL_ROW_INSET)).child(body);
        if let Some(handler) = self.on_click {
            row = interaction
                .wire(row, true)
                .role(AxRole::Button)
                .aria_label(self.label.unwrap_or(self.title))
                .aria_selected(self.selected)
                .on_click(move |event, window, cx| handler(event, window, cx));
        } else {
            // Clickable rows already register their hover listener in wire.
            row = interaction.watch_hover(row);
            if self.on_space.is_some() {
                let label = self.label.unwrap_or(self.title);
                row = row.track_focus(&interaction.focus).role(AxRole::Group).aria_label(label);
            }
        }
        row = hears_space(row, &interaction.focus, self.on_space);
        match self.with_press {
            Some(add) => add(row),
            None => row,
        }
    }
}

/// `row`, which does `run` for Space while it has the keyboard itself, and
/// not one of the buttons in it. Return still presses it.
pub fn hears_space(
    row: gpui::Stateful<gpui::Div>,
    focus: &gpui::FocusHandle,
    run: Option<RunAction>,
) -> gpui::Stateful<gpui::Div> {
    let Some(run) = run else { return row };
    let focus = focus.clone();
    row.capture_key_down(move |event, window, cx| {
        let keys = &event.keystroke;
        if keys.key == "space" && !keys.modifiers.modified() && focus.is_focused(window) {
            run(window, cx);
            window.prevent_default();
            cx.stop_propagation();
        }
    })
}

/// Free content in a popover, inset like its rows.
pub fn popover_body(gap: Space) -> gpui::Div {
    div().px(pt(POPOVER_INSET)).pad_y(Space::Sm).flex().flex_col().gap_t(gap)
}

/// A key with its modifiers; a modifier left out must be up. Keys use
/// GPUI's names ("backspace", "up", "enter").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowKey {
    pub key: &'static str,
    pub cmd: bool,
    pub alt: bool,
    pub shift: bool,
    pub ctrl: bool,
}

impl RowKey {
    pub const fn plain(key: &'static str) -> Self {
        Self { key, cmd: false, alt: false, shift: false, ctrl: false }
    }

    /// Whether `stroke` is this key, every modifier matching.
    pub fn matches(&self, stroke: &Keystroke) -> bool {
        let m = &stroke.modifiers;
        stroke.key == self.key && m.platform == self.cmd && m.alt == self.alt && m.shift == self.shift && m.control == self.ctrl
    }

    /// The key as menus write it, such as ⌘⌫ or ⌥↑ (`keyGlyphs`).
    pub fn glyphs(&self) -> String {
        let glyph = match self.key {
            "up" => "↑".to_string(),
            "down" => "↓".to_string(),
            "left" => "←".to_string(),
            "right" => "→".to_string(),
            "backspace" => "⌫".to_string(),
            "enter" => "↩".to_string(),
            key => key.to_uppercase(),
        };
        format!(
            "{}{}{}{}{glyph}",
            if self.ctrl { "⌃" } else { "" },
            if self.alt { "⌥" } else { "" },
            if self.shift { "⇧" } else { "" },
            if self.cmd { "⌘" } else { "" },
        )
    }
}

/// A list row's secondary action (edit, delete, move), offered as a button
/// that shows while the row is hovered, selected or focused, and as a key
/// while the row has focus.
#[derive(Clone)]
pub struct RowAction {
    /// A stable name.
    pub name: &'static str,
    /// What VoiceOver reads.
    pub label: SharedString,
    pub key: Option<RowKey>,
    pub run: RunAction,
}

debug_fields!(RowAction { name, label, key });

/// The action a key press asks for, if any.
pub fn row_action_for_key<'a>(actions: &'a [RowAction], stroke: &Keystroke) -> Option<&'a RowAction> {
    actions.iter().find(|action| action.key.is_some_and(|key| key.matches(stroke)))
}

/// One row in a list: an icon, a title with optional detail, and trailing
/// controls (`ListRow.tsx`).
#[derive(IntoElement)]
pub struct ListRow {
    id: ElementId,
    title: SharedString,
    detail: Option<SharedString>,
    words: Option<AnyElement>,
    ground: Option<AnyElement>,
    height: Option<f32>,
    leading: Option<AnyElement>,
    trailing: Option<AnyElement>,
    hover_trailing: Option<AnyElement>,
    actions: Vec<RowAction>,
    selected: bool,
    tall: bool,
    label: Option<SharedString>,
    selected_fill: Role,
    tone: Role,
    on_click: Option<OnClick>,
    on_space: Option<RunAction>,
    takes_focus: bool,
}

debug_fields!(ListRow { id, title, detail, actions, selected, tall });

impl ListRow {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: None,
            words: None,
            ground: None,
            height: None,
            leading: None,
            trailing: None,
            hover_trailing: None,
            actions: Vec::new(),
            selected: false,
            tall: false,
            label: None,
            selected_fill: Role::FillSelected,
            tone: Role::TextPrimary,
            on_click: None,
            on_space: None,
            takes_focus: false,
        }
    }
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
    /// Drawn in place of the title and detail, which are still read out.
    pub fn words(mut self, words: impl IntoElement) -> Self {
        self.words = Some(words.into_any_element());
        self
    }
    /// Lies under what the row holds and over its highlight.
    pub fn ground(mut self, ground: Option<AnyElement>) -> Self {
        self.ground = ground;
        self
    }
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }
    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_any_element());
        self
    }
    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }
    /// Shown only while the row is hovered, selected or has keyboard focus.
    /// It stays in the key loop while hidden, so Tab reaches it and it then
    /// shows.
    pub fn hover_trailing(mut self, trailing: impl IntoElement) -> Self {
        self.hover_trailing = Some(trailing.into_any_element());
        self
    }
    pub fn actions(mut self, actions: Vec<RowAction>) -> Self {
        self.actions = actions;
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    pub fn tall(mut self, tall: bool) -> Self {
        self.tall = tall;
        self
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn selected_fill(mut self, fill: Role) -> Self {
        self.selected_fill = fill;
        self
    }
    pub fn tone(mut self, tone: Role) -> Self {
        self.tone = tone;
        self
    }
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
    /// It takes the keyboard as it is drawn.
    pub fn takes_focus(mut self, takes: bool) -> Self {
        self.takes_focus = takes;
        self
    }
    /// Space picks the row that has the keyboard; Return still opens it.
    pub fn on_space(mut self, run: Option<RunAction>) -> Self {
        self.on_space = run;
        self
    }
}

impl RenderOnce for ListRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        if self.takes_focus {
            window.focus(&interaction.focus, cx);
        }
        let hovered = interaction.hovered(cx);
        let focus_within = interaction.focus_within(window, cx);
        let highlight = use_eased((self.id.clone(), "highlight"), hovered && !self.selected, theme.reduce_motion, window, cx);
        let show_trailing = hovered || self.selected || focus_within;
        let mut title = text(self.title.clone(), TextVariant::Body, Some(self.tone), &theme).truncate();
        if self.selected {
            title = title.font_weight(FontWeight(font::weight::MEDIUM));
        }
        let mut words = div().flex_1().min_w_0();
        words = match self.words {
            Some(own) => words.child(own),
            None => {
                words.child(title).children(self.detail.map(|detail| text(detail, TextVariant::Caption, None, &theme).truncate()))
            }
        };
        let enabled = self.on_click.is_some();
        let hover_trailing = self.hover_trailing.map(|trailing| {
            div()
                .flex_none()
                .when(!show_trailing, |slot| slot.opacity(0.0))
                // A disabled secondary action must not open the bookmark.
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(trailing)
        });
        let r = pt(Radius::Row.value());
        // The entire row owns hover and focus, including its accessory
        // buttons. Otherwise moving into those buttons makes them vanish.
        let mut press = div()
            .id(self.id)
            .relative()
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap_t(Space::Sm)
            .min_h(pt(self.height.unwrap_or(if self.tall { geometry::ROW_TALL } else { geometry::ROW })))
            .pad_x(Space::Sm)
            .when(self.tall, |row| row.pad_y(Space::Xs))
            .rounded(r)
            .when(self.selected, |row| row.fill(self.selected_fill, &theme))
            .role(AxRole::Button)
            .aria_label(self.label.unwrap_or(self.title))
            .aria_selected(self.selected)
            .child(div().absolute().inset_0().rounded(r).fill(Role::FillHover, &theme).opacity(highlight as f32))
            .children(self.ground)
            .children(self.leading)
            .child(words)
            .children(hover_trailing)
            .children(self.trailing);
        press = hears_space(interaction.wire(press, enabled), &interaction.focus, self.on_space);
        if let Some(handler) = self.on_click {
            press = press.on_click(move |event, window, cx| handler(event, window, cx));
        }
        if !self.actions.is_empty() {
            let actions = self.actions.clone();
            press = press.on_key_down(move |event: &KeyDownEvent, window, cx| {
                if let Some(action) = row_action_for_key(&actions, &event.keystroke) {
                    (action.run)(window, cx);
                    cx.stop_propagation();
                }
            });
        }
        press
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_shows_its_strongest_state() {
        assert_eq!(row_state(true, true, true), GlassState::Pressed);
        assert_eq!(row_state(true, false, true), GlassState::Active);
        assert_eq!(row_state(true, false, false), GlassState::Lit);
        assert_eq!(row_state(false, false, false), GlassState::Rest);
    }

    #[test]
    fn a_key_matches_only_with_its_exact_modifiers() {
        let delete = RowKey { cmd: true, ..RowKey::plain("backspace") };
        assert!(delete.matches(&Keystroke::parse("cmd-backspace").unwrap()));
        assert!(!delete.matches(&Keystroke::parse("cmd-shift-backspace").unwrap()));
        assert!(!delete.matches(&Keystroke::parse("backspace").unwrap()));
        assert_eq!(delete.glyphs(), "⌘⌫");
        assert_eq!(RowKey { alt: true, ..RowKey::plain("up") }.glyphs(), "⌥↑");
        assert_eq!(RowKey::plain("e").glyphs(), "E");
    }
}

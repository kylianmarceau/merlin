//! Buttons (`Button.tsx`): a labelled pill, a square icon button and the
//! small round action button of popover rows.

use std::rc::Rc;

use gpui::{AnyElement, App, ClickEvent, ElementId, FontWeight, Role as AxRole, SharedString, Window, div, prelude::*};
use merlin_theme::motion::{duration, press_scale};
use merlin_theme::tokens::{font, geometry, opacity, space};
use merlin_theme::{Role, Theme};

use crate::glyph::{swap, tick, tick_at, use_swap};
use crate::icon::{IconSize, IconWeight, icon};
use crate::motion::{use_hover_fade, use_since};
use crate::popover::Frame;
use crate::press::Interaction;
use crate::rows::row_state;
use crate::stir::{Stir, stirred_icon, use_stir};
use crate::style::{Radius, TextVariant, Tokens, color, pt, text, theme};
use crate::surface::control_plate;
use crate::tooltip::{TooltipSpec, with_tooltip};

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
/// Hears an element's frame.
pub type OnFrame = Rc<dyn Fn(Frame, &mut Window, &mut App)>;

/// An invisible child that reports its parent's frame as it is laid out.
pub fn frame_probe(report: OnFrame) -> impl IntoElement {
    gpui::canvas(move |bounds, window, cx| report(Frame::of(bounds), window, cx), |_, (), _, _| {}).absolute().inset_0()
}

/// A button's colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    /// A dark ink pill.
    Primary,
    /// The one thing a small panel is for, in the accent colour.
    Accent,
    /// A soft wash of the same ink.
    #[default]
    Secondary,
    Outline,
    Ghost,
    /// Nothing at rest, a clear soft plate under the pointer: actions on a card.
    Plate,
    Danger,
    DangerGhost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Look {
    fill: Role,
    hover: Role,
    pressed: Role,
    text: Role,
    icon: Role,
}

impl ButtonVariant {
    fn look(self) -> Look {
        use Role::*;
        let look = |fill, hover, pressed, text, icon| Look { fill, hover, pressed, text, icon };
        match self {
            Self::Primary => look(ButtonPrimary, ButtonPrimaryHover, ButtonPrimaryPressed, TextOnPrimary, TextOnPrimary),
            Self::Accent => look(Accent, AccentHover, AccentPressed, TextOnAccent, TextOnAccent),
            Self::Secondary => look(FillControl, FillControlHover, FillControlPressed, TextPrimary, IconPrimary),
            Self::Outline => look(FillTransparent, FillHover, FillPressed, TextSecondary, IconSecondary),
            Self::Ghost => look(FillTransparent, FillHover, FillPressed, TextPrimary, IconPrimary),
            Self::Plate => look(FillTransparent, FillControl, FillControlHover, TextPrimary, IconPrimary),
            Self::Danger => look(Danger, DangerHover, DangerHover, TextOnAccent, TextOnAccent),
            Self::DangerGhost => look(FillTransparent, DangerSoft, DangerSoft, TextDanger, TextDanger),
        }
    }
}

/// The fill a control shows: selected, then held down, then at rest; the
/// hover fill is applied separately, as a hover style.
fn fill(look: Look, selected: Option<Role>, pressed: bool) -> Role {
    selected.unwrap_or(if pressed { look.pressed } else { look.fill })
}

/// The fill under a pointer that isn't pressing: it warms as the pointer
/// arrives and cools as it leaves. Press and selection show at once.
pub fn warmed(
    id: &ElementId,
    rest: Role,
    hover: Role,
    hovered: bool,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Hsla {
    let warmth = use_hover_fade((id.clone(), "warmth"), hovered, theme.reduce_motion, window, cx) as f32;
    color(theme.colors.get(rest).towards(theme.colors.get(hover), warmth))
}

/// What a click does. One made with the keyboard dips the control too: no
/// press of the pointer has.
fn pressing(interaction: &Interaction, handler: OnClick) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let interaction = interaction.clone();
    move |event, window, cx| {
        if matches!(event, ClickEvent::Keyboard(_)) {
            interaction.tap(cx);
        }
        handler(event, window, cx);
    }
}

/// A labelled button's height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    Small,
    #[default]
    Regular,
    Large,
}

/// A labelled pill button. Use [`IconButton`] or [`RoundButton`] when only
/// the icon shows.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    variant: ButtonVariant,
    icon: Option<SharedString>,
    trailing_icon: Option<SharedString>,
    key: Option<SharedString>,
    size: ButtonSize,
    selected: bool,
    stretch: bool,
    disabled: bool,
    done: bool,
    on_click: Option<OnClick>,
}

debug_fields!(Button { id, label, variant, size, selected, disabled });

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            variant: ButtonVariant::default(),
            icon: None,
            trailing_icon: None,
            key: None,
            size: ButtonSize::default(),
            selected: false,
            stretch: false,
            disabled: false,
            done: false,
            on_click: None,
        }
    }
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn icon(mut self, symbol: impl Into<SharedString>) -> Self {
        self.icon = Some(symbol.into());
        self
    }
    pub fn trailing_icon(mut self, symbol: impl Into<SharedString>) -> Self {
        self.trailing_icon = Some(symbol.into());
        self
    }
    /// The key that does the same, on a cap before the label.
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    /// What it asked for is done: a tick draws itself where its label was.
    pub fn done(mut self, done: bool) -> Self {
        self.done = done;
        self
    }
    pub fn stretch(mut self, stretch: bool) -> Self {
        self.stretch = stretch;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let look = self.variant.look();
        let interaction = Interaction::of(&self.id, window, cx);
        let pressed = interaction.pressed(cx);
        let scale = interaction.scale(press_scale::CONTROL, window, cx);
        let height = match self.size {
            ButtonSize::Large => geometry::CONTROL_LARGE,
            ButtonSize::Small => geometry::CONTROL - space::HAIR,
            ButtonSize::Regular => geometry::BUTTON,
        };
        let padding = match self.size {
            ButtonSize::Small => space::MD,
            _ => space::MD + space::HAIR,
        };
        let gap = pt(space::XS + space::HAIR);
        let selected = self.selected.then_some(Role::FillSelected);
        let focused = !self.disabled && window.last_input_was_keyboard() && interaction.focus.is_focused(window);
        let label_variant = if self.size == ButtonSize::Small { TextVariant::Label } else { TextVariant::Body };

        let over = !self.disabled && interaction.hovered(cx);
        let warm = warmed(&self.id, look.fill, look.hover, over && !pressed && selected.is_none(), &theme, window, cx);
        let plate = if pressed || selected.is_some() { color(theme.colors.get(fill(look, selected, pressed))) } else { warm };

        let mut contents = div().min_w_0().flex().flex_row().items_center().gap(gap).scale(scale);
        contents = contents.children(self.key.map(crate::rule::KeyCap));
        if let Some(symbol) = &self.icon {
            let stir = use_stir((self.id.clone(), "icon"), symbol, over, theme.reduce_motion, window, cx);
            contents = contents.child(stirred_icon(
                symbol.clone(),
                look.icon,
                IconSize::Small,
                IconWeight::Medium,
                stir,
                &theme,
                window,
                cx,
            ));
        }
        contents = contents.child(
            text(self.label.clone(), label_variant, Some(look.text), &theme)
                .font_weight(FontWeight(font::weight::MEDIUM))
                .min_w_0()
                .truncate(),
        );
        if let Some(symbol) = &self.trailing_icon {
            contents = contents.child(icon(symbol.clone(), look.icon, IconSize::Small, IconWeight::Medium, &theme, window, cx));
        }

        let done = use_swap((self.id.clone(), "done"), self.done, theme.reduce_motion, window, cx);
        let since = use_since((self.id.clone(), "done-since"), self.done, true, window, cx);
        let contents = if done > 0.0 {
            let (drawn, drawing) = tick_at(since.unwrap_or(duration::PROMPT_DONE), theme.reduce_motion);
            if drawing {
                window.request_animation_frame();
            }
            swap(contents, tick(drawn, IconSize::Regular, look.text, &theme), done)
        } else {
            contents.into_any_element()
        };

        let button = div()
            .id(self.id.clone())
            .role(AxRole::Button)
            .aria_label(self.label.clone())
            .aria_disabled(self.disabled)
            .aria_selected(self.selected)
            .min_w_0()
            .max_w_full()
            .min_h(pt(height))
            .px(pt(padding))
            .radius(Radius::Pill)
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .gap(gap)
            .when(!self.stretch, |b| b.self_center())
            .when(self.stretch, |b| b.self_stretch())
            .bg(plate)
            // The ring changes colour without shifting the label or its neighbours.
            .border(pt(geometry::HAIRLINE))
            .border_color(color(theme.colors.get(if focused {
                Role::FocusRing
            } else if self.variant == ButtonVariant::Outline {
                Role::BorderDefault
            } else {
                Role::FillTransparent
            })))
            .when(self.disabled, |b| b.opacity(opacity::DISABLED))
            .child(contents);
        let button = interaction.wire(button, !self.disabled);
        match (self.on_click, self.disabled) {
            (Some(handler), false) => button.on_click(pressing(&interaction, handler)),
            _ => button,
        }
    }
}

/// A square icon button's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconButtonSize {
    /// The 22 pt square every × and row button shares.
    Small,
    /// A hover card's action.
    Card,
    Compact,
    #[default]
    Regular,
}

impl IconButtonSize {
    pub const fn side(self) -> f32 {
        match self {
            Self::Small => geometry::ICON_BUTTON,
            Self::Card => geometry::CARD_BUTTON,
            Self::Compact => geometry::CONTROL_COMPACT,
            Self::Regular => geometry::CONTROL,
        }
    }
    const fn icon(self) -> IconSize {
        match self {
            Self::Small => IconSize::Small,
            Self::Card => IconSize::Medium,
            _ => IconSize::Regular,
        }
    }
}

/// What a button's symbol is turning into, and how far it has got.
#[derive(Clone, Debug, PartialEq)]
pub enum Becoming {
    Symbol {
        symbol: SharedString,
        shown: f64,
    },
    /// A tick, this much of it drawn.
    Tick {
        drawn: f64,
        shown: f64,
    },
}

/// A square icon button; its label is read by VoiceOver.
#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    label: SharedString,
    symbol: SharedString,
    shift: f32,
    turn: f32,
    grow: f32,
    becoming: Option<Becoming>,
    variant: ButtonVariant,
    size: IconButtonSize,
    radius: Radius,
    glass: bool,
    selected: bool,
    selected_fill: Role,
    tone: Option<Role>,
    disabled: bool,
    art: Option<AnyElement>,
    tip: Option<TooltipSpec>,
    on_frame: Option<OnFrame>,
    on_click: Option<OnClick>,
}

debug_fields!(IconButton { id, label, symbol, variant, size, glass, selected, disabled, tip });

impl IconButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, symbol: impl Into<SharedString>) -> Self {
        let label: SharedString = label.into();
        Self {
            id: id.into(),
            label: label.clone(),
            symbol: symbol.into(),
            shift: 0.0,
            turn: 0.0,
            grow: 0.0,
            becoming: None,
            variant: ButtonVariant::Ghost,
            size: IconButtonSize::default(),
            radius: Radius::Control,
            glass: false,
            selected: false,
            selected_fill: Role::FillSelected,
            tone: None,
            disabled: false,
            art: None,
            tip: Some(TooltipSpec::new(label)),
            on_frame: None,
            on_click: None,
        }
    }
    /// Its tooltip; the label unless given, `None` for none.
    pub fn tip(mut self, tip: Option<TooltipSpec>) -> Self {
        self.tip = tip;
        self
    }
    /// Its shortcut, shown as keys in its tooltip.
    pub fn keys(mut self, keys: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        if let Some(tip) = self.tip.take() {
            self.tip = Some(tip.keys(keys));
        }
        self
    }
    /// Reports the button's frame in the window, for anchoring a popover.
    pub fn on_frame(mut self, report: impl Fn(Frame, &mut Window, &mut App) + 'static) -> Self {
        self.on_frame = Some(Rc::new(report));
        self
    }
    /// Ghost (the default), plate, secondary or primary.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn size(mut self, size: IconButtonSize) -> Self {
        self.size = size;
        self
    }
    /// Its corners, for one inside something round.
    pub fn radius(mut self, radius: Radius) -> Self {
        self.radius = radius;
        self
    }
    /// Draws the glyph `points` to the side of its place, as an arrow
    /// nudged by its click. The button stays where it is.
    pub fn shift(mut self, points: f32) -> Self {
        self.shift = points;
        self
    }
    /// Draws the glyph `turns` round, clockwise.
    pub fn turn(mut self, turns: f32) -> Self {
        self.turn = turns;
        self
    }
    /// Draws the glyph this much larger, 0 for its own size.
    pub fn grow(mut self, by: f32) -> Self {
        self.grow = by;
        self
    }
    /// The symbol gives way to another (Reload to Stop).
    pub fn becoming(mut self, other: Option<Becoming>) -> Self {
        self.becoming = other;
        self
    }
    /// Tab hover-card actions share the material used by the pinned tiles.
    pub fn glass(mut self, enabled: bool) -> Self {
        self.glass = enabled;
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    /// The fill while selected; on the tinted shell this is a white wash.
    pub fn selected_fill(mut self, role: Role) -> Self {
        self.selected_fill = role;
        self
    }
    pub fn tone(mut self, role: Role) -> Self {
        self.tone = Some(role);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Drawn in place of the symbol (a playing tab's equaliser).
    pub fn art(mut self, art: impl IntoElement) -> Self {
        self.art = Some(art.into_any_element());
        self
    }
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let look = self.variant.look();
        let interaction = Interaction::of(&self.id, window, cx);
        let pressed = interaction.pressed(cx);
        let scale = interaction.scale(press_scale::ICON, window, cx);
        let focused = !self.disabled && window.last_input_was_keyboard() && interaction.focus.is_focused(window);
        let selected = self.selected.then_some(self.selected_fill);
        let tone = self.tone.unwrap_or(if self.disabled { Role::IconDisabled } else { look.icon });
        let over = !self.disabled && interaction.hovered(cx);
        let stir = use_stir((self.id.clone(), "icon"), &self.symbol, over, theme.reduce_motion, window, cx);
        // Where its own state has it already, on top of what the pointer does.
        let stir = stir.and(Stir { turn: self.turn, shift: (self.shift, 0.0), grow: self.grow });
        let glyph: AnyElement = match self.art {
            Some(art) => art,
            None => stirred_icon(self.symbol.clone(), tone, self.size.icon(), IconWeight::Medium, stir, &theme, window, cx),
        };
        let glyph = match self.becoming {
            Some(Becoming::Symbol { symbol, shown }) => {
                swap(glyph, icon(symbol, tone, self.size.icon(), IconWeight::Medium, &theme, window, cx), shown)
            }
            Some(Becoming::Tick { drawn, shown }) => swap(glyph, tick(drawn, self.size.icon(), Role::TextAccent, &theme), shown),
            None => glyph,
        };
        let side = pt(self.size.side());
        let glass = self.glass && theme.glass.on;
        let warm = warmed(&self.id, look.fill, look.hover, over && !pressed && selected.is_none(), &theme, window, cx);
        let button = div()
            .id(self.id.clone())
            .role(AxRole::Button)
            .aria_label(self.label.clone())
            .aria_disabled(self.disabled)
            .aria_selected(self.selected)
            .flex_none()
            .size(side)
            .radius(self.radius)
            .flex()
            .items_center()
            .justify_center()
            .map(|b| {
                if glass {
                    let state = row_state(over, pressed, self.selected);
                    b.relative().child(control_plate(self.radius.value(), state, None, &theme))
                } else if pressed || selected.is_some() {
                    b.fill(fill(look, selected, pressed), &theme)
                } else {
                    b.bg(warm)
                }
            })
            .border(pt(geometry::FOCUS_RING))
            .border_color(color(theme.colors.get(if focused { Role::FocusRing } else { Role::FillTransparent })))
            .when(self.disabled, |b| b.opacity(opacity::DISABLED))
            .child(div().scale(scale).child(glyph))
            .when_some(self.on_frame, |button, report| button.child(frame_probe(report)));
        let button = interaction.wire(button, !self.disabled);
        let button = with_tooltip(button, (self.id.clone(), "tip"), self.tip, window, cx);
        match (self.on_click, self.disabled) {
            (Some(handler), false) => button.on_click(pressing(&interaction, handler)),
            _ => button,
        }
    }
}

/// The small round action button of popover rows: dark for the row's main
/// action (pause, cancel, close), soft for the rest.
#[derive(IntoElement)]
pub struct RoundButton {
    id: ElementId,
    label: SharedString,
    symbol: SharedString,
    soft: bool,
    disabled: bool,
    on_click: Option<OnClick>,
}

debug_fields!(RoundButton { id, label, symbol, soft, disabled });

impl RoundButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, symbol: impl Into<SharedString>) -> Self {
        Self { id: id.into(), label: label.into(), symbol: symbol.into(), soft: false, disabled: false, on_click: None }
    }
    pub fn soft(mut self, soft: bool) -> Self {
        self.soft = soft;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for RoundButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let pressed = interaction.pressed(cx);
        let scale = interaction.scale(press_scale::TILE, window, cx);
        let focused = !self.disabled && window.last_input_was_keyboard() && interaction.focus.is_focused(window);
        let side = pt(geometry::ROUND);
        let (rest, glyph) = if self.soft { (Role::RoundSoft, Role::RoundSoftGlyph) } else { (Role::RoundFill, Role::RoundGlyph) };
        let over = self.soft && !self.disabled && interaction.hovered(cx);
        let plate = warmed(&self.id, rest, Role::FillControlHover, over, &theme, window, cx);
        let button = div()
            .id(self.id.clone())
            .role(AxRole::Button)
            .aria_label(self.label.clone())
            .aria_disabled(self.disabled)
            .flex_none()
            .size(side)
            .radius(Radius::Pill)
            .flex()
            .items_center()
            .justify_center()
            .scale(scale)
            .bg(plate)
            .border(pt(geometry::HAIRLINE))
            .border_color(color(theme.colors.get(if focused { Role::FocusRing } else { Role::FillTransparent })))
            .opacity(if self.disabled {
                opacity::DISABLED
            } else if pressed {
                opacity::PRESSED
            } else {
                1.0
            })
            .child(icon(self.symbol.clone(), glyph, IconSize::Tiny, IconWeight::Bold, &theme, window, cx));
        let button = interaction.wire(button, !self.disabled);
        match (self.on_click, self.disabled) {
            (Some(handler), false) => button.on_click(pressing(&interaction, handler)),
            _ => button,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selected_button_keeps_its_fill_when_pressed() {
        let look = ButtonVariant::Ghost.look();
        assert_eq!(fill(look, Some(Role::FillSelected), true), Role::FillSelected);
        assert_eq!(fill(look, None, true), Role::FillPressed);
        assert_eq!(fill(look, None, false), Role::FillTransparent);
    }

    #[test]
    fn variants_match_the_react_looks() {
        let primary = ButtonVariant::Primary.look();
        assert_eq!((primary.fill, primary.text), (Role::ButtonPrimary, Role::TextOnPrimary));
        let plate = ButtonVariant::Plate.look();
        assert_eq!((plate.fill, plate.hover, plate.pressed), (Role::FillTransparent, Role::FillControl, Role::FillControlHover));
    }
}

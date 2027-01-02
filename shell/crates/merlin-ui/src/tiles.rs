//! A panel of controls: tiles that do something, and tiles that say how
//! something is set and change it.

use std::rc::Rc;

use gpui::{AnyElement, App, ClickEvent, Div, ElementId, Role as AxRole, SharedString, Stateful, Window, div, prelude::*};
use merlin_theme::chrome::panel_tile;
use merlin_theme::motion::press_scale;
use merlin_theme::tokens::{geometry, opacity, page_controls as token, space};
use merlin_theme::{Rgba, Role, Theme};

use crate::act::lively_icon;
use crate::icon::{IconSize, IconWeight, icon};
use crate::motion::use_hover_fade;
use crate::press::Interaction;
use crate::stir::Stir;
use crate::style::{Radius, TextVariant, Tokens, Weight, color, pt, text, theme};
use crate::tooltip::{TooltipSpec, with_tooltip};
use crate::torch::Catches;
use crate::waiting::lit;

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The plate a tile is on, for something with more than one control in it.
pub fn tile_plate(theme: &Theme) -> Div {
    let look = panel_tile(theme);
    div()
        .relative()
        .h(pt(token::TILE))
        .radius(Radius::Tile)
        .bg(color(look.rest))
        .border(pt(token::LINE))
        .border_color(color(look.line))
        .child(Catches { round: Radius::Tile.value() })
}

/// What all tiles share: the plate that warms under the pointer, or is in
/// the accent colour while `on`, the ring for the keyboard, and the press.
struct Ground {
    id: ElementId,
    label: SharedString,
    on: bool,
    disabled: bool,
    on_click: Option<OnClick>,
}

impl Ground {
    fn render(
        self,
        mut face: Div,
        content: impl IntoElement,
        interaction: &Interaction,
        theme: &Theme,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let look = panel_tile(theme);
        let pressed = interaction.pressed(cx);
        let over = !self.disabled && interaction.hovered(cx);
        let warmth = use_hover_fade((self.id.clone(), "warmth"), over, theme.reduce_motion, window, cx) as f32;
        let accent = theme.colors.get(Role::Accent);
        let plate = match (self.on, pressed) {
            (true, false) => accent.towards(Rgba::WHITE, warmth * opacity::TILE_LIT),
            (true, true) => accent,
            (false, false) => look.rest.towards(look.hover, warmth),
            (false, true) => look.pressed,
        };
        let focused = !self.disabled && window.last_input_was_keyboard() && interaction.focus.is_focused(window);
        let line = if self.on { Rgba::TRANSPARENT } else { look.line };
        let corners = face.style().corner_radii.top_left.unwrap_or_default();
        let ring = div().absolute().inset_0().rounded(corners);
        let round = f32::from(corners.to_pixels(window.rem_size()));
        let tile = face
            .id(self.id)
            .role(AxRole::Button)
            .aria_label(self.label)
            .aria_disabled(self.disabled)
            .aria_selected(self.on)
            .relative()
            .bg(color(plate))
            .border(pt(token::LINE))
            .border_color(color(line))
            .child(Catches { round })
            .child(content)
            .when(focused, |tile| {
                tile.child(ring.border(pt(geometry::FOCUS_RING)).border_color(color(theme.colors.get(Role::FocusRing))))
            });
        let tile = interaction.wire(tile, !self.disabled);
        match (self.on_click, self.disabled) {
            (Some(handler), false) => {
                let tapped = interaction.clone();
                tile.on_click(move |event, window, cx| {
                    if matches!(event, ClickEvent::Keyboard(_)) {
                        tapped.tap(cx);
                    }
                    handler(event, window, cx);
                })
            }
            _ => tile,
        }
    }
}

/// A tile that does something: its icon, with its name beside it or in its
/// tooltip.
#[derive(IntoElement)]
pub struct Tile {
    id: ElementId,
    label: SharedString,
    symbol: SharedString,
    art: Option<AnyElement>,
    named: bool,
    bare: bool,
    on: bool,
    disabled: bool,
    round: bool,
    height: f32,
    face: bool,
    tone: Option<Role>,
    busy: bool,
    tip: Option<TooltipSpec>,
    on_click: Option<OnClick>,
}

debug_fields!(Tile { id, label, symbol, named, on, disabled });

impl Tile {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, symbol: impl Into<SharedString>) -> Self {
        let label: SharedString = label.into();
        Self {
            id: id.into(),
            tip: Some(TooltipSpec::new(label.clone())),
            label,
            symbol: symbol.into(),
            art: None,
            named: false,
            bare: false,
            on: false,
            disabled: false,
            round: false,
            height: token::TILE,
            face: false,
            tone: None,
            busy: false,
            on_click: None,
        }
    }
    /// Its name shows, so it needs no tooltip.
    pub fn named(mut self) -> Self {
        self.named = true;
        self.tip = None;
        self
    }
    /// Its name alone, without an icon.
    pub fn words(mut self) -> Self {
        self.bare = true;
        self.named()
    }
    pub fn tip(mut self, tip: Option<TooltipSpec>) -> Self {
        self.tip = tip;
        self
    }
    /// Drawn in place of the symbol.
    pub fn art(mut self, art: impl IntoElement) -> Self {
        self.art = Some(art.into_any_element());
        self
    }
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// As the buttons at the panel's foot are: lower, and a circle if `round`.
    pub fn foot(mut self, round: bool) -> Self {
        self.height = token::FOOT;
        self.round = round;
        self
    }
    /// A font to choose: taller, its letters and then its name from the left.
    pub fn face(mut self) -> Self {
        self.face = true;
        self.height = token::FACE;
        self.named()
    }
    pub fn tone(mut self, tone: Role) -> Self {
        self.tone = Some(tone);
        self
    }
    /// It is still finding out: a light passes over its name.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Tile {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let scale = interaction.scale(press_scale::CONTROL, window, cx);
        let over = !self.disabled && interaction.hovered(cx);
        let tone = self.tone.unwrap_or(if self.on { Role::TextOnAccent } else { Role::TextPrimary });
        let glyph = match self.art {
            Some(art) => Some(art),
            None if self.bare => None,
            None => Some(lively_icon(
                (self.id.clone(), "icon"),
                self.symbol,
                tone,
                IconSize::Medium,
                IconWeight::Medium,
                over,
                Stir::default(),
                &theme,
                window,
                cx,
            )),
        };
        let name = self.named.then(|| {
            let words = self.label.clone();
            let named = move |theme: &Theme| {
                text(words.clone(), TextVariant::Body, Some(tone), theme).weight(Weight::Medium).min_w_0().truncate()
            };
            lit((self.id.clone(), "name"), self.busy, named, window, cx)
        });
        let glyph = glyph.map(|glyph| {
            let room = div().flex_none().when(self.face, |room| room.w(pt(token::FACE_ROOM)));
            room.child(glyph)
        });
        let content = div()
            .min_w_0()
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(space::SM))
            .scale(scale)
            .when(self.disabled, |c| c.opacity(opacity::DISABLED))
            .children(glyph)
            .children(name);
        let face = div()
            .h(pt(self.height))
            .flex()
            .items_center()
            .map(|face| if self.face { face.justify_start() } else { face.justify_center() })
            .radius(match (self.round, self.face) {
                (true, _) => Radius::Pill,
                (_, true) => Radius::Card,
                _ => Radius::Tile,
            })
            .when(self.round, |face| face.w(pt(self.height)).flex_none())
            .when(self.named, |face| face.px(pt(if self.face { token::INSET } else { space::SM })));
        let ground =
            Ground { id: self.id.clone(), label: self.label, on: self.on, disabled: self.disabled, on_click: self.on_click };
        let tile = ground.render(face, content, &interaction, &theme, window, cx);
        with_tooltip(tile, (self.id, "tip"), self.tip, window, cx)
    }
}

/// A tile that says how something is set, and changes it: its icon in a
/// round that is in the accent colour while `on`, its name, and how it is.
#[derive(IntoElement)]
pub struct Fact {
    id: ElementId,
    title: SharedString,
    detail: SharedString,
    symbol: SharedString,
    on: bool,
    disabled: bool,
    tip: Option<TooltipSpec>,
    on_click: Option<OnClick>,
}

debug_fields!(Fact { id, title, detail, symbol, on, disabled });

impl Fact {
    pub fn new(
        id: impl Into<ElementId>,
        symbol: impl Into<SharedString>,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: detail.into(),
            symbol: symbol.into(),
            on: false,
            disabled: false,
            tip: None,
            on_click: None,
        }
    }
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    /// It can't be changed here; its detail says why.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(TooltipSpec::new(tip));
        self
    }
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Fact {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let scale = interaction.scale(press_scale::CONTROL, window, cx);
        let (plate, ink) = if self.on { (Role::Accent, Role::TextOnAccent) } else { (Role::FillControlHover, Role::TextPrimary) };
        let mark = div()
            .flex_none()
            .size(pt(token::MARK))
            .radius(Radius::Pill)
            .flex()
            .items_center()
            .justify_center()
            .fill(plate, &theme)
            .child(lively_icon(
                (self.id.clone(), "icon"),
                self.symbol,
                ink,
                IconSize::Small,
                IconWeight::Medium,
                !self.disabled && interaction.hovered(cx),
                Stir::default(),
                &theme,
                window,
                cx,
            ));
        let words = div()
            .min_w_0()
            .flex_1()
            .flex()
            .flex_col()
            .child(
                text(self.title.clone(), TextVariant::Label, Some(Role::TextPrimary), &theme).weight(Weight::Medium).truncate(),
            )
            .child(text(self.detail.clone(), TextVariant::Caption, Some(Role::TextSecondary), &theme).truncate());
        let content = div()
            .size_full()
            .min_w_0()
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(space::SM))
            .scale(scale)
            .when(self.disabled, |c| c.opacity(opacity::TILE_QUIET))
            .child(mark)
            .child(words);
        let face = div().h(pt(token::FACT)).px(pt(token::FACT_INSET)).radius(Radius::Card);
        let ground = Ground {
            id: self.id.clone(),
            label: format!("{}, {}", self.title, self.detail).into(),
            on: false,
            disabled: self.disabled,
            on_click: self.on_click,
        };
        let tile = ground.render(face, content, &interaction, &theme, window, cx);
        with_tooltip(tile, (self.id, "tip"), self.tip, window, cx)
    }
}

/// A small round button over the corner of what it belongs to, in the
/// accent colour while `on`.
#[derive(IntoElement)]
pub struct CornerButton {
    id: ElementId,
    label: SharedString,
    symbol: SharedString,
    on: bool,
    shown: f32,
    on_click: Option<OnClick>,
}

debug_fields!(CornerButton { id, label, symbol, on, shown });

impl CornerButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, symbol: impl Into<SharedString>) -> Self {
        Self { id: id.into(), label: label.into(), symbol: symbol.into(), on: false, shown: 1.0, on_click: None }
    }
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    /// How far it has come in, 0 to 1.
    pub fn shown(mut self, shown: f32) -> Self {
        self.shown = shown;
        self
    }
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for CornerButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let scale = interaction.scale(press_scale::TILE, window, cx);
        let (ground, ink) =
            if self.on { (Role::Accent, Role::TextOnAccent) } else { (Role::SurfacePopoverSolid, Role::IconPrimary) };
        let tip = TooltipSpec::new(self.label.clone());
        let button = div()
            .id(self.id.clone())
            .role(AxRole::Button)
            .aria_label(self.label)
            .absolute()
            .top(pt(-space::XS))
            .right(pt(-space::XS))
            .size(pt(token::PIN))
            .radius(Radius::Pill)
            .fill(ground, &theme)
            .opacity(self.shown)
            .scale(scale)
            .flex()
            .items_center()
            .justify_center()
            .child(icon(self.symbol, ink, IconSize::Tiny, IconWeight::Semibold, &theme, window, cx));
        let button = interaction.wire(button, true);
        let button = with_tooltip(button, (self.id, "tip"), Some(tip), window, cx);
        button.when_some(self.on_click, |button, handler| button.on_click(move |event, window, cx| handler(event, window, cx)))
    }
}

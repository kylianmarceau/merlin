//! Tokens as GPUI styles (`Box.tsx`, `Text.tsx`): components name a space,
//! a radius, a colour role or a type style, never a value. The window's
//! theme is a GPUI global, set by its owner and read with [`theme`].

use std::sync::Arc;

use gpui::{App, Div, FontWeight, Global, Hsla, Pixels, SharedString, Styled, div, prelude::*, px};
use merlin_theme::tokens::{font, geometry, radius, space};
use merlin_theme::{Rgba, Role, Theme};

/// A theme colour as GPUI draws it.
pub fn color(c: Rgba) -> Hsla {
    let [r, g, b, a] = c.unit();
    gpui::Rgba { r, g, b, a }.into()
}

/// Points as GPUI pixels; for token values only.
pub fn pt(value: f32) -> Pixels {
    px(value)
}

/// The theme every GPUI window draws with until it has its own.
#[derive(Clone, Debug, Default)]
pub struct CurrentTheme(pub Arc<Theme>);

impl Global for CurrentTheme {}

/// The current theme.
pub fn theme(cx: &App) -> Arc<Theme> {
    cx.try_global::<CurrentTheme>().map(|t| t.0.clone()).unwrap_or_default()
}

/// Sets the theme and redraws every window.
pub fn set_theme(theme: Theme, cx: &mut App) {
    cx.set_global(CurrentTheme(Arc::new(theme)));
    cx.refresh_windows();
}

/// `space` in `tokens.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    None,
    Hair,
    Xs,
    Sm,
    Md,
    Lg,
    Xl,
    Xxl,
    Huge,
}

impl Space {
    pub const fn value(self) -> f32 {
        match self {
            Self::None => space::NONE,
            Self::Hair => space::HAIR,
            Self::Xs => space::XS,
            Self::Sm => space::SM,
            Self::Md => space::MD,
            Self::Lg => space::LG,
            Self::Xl => space::XL,
            Self::Xxl => space::XXL,
            Self::Huge => space::HUGE,
        }
    }

    pub fn px(self) -> Pixels {
        pt(self.value())
    }
}

/// `radius` in `tokens.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Radius {
    None,
    Xs,
    Sm,
    Control,
    Row,
    Field,
    /// The toolbar's address field.
    Address,
    Tile,
    Tab,
    Card,
    Window,
    Panel,
    Popover,
    Dialog,
    Bubble,
    BubbleRow,
    Pill,
}

impl Radius {
    pub const fn value(self) -> f32 {
        match self {
            Self::None => radius::NONE,
            Self::Xs => radius::XS,
            Self::Sm => radius::SM,
            Self::Control => radius::CONTROL,
            Self::Row => radius::ROW,
            Self::Field => radius::FIELD,
            Self::Address => radius::ADDRESS,
            Self::Tile => radius::TILE,
            Self::Tab => radius::TAB,
            Self::Card => radius::CARD,
            Self::Window => radius::WINDOW,
            Self::Panel => radius::PANEL,
            Self::Popover => radius::POPOVER,
            Self::Dialog => radius::DIALOG,
            Self::Bubble => radius::BUBBLE,
            Self::BubbleRow => radius::BUBBLE_ROW,
            Self::Pill => radius::PILL,
        }
    }
}

/// Token-only styling for any GPUI element.
pub trait Tokens: Styled + Sized {
    fn gap_t(self, s: Space) -> Self {
        self.gap(s.px())
    }
    fn pad(self, s: Space) -> Self {
        self.p(s.px())
    }
    fn pad_x(self, s: Space) -> Self {
        self.px(s.px())
    }
    fn pad_y(self, s: Space) -> Self {
        self.py(s.px())
    }
    fn pad_top(self, s: Space) -> Self {
        self.pt(s.px())
    }
    fn pad_bottom(self, s: Space) -> Self {
        self.pb(s.px())
    }
    fn pad_left(self, s: Space) -> Self {
        self.pl(s.px())
    }
    fn pad_right(self, s: Space) -> Self {
        self.pr(s.px())
    }
    fn margin_x(self, s: Space) -> Self {
        self.mx(s.px())
    }
    fn margin_y(self, s: Space) -> Self {
        self.my(s.px())
    }
    /// A background in a colour role.
    fn fill(self, role: Role, theme: &Theme) -> Self {
        self.bg(color(theme.colors.get(role)))
    }
    /// A hairline edge in a colour role.
    fn edge(self, role: Role, theme: &Theme) -> Self {
        self.border(pt(geometry::HAIRLINE)).border_color(color(theme.colors.get(role)))
    }
    fn edge_bottom(self, role: Role, theme: &Theme) -> Self {
        self.border_b(pt(geometry::HAIRLINE)).border_color(color(theme.colors.get(role)))
    }
    fn edge_top(self, role: Role, theme: &Theme) -> Self {
        self.border_t(pt(geometry::HAIRLINE)).border_color(color(theme.colors.get(role)))
    }
    fn edge_right(self, role: Role, theme: &Theme) -> Self {
        self.border_r(pt(geometry::HAIRLINE)).border_color(color(theme.colors.get(role)))
    }
    fn radius(self, r: Radius) -> Self {
        self.rounded(pt(r.value()))
    }
    /// Text in a colour role.
    fn tone(self, role: Role, theme: &Theme) -> Self {
        self.text_color(color(theme.colors.get(role)))
    }
    /// Text in a weight of the type scale (`Text.tsx`'s `weight`).
    fn weight(self, weight: Weight) -> Self {
        self.font_weight(FontWeight(weight.value()))
    }
    /// Text in a type style.
    fn type_style(self, variant: TextVariant) -> Self {
        let style = variant.style();
        let mut this = self.text_size(pt(style.size)).line_height(pt(style.line)).font_weight(FontWeight(style.weight));
        if let Some(family) = style.family {
            this = this.font_family(family);
        }
        this
    }
}

impl<T: Styled> Tokens for T {}

/// A weight from the type scale, to set apart from a style's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    Semibold,
    Bold,
}

impl Weight {
    pub fn value(self) -> f32 {
        use merlin_theme::tokens::font::weight;
        match self {
            Self::Regular => weight::REGULAR,
            Self::Medium => weight::MEDIUM,
            Self::Semibold => weight::SEMIBOLD,
            Self::Bold => weight::BOLD,
        }
    }
}

/// A type style (`Text.tsx`'s variants).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextVariant {
    Micro,
    Caption,
    Label,
    Body,
    BodyStrong,
    Callout,
    CalloutStrong,
    Title,
    Headline,
    Display,
    Greeting,
    Input,
    /// Uppercase popover and panel headings.
    Section,
    /// Sentence-case group headings.
    Group,
    Mono,
    /// A popover row's title and its detail line.
    Row,
    RowDetail,
}

/// A type style's values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeStyle {
    pub size: f32,
    pub line: f32,
    pub weight: f32,
    pub tracking: f32,
    pub family: Option<&'static str>,
}

impl TextVariant {
    pub fn style(self) -> TypeStyle {
        use font::{line, size, tracking, weight};
        let plain = |size, line| TypeStyle { size, line, weight: weight::REGULAR, tracking: tracking::NORMAL, family: None };
        match self {
            Self::Micro => TypeStyle { weight: weight::MEDIUM, ..plain(size::MICRO, line::MICRO) },
            Self::Caption | Self::RowDetail => plain(size::CAPTION, line::CAPTION),
            Self::Label => TypeStyle { weight: weight::MEDIUM, ..plain(size::LABEL, line::LABEL) },
            Self::Body => plain(size::BODY, line::BODY),
            Self::BodyStrong => TypeStyle { weight: weight::SEMIBOLD, ..plain(size::BODY, line::BODY) },
            Self::Callout => plain(size::CALLOUT, line::CALLOUT),
            Self::CalloutStrong => TypeStyle { weight: weight::MEDIUM, ..plain(size::CALLOUT, line::CALLOUT) },
            Self::Title => TypeStyle { weight: weight::SEMIBOLD, tracking: tracking::SNUG, ..plain(size::TITLE, line::TITLE) },
            Self::Headline => {
                TypeStyle { weight: weight::SEMIBOLD, tracking: tracking::SNUG, ..plain(size::HEADLINE, line::HEADLINE) }
            }
            Self::Display => {
                TypeStyle { weight: weight::SEMIBOLD, tracking: tracking::TIGHT, ..plain(size::DISPLAY, line::DISPLAY) }
            }
            Self::Greeting => {
                TypeStyle { family: Some(font::SERIF), tracking: tracking::SNUG, ..plain(size::GREETING, line::GREETING) }
            }
            Self::Input => plain(size::INPUT, line::INPUT),
            Self::Section => {
                TypeStyle { weight: weight::SEMIBOLD, tracking: tracking::WIDE, ..plain(size::CAPTION, line::CAPTION) }
            }
            Self::Row => plain(size::BODY, line::ROW),
            Self::Group => TypeStyle { weight: weight::SEMIBOLD, ..plain(size::CAPTION, line::CAPTION) },
            Self::Mono => TypeStyle { family: Some(font::MONO), ..plain(size::LABEL, line::LABEL) },
        }
    }

    /// The colour a style takes unless told otherwise.
    pub const fn default_tone(self) -> Role {
        match self {
            Self::Section => Role::SectionLabel,
            Self::Group => Role::GroupLabel,
            Self::Caption | Self::Micro | Self::RowDetail => Role::TextSecondary,
            _ => Role::TextPrimary,
        }
    }
}

/// Text in a type style and colour role (`Text.tsx`). Section headings
/// show in capitals.
pub fn text(content: impl Into<SharedString>, variant: TextVariant, tone: Option<Role>, theme: &Theme) -> Div {
    let content: SharedString = content.into();
    let content: SharedString = if variant == TextVariant::Section { content.to_uppercase().into() } else { content };
    div().type_style(variant).tone(tone.unwrap_or(variant.default_tone()), theme).child(content)
}

/// A paragraph that begins with strong words.
pub fn lead_text(lead: &str, rest: &str, variant: TextVariant, theme: &Theme) -> Div {
    let strong = gpui::HighlightStyle { font_weight: Some(FontWeight(Weight::Semibold.value())), ..Default::default() };
    let words = gpui::StyledText::new(format!("{lead}{rest}")).with_highlights([(0..lead.len(), strong)]);
    div().type_style(variant).tone(variant.default_tone(), theme).child(words)
}

/// How wide `content` is in `variant`, on one line.
pub fn text_width(content: &SharedString, variant: TextVariant, window: &gpui::Window) -> f32 {
    let style = variant.style();
    measured(content, style, FontWeight(style.weight), window)
}

/// [`text_width`] in a weight and size of its own.
pub fn text_size_width(content: &SharedString, variant: TextVariant, weight: Weight, size: f32, window: &gpui::Window) -> f32 {
    measured(content, TypeStyle { size, ..variant.style() }, FontWeight(weight.value()), window)
}

fn measured(content: &SharedString, style: TypeStyle, weight: FontWeight, window: &gpui::Window) -> f32 {
    let mut text = window.text_style();
    text.font_weight = weight;
    if let Some(family) = style.family {
        text.font_family = family.into();
    }
    let run = gpui::TextRun {
        len: content.len(),
        font: text.font(),
        // Measuring only: the colour is never drawn.
        color: gpui::Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(window.text_system().shape_line(content.clone(), px(style.size), &[run], None).width)
}

/// Words a screen reader (and the e2e suite) can read, as a native label's
/// are: GPUI keeps text out of the accessibility tree unless it has an
/// element id, so `element`, showing `words`, becomes a labelled static text.
/// `id` must be unique among its siblings.
pub fn spoken(element: Div, id: impl Into<gpui::ElementId>, words: impl Into<SharedString>) -> gpui::Stateful<Div> {
    element.id(id).role(gpui::Role::Label).aria_label(words.into())
}

/// Draws `child` with `theme` instead of the window's (`ThemeScope` in
/// `theme.tsx`): a part that keeps its own look, such as the error
/// boundary, Settings' preview of a style, or the gallery's light and dark
/// columns side by side.
///
/// Components read the theme as they render, lay out and paint, so the
/// scope holds for those phases. Layers they defer to the window's top
/// (pop-overs, tooltips) and listeners that run later see the window's.
pub struct ThemeScope {
    theme: Arc<Theme>,
    child: gpui::AnyElement,
}

impl std::fmt::Debug for ThemeScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ThemeScope").field("mode", &self.theme.mode).finish_non_exhaustive()
    }
}

impl ThemeScope {
    pub fn new(theme: Theme, child: impl IntoElement) -> Self {
        Self { theme: Arc::new(theme), child: child.into_any_element() }
    }

    /// Runs `body` with the scope's theme as the current one.
    fn within<R>(theme: &Arc<Theme>, cx: &mut App, body: impl FnOnce(&mut App) -> R) -> R {
        let outer = cx.try_global::<CurrentTheme>().cloned();
        cx.set_global(CurrentTheme(theme.clone()));
        let result = body(cx);
        match outer {
            Some(outer) => cx.set_global(outer),
            None => {
                cx.remove_global::<CurrentTheme>();
            }
        }
        result
    }
}

impl gpui::Element for ThemeScope {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut gpui::Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, ()) {
        let theme = self.theme.clone();
        let child = &mut self.child;
        (Self::within(&theme, cx, |cx| child.request_layout(window, cx)), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<Pixels>,
        _: &mut (),
        window: &mut gpui::Window,
        cx: &mut App,
    ) {
        let theme = self.theme.clone();
        let child = &mut self.child;
        Self::within(&theme, cx, |cx| {
            child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut gpui::Window,
        cx: &mut App,
    ) {
        let theme = self.theme.clone();
        let child = &mut self.child;
        Self::within(&theme, cx, |cx| child.paint(window, cx));
    }
}

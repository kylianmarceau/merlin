//! Every primitive in light and dark, side by side, to compare with the
//! React shell's components at the same size and appearance (phase 2's
//! gate). `MERLIN_GPUI_GALLERY=1` opens it beside the first browser window.
//!
//! Each column is a [`ThemeScope`], so both appearances draw at once.
//! Pop-overs, dialogs and sheets are layers at the window's top, outside a
//! scope; they draw in the window's own appearance.

use gpui::{AnyElement, App, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, prelude::*};
use merlin_protocol::Appearance;
use merlin_protocol::vocabulary::AppearanceMode;
use merlin_theme::tokens::geometry;
use merlin_theme::{Role, Theme};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton, IconButtonSize, RoundButton};
use crate::controls::{Checkbox, PopUp, Segment, Segmented, Toggle};
use crate::feedback::{BadgeTone, NoticeTone, ProgressRing, badge, empty_state, equaliser, icon_tile, notice};
use crate::field::{Field, FieldSize, TextField};
use crate::overlay::{FormRow, form_group, section_header};
use crate::progress::ProgressBar;
use crate::rows::{ListRow, MenuRow, PopoverRow, menu_section, menu_separator, popover_body};
use crate::rule::{DashedRule, Divider, KeyCap};
use crate::slider::Slider;
use crate::style::{Space, TextVariant, ThemeScope, Tokens, pt, text, theme};
use crate::surface::{Arrow, Panel, PopoverSurface};
use crate::waiting::{TilesSize, tiles};

/// What the gallery's controls are set to; both columns share it.
#[derive(Debug)]
pub struct Gallery {
    toggle: bool,
    check: bool,
    slider: f64,
    segment: u8,
    choice: SharedString,
    /// Each field its own: one entity drawn twice would be one accessibility
    /// node in two places.
    fields: [Entity<TextField>; 4],
}

impl Gallery {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let field = |cx: &mut Context<Self>| cx.new(|cx| TextField::new("Search or enter address", cx));
        Self {
            toggle: true,
            check: false,
            slider: 0.4,
            segment: 1,
            choice: "fern".into(),
            fields: [field(cx), field(cx), field(cx), field(cx)],
        }
    }
}

impl Render for Gallery {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let base = theme(cx);
        let look = |mode| {
            let appearance = Appearance { mode, accent: base.accent, reduce_motion: base.reduce_motion };
            Theme::resolve(&appearance, false, false, base.glass.clone())
        };
        let gallery = cx.entity();
        let column =
            |mode: AppearanceMode, index: usize| ThemeScope::new(look(mode), Column { gallery: gallery.clone(), mode, index });
        div().id("gallery").size_full().overflow_y_scroll().child(
            div().flex().flex_row().w_full().child(column(AppearanceMode::Light, 0)).child(column(AppearanceMode::Dark, 1)),
        )
    }
}

/// One appearance's column, rendered inside its scope.
#[derive(IntoElement)]
struct Column {
    gallery: Entity<Gallery>,
    mode: AppearanceMode,
    index: usize,
}

impl std::fmt::Debug for Column {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Column").field("mode", &self.mode).finish_non_exhaustive()
    }
}

fn section(title: &str, theme: &Theme, children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_t(Space::Sm)
        .child(text(SharedString::from(title.to_owned()), TextVariant::Section, Some(Role::TextSecondary), theme))
        .children(children)
        .into_any_element()
}

fn row(children: Vec<AnyElement>) -> AnyElement {
    div().flex().flex_row().flex_wrap().items_center().gap_t(Space::Sm).children(children).into_any_element()
}

impl RenderOnce for Column {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let state = self.gallery.read(cx);
        let (toggle, check, slider, segment, choice) =
            (state.toggle, state.check, state.slider, state.segment, state.choice.clone());
        let (field, large) = (state.fields[self.index * 2].clone(), state.fields[self.index * 2 + 1].clone());
        let id = |name: &str| SharedString::from(format!("{}-{name}", self.index));
        let g = self.gallery.clone();

        let type_styles = [
            TextVariant::Micro,
            TextVariant::Caption,
            TextVariant::Label,
            TextVariant::Body,
            TextVariant::BodyStrong,
            TextVariant::Callout,
            TextVariant::CalloutStrong,
            TextVariant::Title,
            TextVariant::Headline,
            TextVariant::Display,
            TextVariant::Section,
            TextVariant::Group,
            TextVariant::Mono,
            TextVariant::Row,
            TextVariant::RowDetail,
        ]
        .into_iter()
        .map(|variant| text(format!("{variant:?} — The quick brown fox"), variant, None, &theme).into_any_element())
        .collect();

        let variants = [
            ButtonVariant::Primary,
            ButtonVariant::Secondary,
            ButtonVariant::Outline,
            ButtonVariant::Ghost,
            ButtonVariant::Plate,
            ButtonVariant::Danger,
            ButtonVariant::DangerGhost,
        ];
        let buttons = variants
            .into_iter()
            .map(|variant| Button::new(id(&format!("{variant:?}")), format!("{variant:?}")).variant(variant).into_any_element())
            .collect();
        let sizes = [ButtonSize::Small, ButtonSize::Regular, ButtonSize::Large]
            .into_iter()
            .map(|size| Button::new(id(&format!("{size:?}")), format!("{size:?}")).icon("plus").size(size).into_any_element())
            .collect();
        let icon_buttons = [IconButtonSize::Small, IconButtonSize::Card, IconButtonSize::Compact, IconButtonSize::Regular]
            .into_iter()
            .map(|size| IconButton::new(id(&format!("icon-{size:?}")), "Reload", "arrow.clockwise").size(size).into_any_element())
            .chain([RoundButton::new(id("round"), "Back", "chevron.left").into_any_element()])
            .collect();

        let (g1, g2, g3, g4, g5) = (g.clone(), g.clone(), g.clone(), g.clone(), g.clone());
        let controls = vec![
            row(vec![
                Toggle::new(id("toggle"), "Toggle", toggle)
                    .on_change(move |on, _, cx| {
                        g1.update(cx, |s, cx| {
                            s.toggle = on;
                            cx.notify();
                        })
                    })
                    .into_any_element(),
                Toggle::new(id("toggle-off"), "Disabled", false).disabled(true).into_any_element(),
                Checkbox::new(id("check"), "Checkbox", check)
                    .on_change(move |on, _, cx| {
                        g2.update(cx, |s, cx| {
                            s.check = on;
                            cx.notify();
                        })
                    })
                    .into_any_element(),
            ]),
            Segmented::new(
                id("segments"),
                "Segments",
                segment,
                vec![Segment::new(0u8, "Sidebar"), Segment::new(1, "Strip"), Segment::new(2, "Both")],
            )
            .on_change(move |value, _, cx| {
                g3.update(cx, |s, cx| {
                    s.segment = value;
                    cx.notify();
                })
            })
            .into_any_element(),
            Slider::new(id("slider"), "Transparency", slider, format!("{:.0}%", slider * 100.0))
                .on_change(move |value, _, cx| {
                    g4.update(cx, |s, cx| {
                        s.slider = value;
                        cx.notify();
                    })
                })
                .into_any_element(),
            PopUp::new(
                id("popup"),
                "Accent",
                choice,
                vec![("fern".into(), "Fern".into()), ("ocean".into(), "Ocean".into()), ("ember".into(), "Ember".into())],
            )
            .on_change(move |value, _, cx| {
                g5.update(cx, |s, cx| {
                    s.choice = value;
                    cx.notify();
                })
            })
            .into_any_element(),
            Field::new(field.clone()).icon("magnifyingglass").into_any_element(),
            Field::new(large).size(FieldSize::Large).pill(false).into_any_element(),
        ];

        let menu = Panel::new()
            .w(pt(geometry::POPOVER))
            .child(
                popover_body(Space::Hair)
                    .child(menu_section("Section", None, &theme))
                    .child(MenuRow::new(id("menu-1"), "New Tab").icon("plus").shortcut("⌘T"))
                    .child(MenuRow::new(id("menu-2"), "Disabled").disabled(true))
                    .child(menu_separator(&theme))
                    .child(PopoverRow::new(id("prow"), "Popover row").detail("Its detail line"))
                    .child(ListRow::new(id("lrow"), "List row").detail("example.com")),
            )
            .into_any_element();
        let bubble = div()
            .relative()
            .w(pt(geometry::POPOVER))
            .child(PopoverSurface::new().arrow(Arrow::Top, geometry::POPOVER / 2.0))
            .child(div().pad(Space::Md).child(text("A bubble with an arrow", TextVariant::Body, None, &theme)))
            .into_any_element();

        let feedback = vec![
            notice(id("info"), NoticeTone::Info, "Information", window, cx).into_any_element(),
            notice(id("warning"), NoticeTone::Warning, "A warning", window, cx).into_any_element(),
            notice(id("error"), NoticeTone::Error, "Something went wrong", window, cx).into_any_element(),
            row(vec![
                badge("3", BadgeTone::Accent, &theme).into_any_element(),
                badge("New", BadgeTone::Neutral, &theme).into_any_element(),
                badge("!", BadgeTone::Danger, &theme).into_any_element(),
                KeyCap("⌘".into()).into_any_element(),
                KeyCap("K".into()).into_any_element(),
                ProgressRing::new(id("ring"), Some(0.6), geometry::ICON * 2.0).into_any_element(),
                tiles(id("tiles"), TilesSize::Small).into_any_element(),
                tiles(id("tiles-large"), TilesSize::Large).into_any_element(),
                equaliser(id("eq"), true, Role::Accent, window, cx).into_any_element(),
                icon_tile("star.fill", Role::Accent, Role::AccentSoft, false, window, cx).into_any_element(),
            ]),
            ProgressBar::new(id("track"), Some(0.45)).into_any_element(),
            ProgressBar::new(id("track-busy"), None).into_any_element(),
            ProgressBar::new(id("track-paused"), Some(0.3)).paused(true).into_any_element(),
            Divider::horizontal().into_any_element(),
            DashedRule::new().into_any_element(),
            empty_state("tray", "Nothing here yet", Some("An empty state's detail.".into()), None, window, cx).into_any_element(),
        ];

        let form = vec![
            section_header("Section header", Some("Its detail".into()), None, &theme).into_any_element(),
            form_group(
                id("form"),
                Some("Form group".into()),
                Some("Rows of settings".into()),
                None,
                vec![
                    FormRow::new(id("form-1"), "A setting")
                        .detail("What it does")
                        .control(Toggle::new(id("form-t"), "A setting", toggle))
                        .into_any_element(),
                    FormRow::new(id("form-2"), "Another").control(KeyCap("⌥".into())).into_any_element(),
                ],
                window,
                cx,
            )
            .into_any_element(),
        ];

        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_t(Space::Xl)
            .pad(Space::Xl)
            .fill(Role::WindowBackground, &theme)
            .child(text(format!("{:?}", self.mode), TextVariant::Headline, None, &theme))
            .child(section("Type", &theme, type_styles))
            .child(section(
                "Fade",
                &theme,
                vec![row(vec![
                    div()
                        .w(pt(geometry::SLIDER))
                        .type_style(TextVariant::Body)
                        .tone(Role::TextPrimary, &theme)
                        .child(crate::fade::fade_text("A track title far too long to fit"))
                        .into_any_element(),
                    div()
                        .w(pt(geometry::SLIDER))
                        .type_style(TextVariant::Body)
                        .tone(Role::TextPrimary, &theme)
                        .child(crate::fade::fade_text("Short"))
                        .into_any_element(),
                ])],
            ))
            .child(section("Buttons", &theme, vec![row(buttons), row(sizes), row(icon_buttons)]))
            .child(section("Controls", &theme, controls))
            .child(section("Rows and surfaces", &theme, vec![row(vec![menu, bubble])]))
            .child(section("Feedback", &theme, feedback))
            .child(section("Forms", &theme, form))
    }
}

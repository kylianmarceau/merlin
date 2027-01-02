//! Modal and centred overlays (`Dialog.tsx`, `Sheet.tsx`,
//! `CenteredPopup.tsx`, `Form.tsx`): a blocking question on glass over a
//! dimmed window, a sheet with its sections, the command menu's pop-up and
//! the settings form's groups and rows.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, Entity, FocusHandle, Focusable, FontWeight, Role as AxRole, SharedString, Window,
    div, prelude::*,
};
use merlin_theme::chrome::{GlassRole, panel_theme, sheet_theme};
use merlin_theme::motion::{curve, duration, presence};
use merlin_theme::tokens::{font, geometry, opacity, space};
use merlin_theme::{Role, Theme};
use smallvec::SmallVec;

use crate::button::{IconButton, RoundButton};
use crate::dismiss::{self, CloseReason};
use crate::feedback::shake;
use crate::field::TextField;
use crate::highlight::Highlight;
use crate::icon::{IconSize, IconWeight, icon};
use crate::leaving::Ghost;
use crate::motion::{use_deadline, use_eased, use_popup, use_presence, use_tween};
use crate::press::Interaction;
use crate::results::Stand;
use crate::rows::POPOVER_INSET;
use crate::rule::KeyCap;
use crate::style::{Radius, Space, TextVariant, ThemeScope, Tokens, color, pt, text, theme};
use crate::surface::{Elevation, Panel};

type OnClose = Rc<dyn Fn(&mut Window, &mut App)>;
type OnChoose = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;
type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The dimmed window behind a modal; a press on it calls `on_press`.
fn scrim(id: ElementId, progress: f64, on_press: Option<OnClose>, theme: &Theme) -> impl IntoElement {
    div()
        .id(id)
        .absolute()
        .inset_0()
        .fill(Role::Scrim, theme)
        .opacity(progress.clamp(0.0, 1.0) as f32)
        .occlude()
        .when_some(on_press, |scrim, press| scrim.on_click(move |_, window, cx| press(window, cx)))
}

/// Where a dialog drops from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogPlace {
    /// Window questions.
    #[default]
    Center,
    /// From the top of the page, like a page's own alert.
    Top,
}

/// The theme a dialog's content draws with. Content that picks its colours
/// before the dialog lays it out has to ask for it.
pub fn dialog_theme(cx: &App) -> Theme {
    sheet_theme(&theme(cx))
}

/// A blocking question on glass over a dimmed window, with its pill actions
/// at the bottom right. Escape closes it.
#[derive(IntoElement)]
pub struct Dialog {
    id: ElementId,
    open: bool,
    title: SharedString,
    subtitle: Option<SharedString>,
    actions: SmallVec<[AnyElement; 2]>,
    on_close: Option<OnClose>,
    place: DialogPlace,
    width: f32,
    dismiss_on_scrim: bool,
    bare: bool,
    leaving: bool,
    children: SmallVec<[AnyElement; 2]>,
}

debug_fields!(Dialog { id, open, title, subtitle, place, width, dismiss_on_scrim, bare });

impl Dialog {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, open: bool) -> Self {
        Self {
            id: id.into(),
            open,
            title: title.into(),
            subtitle: None,
            actions: SmallVec::new(),
            on_close: None,
            place: DialogPlace::Center,
            width: geometry::DIALOG,
            dismiss_on_scrim: false,
            bare: false,
            leaving: false,
            children: SmallVec::new(),
        }
    }
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
    /// Shows a close button, and Escape calls it.
    pub fn on_close(mut self, close: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(close));
        self
    }
    pub fn place(mut self, place: DialogPlace) -> Self {
        self.place = place;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    pub fn dismiss_on_scrim(mut self, dismiss: bool) -> Self {
        self.dismiss_on_scrim = dismiss;
        self
    }
    /// Its owner has let it go but still draws what it showed
    /// ([`crate::leaving::use_held`]), so it fades back and takes no more
    /// presses. Without it, closing removes it at once.
    pub fn leaving(mut self, leaving: bool) -> Self {
        self.leaving = leaving;
        self
    }
    /// The content draws its own heading.
    pub fn bare(mut self, bare: bool) -> Self {
        self.bare = bare;
        self
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Registers Escape (only) for an open modal.
fn escape_closes(id: ElementId, close: &Option<OnClose>, window: &mut Window, cx: &mut App) {
    if let Some(close) = close.clone() {
        dismiss::register(
            id,
            true,
            Rc::new(move |reason, window, cx| {
                if reason == CloseReason::Escape {
                    close(window, cx);
                }
            }),
            window,
            cx,
        );
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = dialog_theme(cx);
        let kind = if self.place == DialogPlace::Top { presence::POPOVER } else { presence::DIALOG };
        // An owner that drops the fields and actions on close has the surface
        // removed with them, so a blank card and scrim cannot flash.
        let reduce = theme.reduce_motion || !(self.open || self.leaving);
        let progress = use_presence((self.id.clone(), "presence"), self.open, kind, reduce, window, cx);
        let Some(progress) = progress else {
            return div().into_any_element();
        };
        let (title, subtitle) = (self.title, self.subtitle);
        if !self.leaving {
            escape_closes((self.id.clone(), "escape").into(), &self.on_close, window, cx);
        }
        let scrim_close = self.on_close.clone().filter(|_| self.dismiss_on_scrim);
        let heading = (!self.bare).then(|| {
            div()
                .flex_none()
                .flex()
                .flex_row()
                .items_start()
                .gap_t(Space::Md)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_t(Space::Xs)
                        .child(text(title.clone(), TextVariant::Title, None, &theme))
                        .children(subtitle.map(|s| text(s, TextVariant::Body, Some(Role::TextSecondary), &theme).line_clamp(2))),
                )
                .children(self.on_close.clone().map(|close| {
                    RoundButton::new((self.id.clone(), "close"), "Close", "xmark")
                        .soft(true)
                        .on_click(move |_, window, cx| close(window, cx))
                }))
        });
        let content = div()
            .min_h_0()
            .flex_shrink_1()
            .flex()
            .flex_col()
            .px(pt(POPOVER_INSET))
            .pt(pt(POPOVER_INSET - space::HAIR))
            .pb(pt(space::MD + space::HAIR))
            .gap_t(Space::Md)
            .children(heading)
            .child(
                div()
                    .id((self.id.clone(), "scroll"))
                    .flex_shrink_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_t(Space::Md)
                    .children(self.children),
            )
            .when(!self.actions.is_empty(), |content| {
                content.child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .justify_end()
                        .gap_t(Space::Sm)
                        .pad_top(Space::Xs)
                        .children(self.actions),
                )
            });
        let (opacity, shift, scale) = kind.style(progress, false);
        let panel = Panel::new()
            .glass(GlassRole::Sheet)
            .fill(Role::SurfaceDialog)
            .radius(Radius::Dialog)
            .elevation(Elevation::Dialog)
            .flex()
            .flex_col()
            .min_h_0()
            .flex_shrink_1()
            .child(ThemeScope::new(theme.clone(), content));
        let card = div()
            .id(self.id.clone())
            .role(AxRole::Dialog)
            .aria_label(title)
            .w(pt(self.width))
            .max_w(gpui::relative(0.9))
            .max_h(gpui::relative(0.85))
            .flex()
            .flex_col()
            .opacity(opacity as f32)
            .mt(pt(shift as f32))
            .scale(scale as f32)
            .occlude()
            .child(panel);
        let dialog = div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .when(self.place == DialogPlace::Center, |frame| frame.justify_center())
            .when(self.place == DialogPlace::Top, |frame| frame.pt(pt(space::SM + space::XS)))
            .child(scrim((self.id, "scrim").into(), progress, scrim_close, &theme))
            .child(card);
        Ghost::new(self.leaving, dialog).into_any_element()
    }
}

/// One section of a sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetSection {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: SharedString,
    pub badge: Option<SharedString>,
}

/// How a sheet shows its sections.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SheetNav {
    /// Icon tabs across the top, as Settings has.
    #[default]
    Tabs,
    /// A segmented control beside the title, as the library has.
    Segments,
}

/// A sheet: a large panel in the middle of the dimmed window, with its
/// sections along the top. A press on the scrim or Escape closes it; it
/// takes the keyboard as it opens.
#[derive(IntoElement)]
pub struct Sheet {
    id: ElementId,
    open: bool,
    title: SharedString,
    window_height: f32,
    sections: Vec<SheetSection>,
    section: SharedString,
    on_section: OnChoose,
    on_close: OnClose,
    nav: Option<SheetNav>,
    fill: Role,
    width: f32,
    height: f32,
    footer: Option<AnyElement>,
    leaving: bool,
    children: SmallVec<[AnyElement; 2]>,
}

debug_fields!(Sheet { id, open, title, window_height, sections, section, nav, width, height });

impl Sheet {
    /// A sheet without sections (`SheetFrame`).
    pub fn frame(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        open: bool,
        window_height: f32,
        fill: Role,
        on_close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            open,
            title: title.into(),
            window_height,
            sections: Vec::new(),
            section: SharedString::default(),
            on_section: Rc::new(|_, _, _| {}),
            on_close: Rc::new(on_close),
            nav: None,
            fill,
            width: geometry::SHEET_WIDTH,
            height: geometry::SHEET_HEIGHT,
            footer: None,
            leaving: false,
            children: SmallVec::new(),
        }
    }

    /// A sheet with `sections`, `section` chosen.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        open: bool,
        window_height: f32,
        on_close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            nav: Some(SheetNav::Tabs),
            fill: Role::SurfaceSheetBody,
            ..Self::frame(id, title, open, window_height, Role::SurfaceSheetBody, on_close)
        }
    }

    pub fn sections(
        mut self,
        sections: Vec<SheetSection>,
        section: impl Into<SharedString>,
        on_section: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.sections = sections;
        self.section = section.into();
        self.on_section = Rc::new(on_section);
        self
    }

    pub fn nav(mut self, nav: SheetNav) -> Self {
        self.fill = if nav == SheetNav::Tabs { Role::SurfaceSheetBody } else { Role::SurfaceSheet };
        self.nav = Some(nav);
        self
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// As [`Dialog::leaving`].
    pub fn leaving(mut self, leaving: bool) -> Self {
        self.leaving = leaving;
        self
    }

    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }
}

impl ParentElement for Sheet {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

fn icon_tab(
    id: ElementId,
    section: &SheetSection,
    selected: bool,
    choose: OnChoose,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let theme = theme(cx);
    let interaction = Interaction::of(&id, window, cx);
    let fill = if selected {
        Role::AccentSoft
    } else if interaction.hovered(cx) {
        Role::FillHover
    } else {
        Role::FillTransparent
    };
    let chosen = section.id.clone();
    let tab = div()
        .id(id)
        .role(AxRole::Tab)
        .aria_label(section.label.clone())
        .aria_selected(selected)
        .min_w(pt(geometry::SETTINGS_TAB))
        .px(pt(space::XS + space::HAIR))
        .h(pt(geometry::SETTINGS_TAB_HEIGHT))
        .radius(Radius::Field)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_t(Space::Xs)
        .fill(fill, &theme)
        .child(icon(
            section.icon.clone(),
            if selected { Role::AccentSoftText } else { Role::IconPrimary },
            IconSize::Large,
            IconWeight::Regular,
            &theme,
            window,
            cx,
        ))
        .child(
            text(
                section.label.clone(),
                TextVariant::Caption,
                Some(if selected { Role::AccentSoftText } else { Role::TextSecondary }),
                &theme,
            )
            .font_weight(FontWeight(font::weight::MEDIUM))
            .truncate(),
        )
        .on_click(move |_, window, cx| choose(chosen.clone(), window, cx));
    interaction.wire(tab, true)
}

fn segment_tab(
    id: ElementId,
    section: &SheetSection,
    selected: bool,
    choose: OnChoose,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let theme = theme(cx);
    let interaction = Interaction::of(&id, window, cx);
    let label = match &section.badge {
        Some(badge) => SharedString::from(format!("{}, {badge}", section.label)),
        None => section.label.clone(),
    };
    let chosen = section.id.clone();
    let fill = if selected {
        Role::FillSelectedStrong
    } else if interaction.pressed(cx) {
        Role::RowPressed
    } else if interaction.hovered(cx) {
        Role::FillHover
    } else {
        Role::FillTransparent
    };
    let face = Panel::new()
        .fill(fill)
        .border(None)
        .radius(Radius::Control)
        .elevation(if selected { Elevation::Tab } else { Elevation::None })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(space::XS + space::HAIR))
                .h(pt(geometry::CONTROL))
                .px(pt(space::MD + space::HAIR))
                .child(
                    text(
                        section.label.clone(),
                        TextVariant::Body,
                        Some(if selected { Role::TextPrimary } else { Role::TextSecondary }),
                        &theme,
                    )
                    .font_weight(FontWeight(font::weight::MEDIUM)),
                )
                .children(section.badge.clone().map(|badge| {
                    div().px(pt(space::XS + space::HAIR)).rounded_full().fill(Role::Accent, &theme).child(
                        text(badge, TextVariant::Caption, Some(Role::TextOnAccent), &theme)
                            .font_weight(FontWeight(font::weight::SEMIBOLD)),
                    )
                })),
        );
    let tab = div()
        .id(id)
        .role(AxRole::Tab)
        .aria_label(label)
        .aria_selected(selected)
        .child(face)
        .on_click(move |_, window, cx| choose(chosen.clone(), window, cx));
    interaction.wire(tab, true)
}

/// Maximum fraction of the window occupied by a sheet.
pub const SHEET_WIDTH_LIMIT: f32 = 0.94;

impl RenderOnce for Sheet {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let progress = use_presence(
            (self.id.clone(), "presence"),
            self.open,
            presence::SHEET,
            theme.reduce_motion || !(self.open || self.leaving),
            window,
            cx,
        );
        let opened = window.use_keyed_state((self.id.clone(), "opened"), cx, |_, _| false);
        let Some(progress) = progress else {
            if *opened.read(cx) {
                opened.update(cx, |opened, _| *opened = false);
            }
            return div().into_any_element();
        };
        let focus: FocusHandle =
            window.use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle()).read(cx).clone();
        // Takes the keyboard as it opens, and once more after the key or
        // click that opened it has finished.
        if self.leaving {
            opened.update(cx, |opened, _| *opened = false);
        } else if !*opened.read(cx) {
            opened.update(cx, |opened, _| *opened = true);
            window.focus(&focus, cx);
            let again = focus.clone();
            let visible = opened.downgrade();
            window
                .spawn(cx, async move |cx| {
                    cx.background_executor().timer(duration::REFOCUS).await;
                    let _ = cx.update(|window, cx| {
                        if visible.upgrade().is_some_and(|open| *open.read(cx)) && !again.contains_focused(window, cx) {
                            window.focus(&again, cx);
                        }
                    });
                })
                .detach();
        }
        if !self.leaving {
            let close = self.on_close.clone();
            dismiss::register(
                (self.id.clone(), "escape"),
                true,
                Rc::new(move |reason, window, cx| {
                    if reason == CloseReason::Escape {
                        close(window, cx);
                    }
                }),
                window,
                cx,
            );
        }
        let sheet_height = self.height.min((self.window_height - 2.0 * space::XXL).max(0.0));
        let close_label = SharedString::from(format!("Close {}", self.title));
        let close = self.on_close.clone();
        let close_button =
            IconButton::new((self.id.clone(), "close"), close_label, "xmark").on_click(move |_, window, cx| close(window, cx));
        let tabs: Vec<AnyElement> = self
            .sections
            .iter()
            .map(|section| {
                let id: ElementId = (self.id.clone(), section.id.clone()).into();
                let selected = section.id == self.section;
                match self.nav {
                    Some(SheetNav::Segments) => {
                        segment_tab(id, section, selected, self.on_section.clone(), window, cx).into_any_element()
                    }
                    _ => icon_tab(id, section, selected, self.on_section.clone(), window, cx).into_any_element(),
                }
            })
            .collect();
        let header = match self.nav {
            None => None,
            Some(SheetNav::Tabs) => Some(
                div()
                    .relative()
                    .flex_none()
                    .rounded_t(pt(Radius::Panel.value() - geometry::HAIRLINE))
                    .fill(Role::SurfaceSheetNav, &theme)
                    .edge_bottom(Role::BorderSubtle, &theme)
                    .pad_top(Space::Md)
                    .pad_bottom(Space::Sm)
                    .px(pt(space::XXL + space::SM))
                    .child(
                        div()
                            .id((self.id.clone(), "tabs"))
                            .role(AxRole::TabList)
                            .aria_label(self.title.clone())
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .justify_center()
                            .gap_t(Space::Hair)
                            .children(tabs),
                    )
                    .child(div().absolute().top(pt(space::MD)).right(pt(space::MD)).child(close_button))
                    .into_any_element(),
            ),
            Some(SheetNav::Segments) => Some(
                div()
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(pt(space::MD + space::HAIR))
                    .px(pt(space::LG + space::XS))
                    .pt(pt(space::LG + space::HAIR))
                    .pb(pt(space::MD + space::HAIR))
                    .child(text(self.title.clone(), TextVariant::Headline, None, &theme))
                    .child(
                        div()
                            .id((self.id.clone(), "tabs"))
                            .role(AxRole::TabList)
                            .aria_label(self.title.clone())
                            .flex()
                            .flex_row()
                            .gap_t(Space::Hair)
                            .pad(Space::Hair)
                            .radius(Radius::Field)
                            .fill(Role::FillControl, &theme)
                            .children(tabs),
                    )
                    .child(div().flex_1())
                    .child(close_button)
                    .into_any_element(),
            ),
        };
        let (opacity, shift, scale) = presence::SHEET.style(progress, false);
        // Text asked for its narrowest width answers with its whole line,
        // so the sheet's boxes never take their content's width: a long line
        // would push the controls past the sheet's edge.
        let body = div()
            .id((self.id.clone(), "keys"))
            .track_focus(&focus)
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .rounded(pt(Radius::Panel.value()))
            .overflow_hidden()
            .children(header)
            .child(div().flex_1().min_h_0().children(self.children))
            .children(self.footer);
        let card = div()
            .id(self.id.clone())
            .role(AxRole::Dialog)
            .aria_label(self.title)
            .w(pt(self.width))
            .h(pt(sheet_height))
            .max_w(gpui::relative(SHEET_WIDTH_LIMIT))
            .flex()
            .opacity(opacity as f32)
            .mt(pt(shift as f32))
            .scale(scale as f32)
            .occlude()
            .child(
                Panel::new()
                    .fill(self.fill)
                    .radius(Radius::Panel)
                    .elevation(Elevation::Dialog)
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .child(body),
            );
        let close = self.on_close.clone();
        let sheet = div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(scrim((self.id, "scrim").into(), progress, Some(close), &theme))
            .child(card);
        Ghost::new(self.leaving, sheet).into_any_element()
    }
}

/// Scrolling content for one sheet section (`SheetBody`).
pub fn sheet_body(id: impl Into<ElementId>, inset: f32, top: f32) -> gpui::Stateful<gpui::Div> {
    div().id(id).size_full().overflow_y_scroll().px(pt(inset)).pt(pt(top)).pb(pt(space::XL))
}

/// The one place every centred pop-up sits (`CenteredPopup.tsx`): the
/// command menu, the new-tab pop-up and Run a Command. Its top is where a
/// full pop-up would be centred, so its field never jumps as the list
/// fills. It springs up from 92% while fading in, leaves the window
/// undimmed, closes on a press outside it, and shakes when `shake` changes.
///
/// Closing, it drops back faster than it came. Its owner keeps drawing what
/// it last showed until [`popup_progress`] says it has gone; a pop-up on
/// its way out takes no clicks or keys and VoiceOver no longer reads it.
#[derive(IntoElement)]
pub struct CenteredPopup {
    id: ElementId,
    label: SharedString,
    on_dismiss: OnClose,
    width: f32,
    window_height: f32,
    shake: usize,
    open: bool,
    progress: f64,
    children: SmallVec<[AnyElement; 2]>,
}

debug_fields!(CenteredPopup { id, label, width, window_height, shake, open, progress });

/// How far the centred pop-up `id` is in, 0 to 1, while it is `open` or on
/// its way out; `None` once there is nothing to draw. Asked on every frame,
/// open or not, so that it sees the pop-up open.
pub fn popup_progress(id: &'static str, open: bool, window: &mut Window, cx: &mut App) -> Option<f64> {
    let reduce = theme(cx).reduce_motion;
    use_popup((ElementId::from(id), "progress"), open, reduce, window, cx)
}

impl CenteredPopup {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        window_height: f32,
        on_dismiss: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            on_dismiss: Rc::new(on_dismiss),
            width: geometry::PALETTE,
            window_height,
            shake: 0,
            open: true,
            progress: 1.0,
            children: SmallVec::new(),
        }
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    pub fn shake(mut self, count: usize) -> Self {
        self.shake = count;
        self
    }
    /// Whether it is open or on its way out, and its [`popup_progress`].
    pub fn moving(mut self, open: bool, progress: f64) -> Self {
        self.open = open;
        self.progress = progress;
        self
    }
}

impl ParentElement for CenteredPopup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CenteredPopup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (fade, _, scale) = presence::POPUP.style(self.progress, false);
        let open = self.open;
        let top = ((self.window_height - geometry::POPUP_HEIGHT) / 2.0).max(space::HUGE);
        let room = (self.window_height - top - space::LG - 2.0 * geometry::HAIRLINE).max(0.0);
        let dismiss = self.on_dismiss.clone();
        let panel = Panel::new()
            .glass(GlassRole::Command)
            .fill(Role::SurfacePalette)
            .radius(Radius::Popover)
            .elevation(Elevation::Dialog)
            .child(ThemeScope::new(
                panel_theme(&theme(cx)),
                div()
                    .max_h(pt(room))
                    .flex()
                    .flex_col()
                    .rounded(pt(Radius::Popover.value()))
                    .overflow_hidden()
                    .children(self.children),
            ));
        let shaken = shake((self.id.clone(), "shake"), self.shake, Radius::Popover.value(), panel, window, cx);
        div()
            .id((self.id.clone(), "layer"))
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .pt(pt(top))
            .aria_hidden(!open)
            .when(open, |layer| {
                layer.child(
                    div()
                        .id((self.id.clone(), "outside"))
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_click(move |_, window, cx| dismiss(window, cx)),
                )
            })
            .child(
                div()
                    .id(self.id.clone())
                    .role(AxRole::Dialog)
                    .aria_label(self.label)
                    .w(pt(self.width))
                    .max_w(gpui::relative(0.9))
                    .opacity(fade as f32)
                    .scale(scale as f32)
                    .occlude()
                    .child(shaken)
                    // Over its rows, so none can be chosen as it goes.
                    .when(!open, |panel| panel.child(div().id((self.id, "leaving")).absolute().inset_0().occlude())),
            )
    }
}

/// One result in a centred pop-up: what it is first, then what choosing it
/// does.
#[derive(IntoElement)]
pub struct PopupRow {
    id: ElementId,
    title: SharedString,
    detail: Option<SharedString>,
    keys: Option<SharedString>,
    leading: Option<AnyElement>,
    trailing: Option<AnyElement>,
    selected: bool,
    highlight: Option<Highlight>,
    disabled: bool,
    stand: Option<Stand>,
    on_click: OnClick,
}

debug_fields!(PopupRow { id, title, detail, keys, selected, disabled });

impl PopupRow {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        selected: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: None,
            keys: None,
            leading: None,
            trailing: None,
            selected,
            highlight: None,
            disabled: false,
            stand: None,
            on_click: Rc::new(on_click),
        }
    }
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
    pub fn keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.keys = Some(keys.into());
        self
    }
    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_any_element());
        self
    }
    /// Drawn in place of the detail, which is still read out.
    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }
    /// The highlight its list shares, which [`popup_list`] draws.
    pub fn highlight(mut self, highlight: &Highlight) -> Self {
        self.highlight = Some(highlight.clone());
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

impl RenderOnce for PopupRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let stand = self.stand.unwrap_or(Stand::still(self.selected));
        let mark = self.highlight.as_ref().filter(|_| self.selected).map(Highlight::mark);
        let fill = if self.selected && mark.is_none() {
            Role::PaletteSelected
        } else if interaction.hovered(cx) && !self.disabled && !self.selected && !stand.calm {
            Role::FillHover
        } else {
            Role::FillTransparent
        };
        let ink = |role: Role| color(theme.colors.get(role).towards(theme.colors.get(Role::PaletteSelectedText), stand.lit));
        let label = match &self.detail {
            Some(detail) => SharedString::from(format!("{}, {detail}", self.title)),
            None => self.title.clone(),
        };
        let handler = self.on_click;
        let row = div()
            .id(self.id)
            .role(AxRole::MenuItem)
            .aria_label(label)
            .aria_selected(self.selected)
            .aria_disabled(self.disabled)
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap_t(Space::Md)
            .min_h(pt(geometry::PALETTE_ROW))
            .pad_x(Space::Md)
            .radius(Radius::Field)
            .fill(fill, &theme)
            .opacity(stand.opacity * if self.disabled { opacity::DISABLED } else { 1.0 })
            .relative()
            .top(pt(stand.shift))
            .children(self.leading)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(text(self.title, TextVariant::Body, None, &theme).text_color(ink(Role::TextPrimary)).truncate()),
            )
            .children(self.detail.filter(|_| self.trailing.is_none()).map(|detail| {
                div().min_w_0().max_w(gpui::relative(0.4)).child(
                    text(detail, TextVariant::Label, None, &theme)
                        .text_color(ink(Role::TextSecondary))
                        .font_weight(FontWeight(font::weight::REGULAR))
                        .truncate(),
                )
            }))
            .children(self.trailing)
            .children(self.keys.map(KeyCap));
        let row = interaction.wire(row, !self.disabled);
        let row = if self.disabled { row } else { row.on_click(move |event, window, cx| handler(event, window, cx)) };
        // What is lit is its place, not the row.
        div().flex_none().relative().children(mark).child(row)
    }
}

/// A key and what it does, as a centred pop-up's footer shows them.
pub fn popup_hint(keys: &'static str, label: SharedString, theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::XS + space::HAIR))
        .child(text(keys, TextVariant::Label, Some(Role::GroupLabel), theme).font_weight(FontWeight(font::weight::SEMIBOLD)))
        .child(text(label, TextVariant::Label, Some(Role::TextSecondary), theme).font_weight(FontWeight(font::weight::REGULAR)))
}

/// The pop-up's footer: the keys that work in it.
pub fn popup_footer(accept: impl Into<SharedString>, extra: Vec<AnyElement>, theme: &Theme) -> impl IntoElement {
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::LG + space::HAIR))
        .px(pt(space::LG + space::XS))
        .py(pt(space::SM + space::HAIR))
        .edge_top(Role::BorderSubtle, theme)
        .child(popup_hint("↩", accept.into(), theme))
        .children(extra)
        .child(div().flex_1())
        .child(popup_hint("esc", "Close".into(), theme))
}

/// A centred pop-up's results, scrolled by `scroll`, with `gap` between
/// them. Its height follows its rows rather than jumping as they change.
/// While `awaiting` rows it keeps its height a moment, so the pop-up doesn't
/// shut and open again between one list and the next.
#[allow(clippy::too_many_arguments, reason = "a list, and what it is drawn with")]
pub fn popup_list(
    id: &'static str,
    scroll: &gpui::ScrollHandle,
    highlight: &Highlight,
    gap: f32,
    awaiting: bool,
    rows: Vec<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let id = ElementId::from(id);
    let reduce = theme(cx).reduce_motion;
    // The rows' own height, as last laid out. Unknown on the first frame,
    // which takes the height it needs.
    let natural = window.use_keyed_state((id.clone(), "natural"), cx, |_, _| None::<f32>);
    let given_up = use_deadline((id.clone(), "awaiting"), awaiting, true, duration::STALE_ROWS, window, cx);
    if rows.is_empty() && (!awaiting || given_up) && *natural.read(cx) != Some(0.0) {
        natural.update(cx, |natural, _| *natural = Some(0.0));
    }
    let height = natural.read(cx).map(|natural| f64::from(natural.min(f32::from(pt(geometry::POPUP_LIST)))));
    let height =
        height.map(|to| use_tween((id.clone(), "height"), to, duration::GROW, curve::EXPO_OUT, reduce, window, cx) as f32);
    let (measured, laid_out, count) = (natural.clone(), scroll.clone(), rows.len());
    let wash = highlight.wash(Role::PaletteSelected, Radius::Field, &theme(cx));
    div()
        .relative()
        .child(wash)
        .min_h_0()
        .overflow_hidden()
        .flex()
        .flex_col()
        // With Reduce Motion it is as tall as its rows on the frame they change.
        .when_some(height.filter(|_| !reduce), |list, height| list.h(gpui::px(height)))
        .when(!rows.is_empty() || !reduce, |list| {
            list.child(
                div()
                    // A list that tracks its scrolling leaves its rows'
                    // bounds on the handle, and none for this listener.
                    .on_children_prepainted(move |_, window, cx| {
                        let row = |index| laid_out.bounds_for_item(index);
                        let Some((first, last)) = row(0).zip(count.checked_sub(1).and_then(row)) else { return };
                        let now = Some(f32::from(last.bottom() - first.top() + pt(space::SM) * 2.0));
                        if *measured.read(cx) != now {
                            measured.update(cx, |measured, _| *measured = now);
                            window.request_animation_frame();
                        }
                    })
                    .id(id)
                    .track_scroll(scroll)
                    .min_h_0()
                    .max_h(pt(geometry::POPUP_LIST))
                    .overflow_y_scroll()
                    .p(pt(space::SM))
                    .flex()
                    .flex_col()
                    .gap(pt(gap))
                    .children(rows),
            )
        })
}

/// The field across the top of a centred pop-up (`PopupField`): its icon,
/// then the text in the input size, over a hairline. Once the pop-up is no
/// longer `open` it only shows the text, so the keyboard is free at once.
pub fn popup_field(
    input: &Entity<TextField>,
    open: bool,
    symbol: impl Into<SharedString>,
    trailing: Option<AnyElement>,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let focus = input.focus_handle(cx);
    let words = if open { input.clone().into_any_element() } else { input.read(cx).still(theme).into_any_element() };
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::MD))
        .h(pt(geometry::PALETTE_INPUT))
        .when(open, |field| {
            field
                .cursor(gpui::CursorStyle::IBeam)
                .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| window.focus(&focus, cx))
        })
        .px(pt(space::LG + space::XS))
        .edge_bottom(Role::BorderSubtle, theme)
        .child(icon(symbol, Role::IconSecondary, IconSize::Large, IconWeight::Regular, theme, window, cx))
        .child(div().flex_1().min_w_0().overflow_hidden().type_style(TextVariant::Input).child(words))
        .children(trailing)
}

/// A titled group of settings drawn as one rounded card, its rows split by
/// hairlines (`FormGroup`). A search highlight reveals the heading.
pub fn form_group(
    id: impl Into<ElementId>,
    title: Option<SharedString>,
    detail: Option<SharedString>,
    highlight: Option<gpui::ScrollHandle>,
    rows: Vec<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    // Called while constructing the sheet, before its ThemeScope is entered.
    let theme = theme(cx).settings();
    let id: ElementId = id.into();
    let (glow, reveal) = lit_glow((id, "lit").into(), highlight, true, window, cx);
    let mut card = div().w_full().min_w_0().radius(Radius::Card).fill(Role::SurfaceCard, &theme).pad_x(Space::Md);
    for (i, row) in rows.into_iter().enumerate() {
        if i > 0 {
            card = card.child(div().h(pt(geometry::HAIRLINE)).fill(Role::BorderSubtle, &theme));
        }
        card = card.child(row);
    }
    let heading = (title.is_some() || detail.is_some()).then(|| {
        div()
            .relative()
            .flex()
            .flex_col()
            .gap_t(Space::Hair)
            .pad_x(Space::Md)
            .children(glow)
            .children(title.map(|t| text(t, TextVariant::BodyStrong, Some(Role::GroupLabel), &theme)))
            .children(detail.map(|d| {
                text(d, TextVariant::Label, Some(Role::TextSecondary), &theme).font_weight(FontWeight(font::weight::REGULAR))
            }))
    });
    div()
        .relative()
        .flex_none()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_t(Space::Sm)
        .mb(pt(space::XL))
        .children(heading)
        .child(card)
        .children(reveal)
}

/// An accent wash behind a row a search led to: it glows for a moment,
/// then fades (`useLit`). The second part scrolls to what it is laid in: the
/// row, or everything under the heading that glows.
pub(crate) fn lit_glow(
    id: ElementId,
    reveal: Option<gpui::ScrollHandle>,
    heading: bool,
    window: &mut Window,
    cx: &mut App,
) -> (Option<AnyElement>, Option<AnyElement>) {
    let Some(scroll) = reveal else { return (None, None) };
    let theme = theme(cx);
    let first = window.use_keyed_state((id.clone(), "reveal"), cx, |_, _| true).update(cx, |first, _| std::mem::take(first));
    let since = crate::motion::use_since((id.clone(), "since"), (), false, window, cx).unwrap_or_default();
    let held = since < duration::HIGHLIGHT;
    if held {
        window.request_animation_frame();
    }
    let glow = use_eased(id, held, theme.reduce_motion, window, cx);
    if !held && glow == 0.0 {
        return (None, None);
    }
    // Leave the corners of the card and the separators clear. A heading
    // already owns the card's full width, a row is inset by its padding.
    let x = if heading { 0.0 } else { space::XS - space::MD };
    let y = if heading { -space::XS } else { space::XS };
    let wash = div()
        .absolute()
        .top(pt(y))
        .bottom(pt(y))
        .left(pt(x))
        .right(pt(x))
        .radius(Radius::Control)
        .fill(Role::AccentSoft, &theme)
        .opacity(glow as f32)
        .into_any_element();
    // Search results can be several screens down. Reveal them once, leaving
    // manual scrolling alone for the rest of the glow.
    let reveal = first.then(|| {
        gpui::canvas(
            move |all, window, _| {
                let viewport = scroll.bounds();
                let margin = pt(space::MD);
                if all.top() < viewport.top() + margin || all.bottom() > viewport.bottom() - margin {
                    let mut offset = scroll.offset();
                    let room = (viewport.size.height - all.size.height) / 2.0;
                    offset.y += viewport.top() + room.clamp(margin, pt(space::HUGE)) - all.top();
                    scroll.set_offset(offset);
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .into_any_element()
    });
    (Some(wash), reveal)
}

/// A setting with its control alongside the label, or below it for wider
/// controls (`FormRow`).
#[derive(IntoElement)]
pub struct FormRow {
    id: ElementId,
    title: SharedString,
    detail: Option<SharedString>,
    says: Option<AnyElement>,
    leading: Option<AnyElement>,
    stacked: bool,
    lit: Option<gpui::ScrollHandle>,
    control: Option<AnyElement>,
}

debug_fields!(FormRow { id, title, detail, stacked, lit });

impl FormRow {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: None,
            says: None,
            leading: None,
            stacked: false,
            lit: None,
            control: None,
        }
    }
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
    /// A line that says how it is getting on, in the detail's place
    /// ([`crate::waiting::said`]).
    pub fn says(mut self, line: impl IntoElement) -> Self {
        self.says = Some(line.into_any_element());
        self
    }
    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_any_element());
        self
    }
    /// The control goes under the label.
    pub fn stacked(mut self, stacked: bool) -> Self {
        self.stacked = stacked;
        self
    }
    /// A search led here: it glows a moment.
    pub fn lit(mut self, lit: Option<gpui::ScrollHandle>) -> Self {
        self.lit = lit;
        self
    }
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }
}

impl RenderOnce for FormRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let stacked = self.stacked;
        let (glow, reveal) = lit_glow((self.id, "lit").into(), self.lit, false, window, cx);
        let weight = if self.leading.is_some() { FontWeight(font::weight::SEMIBOLD) } else { FontWeight(font::weight::REGULAR) };
        let words = div()
            .when(!stacked, |w| w.flex_grow(1.0).flex_basis(pt(geometry::SLIDER)))
            .min_w_0()
            .flex()
            .flex_col()
            .gap_t(Space::Hair)
            .child(text(self.title, TextVariant::Body, None, &theme).font_weight(weight))
            .children(self.detail.map(|d| {
                text(d, TextVariant::Label, Some(Role::TextSecondary), &theme).font_weight(FontWeight(font::weight::REGULAR))
            }))
            .children(self.says);
        div()
            .relative()
            .flex()
            .when(stacked, |row| row.flex_col().items_stretch())
            .when(!stacked, |row| row.flex_row().flex_wrap().items_center())
            .gap_t(Space::Md)
            .pad_y(Space::Sm)
            .min_h(pt(geometry::ROW_TALL - space::XS))
            .children(glow)
            .children(reveal)
            .children(self.leading)
            .child(words)
            // Center controls even when a button opts out of stretching
            // in a column via align-self: flex-start.
            .children(self.control.map(|control| div().min_w_0().max_w_full().flex().flex_col().child(control)))
    }
}

/// A heading above a section of a sheet.
pub fn section_header(
    title: impl Into<SharedString>,
    detail: Option<SharedString>,
    trailing: Option<AnyElement>,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .flex_none()
        .items_end()
        .gap_t(Space::Md)
        .mb(pt(space::LG))
        .child(
            div()
                .flex_basis(pt(geometry::SLIDER))
                .flex_grow(1.0)
                .min_w_0()
                .flex()
                .flex_col()
                .gap_t(Space::Xs)
                .child(text(title, TextVariant::BodyStrong, None, theme))
                .children(detail.map(|d| text(d, TextVariant::Caption, None, theme))),
        )
        .children(trailing)
}

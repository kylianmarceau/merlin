//! All new-tab designs share the same native field, focus lifecycle and
//! Chromium suggestions. Only the presentation and local animation change.

mod echo;
mod keycap;
mod merlin98;
mod signal;

use gpui::{AnyElement, App, Context, Div, Entity, Focusable, Stateful, Window, div, prelude::*, rgb, rgba};
use merlin_protocol::{Call, Tab};
use merlin_state::format::is_start_url;
use merlin_state::prefs::NewTabDesign;
use merlin_state::store::AnchorName;
use merlin_theme::Role;
use merlin_theme::motion::new_tab as motion;
use merlin_theme::tokens::{font, geometry, keycap as key, merlin98 as retro, new_tab as design, space};
use merlin_ui::button::{Button, ButtonSize};
use merlin_ui::favicon::Favicon;
use merlin_ui::field::{FieldEvent, FieldInk};
use merlin_ui::motion::use_since;
use merlin_ui::style::{Radius, TextVariant, Tokens, Weight, color, pt, text, theme};
use merlin_ui::surface::{Elevation, Panel};
use std::sync::Arc;

use crate::address_field::OnEdit;
use crate::model::WindowModel;
use crate::search_field::{SearchField, SearchOutcome};

pub(crate) fn palette(design: NewTabDesign) -> design::Palette {
    match design {
        NewTabDesign::Echo => design::ECHO,
        NewTabDesign::Keycap => design::KEYCAP,
        NewTabDesign::Merlin98 => design::MERLIN98,
        NewTabDesign::Signal => design::SIGNAL,
    }
}

/// The start page's field, and what it was last focused for.
pub struct StartPage {
    pub search: SearchField,
    /// The tab shown, and the address-focus count last acted on.
    shown: Option<(String, u64)>,
    edits: u64,
}

impl std::fmt::Debug for StartPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StartPage").field("shown", &self.shown).finish_non_exhaustive()
    }
}

/// Whether the tab shows the start page (Chromium keeps `start` until the
/// page left for draws).
pub fn on_start_page(tab: &Tab) -> bool {
    tab.crashed != Some(true) && tab.start.unwrap_or_else(|| is_start_url(Some(&tab.url)))
}

impl StartPage {
    pub fn new(cx: &mut App) -> Self {
        Self { search: SearchField::new("Search or enter an address", cx), shown: None, edits: 0 }
    }

    /// The page over the page area while the active tab is on it; `on_go`
    /// opens what was typed, as Return does.
    pub fn render<T>(
        &mut self,
        model: &Entity<WindowModel>,
        on_go: crate::address_field::OnEdit,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Option<AnyElement> {
        let (tab, focus, page, others, private, ambient) = {
            let model = model.read(cx);
            let state = model.state();
            let tab = model.active_tab().filter(|t| on_start_page(t)).cloned();
            let others: Vec<Arc<Tab>> = model
                .snapshot()
                .filter(|_| self.search.typing())
                .map(|s| {
                    s.tabs
                        .iter()
                        .filter(|t| tab.as_ref().is_some_and(|me| me.id != t.id) && !is_start_url(Some(&t.url)))
                        .take(3)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            let page = state.anchors.get(&AnchorName::Page).map_or((0.0, 0.0), |r| (r.width as f32, r.height as f32));
            let private = model.snapshot().is_some_and(|s| s.private);
            (tab, state.address_focus, page, others, private, state.window_key && state.ambient_motion)
        };
        let Some(tab) = tab else {
            if self.shown.take().is_some() {
                self.search.reset(model, cx);
            }
            return None;
        };
        // Chromium asks for the address to be focused as a new tab opens; on
        // the start page that is this field.
        let shown = Some((tab.id.clone(), focus));
        if self.shown != shown {
            if self.shown.as_ref().map(|s| &s.0) != Some(&tab.id) {
                self.search.reset(model, cx);
            }
            self.shown = shown;
            let handle = self.search.field.focus_handle(cx);
            window.focus(&handle, cx);
        }

        let prefs = crate::prefs::get(cx);
        let theme = theme(cx);
        let style = prefs.new_tab_design;
        let ink = palette(style);
        let still = theme.reduce_motion || prefs.quiet_new_tab || !ambient;
        let ready = self.search.typing();
        let field = &self.search.field;
        let max_width = match style {
            NewTabDesign::Echo => design::echo::WIDTH,
            NewTabDesign::Keycap => key::WIDTH,
            NewTabDesign::Merlin98 => design::MERLIN98_WIDTH,
            NewTabDesign::Signal => design::signal::WIDTH,
        };
        let (page_width, height) = page;
        let margin = if page_width < design::COMPACT_WIDTH { space::MD } else { space::XL };
        let width = (page_width - 2. * margin).clamp(0., max_width);
        // Keep the editor alive across preference changes, including marked text.
        field.update(cx, |input, cx| {
            input.set_ink(
                FieldInk {
                    text: rgb(ink.text).into(),
                    placeholder: rgb(ink.placeholder).into(),
                    caret: rgb(ink.caret).into(),
                    selection: rgba(ink.selection).into(),
                },
                cx,
            );
            input.set_placeholder(
                if style == NewTabDesign::Merlin98 || width < design::COMPACT_WIDTH {
                    "Search or type a URL"
                } else {
                    "Search or enter an address"
                },
                cx,
            );
        });
        let (center, content) = match style {
            NewTabDesign::Echo => {
                let mark = echo::mark_width(height);
                (echo::baseline(mark), echo::render(field, ready, on_go, mark, still, window, cx))
            }
            NewTabDesign::Keycap => {
                let elapsed = use_since("keycap-edit", self.edits, true, window, cx);
                let press = if let Some(time) = elapsed.filter(|&t| ready && !still && t < motion::PRESS) {
                    window.request_animation_frame();
                    let t = time.as_secs_f32() / motion::PRESS.as_secs_f32();
                    (t / 0.24).min((1. - t) / 0.76)
                } else {
                    0.
                };
                (keycap::height(width) / 2., keycap::render(field, ready, on_go, width, press, window, cx))
            }
            NewTabDesign::Merlin98 => {
                let namespace = gpui::SharedString::from(format!("merlin98-{}-{focus}", tab.id));
                (
                    retro::search_center(width),
                    window.with_element_namespace(namespace, |window| {
                        merlin98::render(field, ready, on_go, width, still, window, cx)
                    }),
                )
            }
            NewTabDesign::Signal => (signal::baseline(width), signal::render(field, ready, on_go, width, still, window, cx)),
        };
        let top = (design::field_center(height) - center).max(space::SM);
        let opener = model.clone();
        let rows = self.search.rows(
            "start-row",
            model,
            move |index, _, cx| {
                opener.update(cx, |model, cx| {
                    model.open_suggestion(index, false, cx);
                });
            },
            window,
            cx,
        );

        let palette = model.clone();
        let mut column = div().w(pt(width)).max_w_full().flex_none().flex().flex_col().child(content);
        // Leave the idle page clear. The existing tab and command shortcuts
        // travel with the suggestions, below the fixed input.
        if ready {
            let links = others.iter().map(|other| page_link(model, other, cx)).collect::<Vec<_>>();
            let jump = Button::new("start-jump", "Jump to a tab or file").icon("plus").size(ButtonSize::Small).on_click(
                move |_, _, cx| {
                    palette.update(cx, |model, cx| {
                        model.run(Call::ModalCommand { text: "palette menu".into() }, cx);
                    })
                },
            );
            let suggestions =
                Panel::new()
                    .radius(Radius::Popover)
                    .border(Some(Role::SurfaceBorder))
                    .fill(Role::SurfacePopoverSolid)
                    .elevation(Elevation::Popover)
                    .child(div().p(pt(space::SM)).flex().flex_col().gap(pt(space::HAIR)).children(rows).child(
                        div().flex().flex_row().items_center().flex_wrap().gap(pt(space::XS)).child(jump).children(links),
                    ));
            column = column.child(div().mt(pt(space::MD)).child(suggestions));
        }
        if private {
            let note = "Private window. Its history, cookies and site data go when you close the last private window. \
                Downloads and bookmarks you save stay.";
            column = column.child(
                div()
                    .mt(pt(space::XL))
                    .text_center()
                    .text_color(rgb(ink.secondary))
                    .text_size(pt(font::size::LABEL))
                    .line_height(pt(font::line::LABEL))
                    .child(note),
            );
        }
        Some(
            div()
                .id("start-page")
                .absolute()
                .inset_0()
                .overflow_hidden()
                .bg(color(merlin_theme::color::c(ink.surface)))
                .child(
                    div()
                        .id("start-scroll")
                        .absolute()
                        .inset_0()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .items_center()
                        .pt(pt(top))
                        .pb(pt(space::HUGE))
                        .px(pt(margin))
                        .child(column),
                )
                .into_any_element(),
        )
    }

    /// Return opens; Escape closes a popover first, then empties the field.
    pub fn on_event(&mut self, model: &Entity<WindowModel>, event: &FieldEvent, cx: &mut App) {
        if matches!(event, FieldEvent::Changed) {
            self.edits = self.edits.wrapping_add(1);
        }
        if self.search.on_event(model, event, cx) == SearchOutcome::Escape
            && !model.update(cx, |model, cx| model.escape_popover(cx))
        {
            self.search.reset(model, cx);
        }
    }
}

/// One of the window's other pages: its icon and title on a soft pill of
/// its own, so neighbours never run together.
fn page_link(model: &Entity<WindowModel>, tab: &Arc<Tab>, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let (url, tone) = {
        let state = model.read(cx).state();
        let key = tab.favicon.as_deref().unwrap_or_default();
        (state.favicons.get(key).cloned(), state.icon_tones.get(key).copied())
    };
    let title = if tab.title.is_empty() { tab.url.clone() } else { tab.title.clone() };
    let (model, id) = (model.clone(), tab.id.clone());
    let hover = color(theme.colors.get(Role::FillHover));
    let press = color(theme.colors.get(Role::FillPressed));
    div()
        .id(gpui::ElementId::Name(format!("start-link-{}", tab.id).into()))
        .role(gpui::Role::Button)
        .aria_label(gpui::SharedString::from(title.clone()))
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::XS + space::HAIR))
        .max_w(pt(geometry::PAGE_LINK_MAX))
        .h(pt(geometry::CONTROL))
        .px(pt(space::SM + space::HAIR))
        .rounded_full()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(press))
        .child(Favicon::new(tab.clone(), url, tone))
        .child(
            text(title, TextVariant::Label, Some(Role::TabText), &theme)
                .weight(Weight::Regular)
                .flex_shrink(1.0)
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap(),
        )
        .on_click(move |_, _, cx| {
            model.update(cx, |model, cx| {
                model.activate_tab(id.clone(), cx);
            });
        })
        .into_any_element()
}

fn submit(symbol: &'static str, ink: u32, on_go: OnEdit) -> Stateful<Div> {
    div()
        .id("start-go")
        .role(gpui::Role::Button)
        .aria_label("Go")
        .cursor_pointer()
        .size(pt(design::GO_SIZE))
        .rounded_full()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .hover(|btn| btn.bg(rgba(design::GO_HOVER)))
        .text_color(rgb(ink))
        .text_size(pt(font::size::HEADLINE))
        .child(symbol)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_go(window, cx)
        })
}

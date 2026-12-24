//! All new-tab designs share the same native field, focus lifecycle and
//! Chromium suggestions. Only the presentation and local animation change.

mod echo;
mod keycap;
mod merlin98;
mod signal;
mod suggestions;

use gpui::{AnyElement, App, Context, Div, Entity, Focusable, Stateful, Window, div, prelude::*, rgb, rgba};
use merlin_protocol::Tab;
use merlin_state::format::is_start_url;
use merlin_state::prefs::NewTabDesign;
use merlin_state::store::AnchorName;
use merlin_theme::Mode;
use merlin_theme::motion::new_tab as motion;
use merlin_theme::tokens::{font, keycap as key, merlin98 as retro, new_tab as design, space};
use merlin_ui::field::{FieldEvent, FieldInk};
use merlin_ui::motion::use_since;
use merlin_ui::style::{color, pt, theme};

use crate::address_field::OnEdit;
use crate::model::WindowModel;
use crate::search_field::{SearchField, SearchOutcome};

pub(crate) fn palette(design: NewTabDesign, mode: Mode) -> design::Palette {
    match design {
        NewTabDesign::Echo => design::echo::colors(mode).page,
        NewTabDesign::Keycap => design::keycap::colors(mode).page,
        NewTabDesign::Merlin98 => design::retro(mode),
        NewTabDesign::Signal => design::signal::colors(mode).page,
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
        Self { search: SearchField::new("Search or enter an address", false, cx), shown: None, edits: 0 }
    }

    /// The page over the page area while the active tab is on it; `on_go`
    /// opens what was typed, as Return does.
    pub fn render<T>(
        &mut self,
        model: &Entity<WindowModel>,
        on_go: crate::address_field::OnEdit,
        bookmarks_inset: f32,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Option<AnyElement> {
        let (tab, focus, page, private, ambient) = {
            let model = model.read(cx);
            let state = model.state();
            let tab = model.active_tab().filter(|t| on_start_page(t)).cloned();
            let page = state.anchors.get(&AnchorName::Page).map_or((0.0, 0.0), |r| (r.width as f32, r.height as f32));
            let private = model.snapshot().is_some_and(|s| s.private);
            (tab, state.address_focus, page, private, state.window_key && state.ambient_motion)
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
        let ink = palette(style, theme.mode);
        let still = theme.reduce_motion || prefs.quiet_new_tab || !ambient;
        let ready = self.search.typing();
        let field = &self.search.field;
        let max_width = match style {
            NewTabDesign::Echo => design::echo::WIDTH,
            NewTabDesign::Keycap => key::WIDTH,
            NewTabDesign::Merlin98 => design::MERLIN98_WIDTH,
            NewTabDesign::Signal => design::signal::WIDTH,
        };
        let (page_width, page_height) = page;
        let height = (page_height - bookmarks_inset).max(0.0);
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
                if width < design::MIN_PAGE_WIDTH {
                    "Search"
                } else if style == NewTabDesign::Merlin98 || width < design::COMPACT_WIDTH {
                    "Search or type a URL"
                } else {
                    "Search or enter an address"
                },
                cx,
            );
        });
        let mut results = suggestions::render(&self.search, model, style, (width, height), still, window, cx);
        let (center, content) = match style {
            NewTabDesign::Echo => {
                let mark = echo::mark_width(height);
                (echo::baseline(mark), echo::render(field, ready, on_go, mark, results.take(), still, window, cx))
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
                        merlin98::render(field, ready, on_go, width, results.take(), still, window, cx)
                    }),
                )
            }
            NewTabDesign::Signal => (signal::baseline(width), signal::render(field, ready, on_go, width, still, window, cx)),
        };
        let top = (design::field_center(height) - center).max(space::SM);
        let mut column =
            div().w(pt(width)).max_w_full().flex_none().flex().flex_col().items_center().child(content).children(results);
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
        let keys = model.clone();
        Some(
            div()
                .id("start-page")
                .when(style == NewTabDesign::Keycap && ready, |page| {
                    page.capture_key_down(move |event, window, cx| {
                        if let Some(index) = suggestions::key_index(&event.keystroke)
                            && keys.update(cx, |m, cx| m.open_suggestion(index, false, cx))
                        {
                            window.prevent_default();
                            cx.stop_propagation();
                        }
                    })
                })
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

fn submit(symbol: &'static str, ink: u32, mode: Mode, on_go: OnEdit) -> Stateful<Div> {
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
        .hover(move |btn| btn.bg(rgba(design::go_hover(mode))))
        .text_color(rgb(ink))
        .text_size(pt(font::size::HEADLINE))
        .child(symbol)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_go(window, cx)
        })
}

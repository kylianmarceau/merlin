//! All new-tab designs share the same native field, focus lifecycle and
//! Chromium suggestions. Only the presentation and local animation change.
//! Each wears the Space's colour, Echo all of them (`worn.rs`), and lets the
//! window's own run on under it.

mod echo;
mod keycap;
mod merlin98;
mod signal;
mod suggestions;

use std::time::Instant;

use gpui::{AnyElement, App, Context, Corners, Div, Entity, Focusable, Pixels, Stateful, Window, div, prelude::*, rgb, rgba};
use merlin_protocol::Tab;
use merlin_state::format::is_start_url;
use merlin_state::prefs::NewTabDesign;
use merlin_state::store::AnchorName;
use merlin_theme::blend::Hue;
use merlin_theme::motion::colour_panel;
use merlin_theme::motion::new_tab::{self as motion, Light};
use merlin_theme::space_tint::SpaceTint;
use merlin_theme::tokens::{font, keycap as key, merlin98 as retro, new_tab as design, space};
use merlin_theme::{Mode, Rgba, Theme};
use merlin_ui::blend_picture::{blend_page, page_under_glass, plain_page};
use merlin_ui::bloom::{Bloom, Wish};
use merlin_ui::field::{FieldEvent, FieldInk, FieldKey};
use merlin_ui::field_light::field_light;
use merlin_ui::lean::{feels, use_lean};
use merlin_ui::motion::use_since;
use merlin_ui::painted_tulip::Canvas;
use merlin_ui::spread::{Spread, Wardrobe, Wave, Worn};
use merlin_ui::style::{color, pt, theme};
use merlin_ui::worn::{Arrivals, Dress};

use crate::address_field::OnEdit;
use crate::model::WindowModel;
use crate::search_field::{SearchField, SearchOutcome};

pub(crate) fn palette(design: NewTabDesign, mode: Mode, tint: SpaceTint) -> design::Palette {
    match design {
        NewTabDesign::Echo => design::echo::colors(mode, tint).page,
        NewTabDesign::Keycap => design::keycap::colors(mode, tint).page,
        NewTabDesign::Merlin98 => design::retro(mode, tint),
        NewTabDesign::Signal => design::signal::colors(mode, tint).page,
    }
}

/// `design`'s page in `dress`, as one colour.
pub(crate) fn surface(design: NewTabDesign, mode: Mode, dress: &Dress) -> Rgba {
    if blended(design) { dress.surface(mode) } else { palette(design, mode, dress.tint).surface }
}

/// Whether `design` shows the window's own colours: the others are pictures
/// drawn on a page of one.
pub(crate) fn blended(design: NewTabDesign) -> bool {
    design == NewTabDesign::Echo
}

/// How the field is lit, and how far a new tab's has still to come.
#[derive(Clone, Copy, Debug)]
struct Lit {
    light: Option<Light>,
    /// 0 to 1, all the way in.
    here: f32,
}

impl Lit {
    /// `field` on its way up into place, coming in unless it does so itself.
    fn arriving(self, field: Div, fades: bool) -> Div {
        if self.here >= 1. {
            return field;
        }
        let from = design::FIELD_SCALE;
        field
            .when(fades, |field| field.opacity(self.here))
            .top(pt(design::FIELD_RISE * (1. - self.here)))
            .scale(from + (1. - from) * self.here)
    }
}

/// The start page's field, and what it was last focused for.
pub struct StartPage {
    pub search: SearchField,
    /// The tab shown, and the address-focus count last acted on.
    shown: Option<(String, u64)>,
    edits: u64,
    wardrobe: Wardrobe<Dress>,
    worn: Option<Worn<Dress>>,
    arrivals: Arrivals,
    bloom: Option<Bloom>,
    /// Echo's painted flower, as it last was.
    canvas: Canvas,
    /// The tab whose page has been asked for, and when.
    waiting: Option<(String, Instant)>,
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
        Self {
            search: SearchField::new("Search or enter an address", false, cx),
            shown: None,
            edits: 0,
            wardrobe: Wardrobe::default(),
            worn: None,
            arrivals: Arrivals::default(),
            bloom: None,
            canvas: Canvas::default(),
            waiting: None,
        }
    }

    /// Dresses the page for this frame in `space`'s colours, `dress`, new
    /// ones running out by `wave`. The window asks for it first: the toolbar
    /// over the page wears it too.
    pub fn wear(&mut self, space: Option<&str>, dress: Dress, wave: Option<Wave>, theme: &Theme, window: &Window) {
        let worn = self.wardrobe.wear(space, dress, wave, theme.reduce_motion, Instant::now());
        if !worn.still() {
            window.request_animation_frame();
        }
        self.worn = Some(worn);
    }

    /// The window's colours as the page shows them: the last ones, once it
    /// has gone.
    pub fn blend(&self) -> Option<Spread> {
        self.worn.as_ref().map(|worn| worn.dress().blend)
    }

    /// How the field of `tab` is lit at `now`, and whether that goes on.
    fn lit(&mut self, tab: &Tab, still: bool, plain: bool, rises: bool, ramp: [Hue; 3], now: Instant) -> (Lit, bool) {
        let since = self.arrivals.since(&tab.id, now);
        let bloom = self.bloom.get_or_insert_with(|| Bloom::new(&ramp));
        if since.is_some_and(|since| since.is_zero()) && !still {
            bloom.arrive(rises, now);
        }
        // Chromium shows the address asked for as soon as it has set out.
        let asked = tab.loading && !is_start_url(Some(&tab.url));
        if !asked {
            self.waiting = None;
        } else if self.waiting.as_ref().is_none_or(|(id, _)| *id != tab.id) {
            self.waiting = Some((tab.id.clone(), now));
        }
        if still {
            return (Lit { light: None, here: 1. }, false);
        }
        let here =
            since.map_or(1., |since| motion::GLIDE.ease((since.as_secs_f64() / motion::RISE.as_secs_f64()).min(1.)) as f32);
        let light = match &self.waiting {
            Some((_, asked)) => Some(Light::waiting(now.saturating_duration_since(*asked))),
            None => since.and_then(Light::opening),
        };
        let light = light.filter(|_| !plain);
        (Lit { light, here }, light.is_some() || here < 1.)
    }

    /// The page over the page area while the active tab is on it; `on_go`
    /// opens what was typed, as Return does.
    pub fn render<T>(
        &mut self,
        model: &Entity<WindowModel>,
        on_go: crate::address_field::OnEdit,
        bookmarks_inset: f32,
        corners: Corners<Pixels>,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Option<AnyElement> {
        let now = Instant::now();
        let (tab, focus, page, private, ambient) = {
            let model = model.read(cx);
            let state = model.state();
            let tab = model.active_tab().filter(|t| on_start_page(t)).cloned();
            let page = state.anchors.get(&AnchorName::Page).map_or((0.0, 0.0), |r| (r.width as f32, r.height as f32));
            let private = model.snapshot().is_some_and(|s| s.private);
            if let Some(snapshot) = model.snapshot() {
                self.arrivals.greet(snapshot.tabs.iter().map(|tab| tab.id.as_str()));
            }
            (tab, state.address_focus, page, private, state.window_key && state.ambient_motion)
        };
        let Some(tab) = tab else {
            if self.shown.take().is_some() {
                self.search.reset(model, cx);
            }
            // The next one starts in its own colour.
            self.wardrobe = Wardrobe::default();
            self.canvas.clear(cx);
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
        let worn = self.worn.clone()?;
        let dress = worn.dress();
        let tint = dress.tint;
        let ink = palette(style, theme.mode, tint);
        let surface = worn.map(|dress| palette(style, theme.mode, dress.tint).surface);
        let still = theme.reduce_motion || prefs.quiet_new_tab || !ambient;
        // The light goes round a bar: the other two designs have none.
        let plain = private || !matches!(style, NewTabDesign::Echo | NewTabDesign::Keycap);
        let (lit, lighting) = self.lit(&tab, still, plain, style == NewTabDesign::Echo, dress.ramp, now);
        let ready = self.search.typing();
        // Someone who hasn't mixed colours here is shown where, once.
        let meets = !still
            && !private
            && !ready
            && self.waiting.is_none()
            && !prefs.colours_met
            && !model.read(cx).snapshot().is_some_and(|s| s.onboarding);
        let since = self.arrivals.since(&tab.id, now).filter(|_| meets);
        if since.is_some_and(|since| since >= colour_panel::MEET) {
            model.update(cx, |model, cx| model.meet_colours(cx));
        }
        if lighting || since.is_some_and(|since| since < colour_panel::MEET) {
            window.request_animation_frame();
        }
        let pointer = if still || style != NewTabDesign::Echo { None } else { echo::pointer(window, cx) };
        // Signal's dots notice the pointer wherever it is on the page.
        let dots = style == NewTabDesign::Signal && !theme.reduce_motion && !prefs.quiet_new_tab;
        let lean = dots.then(|| use_lean("signal-lean", ambient, window, cx));
        let (lean, leaning) = lean.map_or_else(Default::default, |(lean, leaning)| (Some(lean), leaning));
        let bloom = self.bloom.get_or_insert_with(|| Bloom::new(&dress.ramp));
        let pose = bloom.step(&dress.ramp, Wish { shut: ready, pointer }, still, now);
        if pose.moving {
            window.request_animation_frame();
        }
        if style != NewTabDesign::Echo {
            self.canvas.clear(cx);
        }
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
        let echo = (style == NewTabDesign::Echo).then(|| echo::Look::of(&dress, private, window, cx));
        let inks = FieldInk {
            text: rgb(ink.text).into(),
            placeholder: rgb(ink.placeholder).into(),
            caret: rgb(ink.caret).into(),
            selection: rgba(ink.selection).into(),
        };
        let inks = echo.as_ref().map_or(inks, |look| look.ink(inks));
        // Keep the editor alive across preference changes, including marked text.
        field.update(cx, |input, cx| {
            input.set_ink(inks, cx);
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
        self.search.complete(echo.is_some(), model, cx);
        let field = &self.search.field;
        let mut results = suggestions::Pictured::of(style)
            .and_then(|design| suggestions::render(&self.search, model, design, tint, (width, height), still, window, cx));
        let mut seen = None;
        let tints = worn.map(|dress| dress.tint);
        let (center, content) = match style {
            NewTabDesign::Echo => {
                let (look, tulip) = (echo.as_ref()?, (&mut self.canvas, &pose));
                let (content, under) = echo::render(&self.search, model, &tab.id, look, &dress, tulip, lit, height, window, cx);
                seen = under;
                (echo::BASELINE, content)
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
                (
                    keycap::height(width) / 2.,
                    keycap::render(field, ready, on_go, &tints, width, press, pose.openness(), window, cx),
                )
            }
            NewTabDesign::Merlin98 => {
                let namespace = gpui::SharedString::from(format!("merlin98-{}-{focus}", tab.id));
                (
                    retro::search_center(width),
                    window.with_element_namespace(namespace, |window| {
                        merlin98::render(field, ready, on_go, tint, width, results.take(), pose.openness(), window, cx)
                    }),
                )
            }
            NewTabDesign::Signal => (
                signal::baseline(width),
                signal::render(field, ready, on_go, &tints, width, still, (pose.openness(), pose.grown), leaning, window, cx),
            ),
        };
        let top = (design::field_center(height) - center).max(space::SM);
        // Echo's goes round its field with the suggestions in it.
        let keys_light = lit.light.filter(|_| style == NewTabDesign::Keycap).map(|light| {
            div().absolute().top_0().left_0().right_0().h(pt(keycap::height(width))).child(field_light(
                light,
                dress.ramp,
                theme.mode,
                design::results::TRAY_RADIUS,
            ))
        });
        let backdrop = if blended(style) {
            Some(blend_page(&dress.blend, theme.mode, corners, cx).into_any_element())
        } else {
            surface.spreading().then(|| plain_page(surface.clone(), theme.mode, corners, cx).into_any_element())
        };
        // Under all of it, for the glass over the page to see: the field's,
        // and any panel's that opens there.
        let under = (blended(style) && theme.glass.on).then(|| page_under_glass(&dress.blend, theme.mode, corners));
        let mut column = div()
            .relative()
            .w(pt(width))
            .max_w_full()
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            // A new window's first frame comes before its page is measured.
            .when(page_width <= 0., |column| column.invisible())
            .children(keys_light)
            .child(content)
            .children(results);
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
        // A private window has no colours of its own to change.
        let palette = (!private).then(|| crate::colour_panel::palette_button(model, Rgba::hex(ink.secondary), window, cx));
        let keys = model.clone();
        Some(
            div()
                .id("start-page")
                .when(style == NewTabDesign::Keycap && ready, |page| {
                    page.capture_key_down(move |event, window, cx| {
                        if let Some(index) = suggestions::key_index(&event.keystroke)
                            && keys.update(cx, |m, cx| m.open_suggestion(index, false, false, cx))
                        {
                            window.prevent_default();
                            cx.stop_propagation();
                        }
                    })
                })
                .absolute()
                .inset_0()
                .overflow_hidden()
                .children(under)
                .children(seen)
                .map(|page| match backdrop {
                    Some(backdrop) => page.child(backdrop),
                    // The toolbar above melts from one page's colour into the other's.
                    None => page.bg(color(surface.as_one(|one| *one, |under, next, comes| under.towards(next, comes.share())))),
                })
                .children(lean.as_ref().filter(|_| ambient).map(feels))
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
                .children(palette)
                .into_any_element(),
        )
    }

    /// Return opens; Escape closes a popover first, then empties the field.
    /// Tab takes the rest of the address the field shows.
    pub fn on_event(&mut self, model: &Entity<WindowModel>, event: &FieldEvent, window: &mut Window, cx: &mut App) {
        match event {
            FieldEvent::Changed => self.edits = self.edits.wrapping_add(1),
            FieldEvent::Key(FieldKey::Tab) => self.search.take_completion(window, cx),
            _ => {}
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

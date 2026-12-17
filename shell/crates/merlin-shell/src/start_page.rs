//! The new tab page (`start/StartPage.tsx`). The painted falcon, in the
//! space colour, peeks over a frosted search card. Behind it, two slow
//! fields of the same colour and a fine grain. A terminal prompt marks the
//! Go button.

use std::sync::Arc;

use gpui::{AnyElement, App, Context, Entity, Focusable, StatefulInteractiveElement, Window, div, prelude::*};
use merlin_protocol::{Call, Tab};
use merlin_state::format::is_start_url;
use merlin_state::store::AnchorName;
use merlin_theme::Role;
use merlin_theme::chrome::start_falcon;
use merlin_theme::motion::duration;
use merlin_theme::tokens::{geometry, opacity, space, start_backdrop};
use merlin_ui::artwork::{picture, picture_element};
use merlin_ui::button::{Button, ButtonSize};
use merlin_ui::favicon::Favicon;
use merlin_ui::feedback::{area_light, glow};
use merlin_ui::field::FieldEvent;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::motion::{use_drift, use_settle};
use merlin_ui::style::{Radius, TextVariant, Tokens, Weight, color, pt, text, theme};
use merlin_ui::surface::{Elevation, Panel};

use crate::model::WindowModel;
use crate::search_field::{SearchField, SearchOutcome};

const FALCON: [(&str, &[u8]); 3] = [
    ("start-falcon-paint", include_bytes!("../../../../apps/browser/src/components/start/start-falcon-paint@2x.png")),
    ("start-falcon-shade", include_bytes!("../../../../apps/browser/src/components/start/start-falcon-shade@2x.png")),
    ("start-falcon-light", include_bytes!("../../../../apps/browser/src/components/start/start-falcon-light@2x.png")),
];
const GRAIN: &[u8] = include_bytes!("../../../../apps/browser/src/components/start/start-grain.png");
const PROMPT: &[u8] = include_bytes!("../../../../apps/browser/src/components/start/merlin-prompt@2x.png");
const PROMPT_LIGHT: &[u8] = include_bytes!("../../../../apps/browser/src/components/start/merlin-prompt-light@2x.png");

/// The start page's field, and what it was last focused for.
pub struct StartPage {
    pub search: SearchField,
    /// The tab shown, and the address-focus count last acted on.
    shown: Option<(String, u64)>,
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
        Self { search: SearchField::new("Search or enter an address", cx), shown: None }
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
        let theme = theme(cx);
        let tones = start_falcon(theme.mode, theme.accent, theme.glass.workspace_color.map(|c| c.to_hex()).as_deref());
        let still = theme.reduce_motion || crate::prefs::get(cx).quiet_new_tab || !ambient;
        let (fade, scale) = use_settle(gpui::ElementId::Name(format!("start-settle-{}", tab.id).into()), still, window, cx);
        let (width, height) = page;
        let artwork = geometry::START_FALCON - geometry::START_FALCON_TUCK;
        // Anchored to the page, so the field holds still as results appear.
        let artwork_top = space::XL.max((height * 0.36).round() - artwork);
        let card_top = artwork_top + artwork;

        let fields: Vec<AnyElement> = start_backdrop::FIELDS
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let t = use_drift(("start-drift", i), still, duration::START_DRIFT[i], window, cx) as f32;
                let grow = 1.0 + (start_backdrop::GROWTH - 1.0) * t;
                let (w, h) = (f.width * grow, f.height * grow);
                let (cx_, cy) = (width * f.x + f.dx + f.drift_x * t, height * f.y + f.dy + f.drift_y * t);
                glow(color(tones.fields[i]))
                    .absolute()
                    .left(pt(cx_ - w / 2.0))
                    .top(pt(cy - h / 2.0))
                    .w(pt(w))
                    .h(pt(h))
                    .into_any_element()
            })
            .collect();
        let tile = start_backdrop::GRAIN_TILE;
        let grain = picture("start-grain", GRAIN, None, cx).map(|image| {
            let (columns, rows) = ((width / tile).ceil() as usize, (height / tile).ceil() as usize);
            div().absolute().inset_0().opacity(start_backdrop::GRAIN_OPACITY).children((0..rows * columns).map(|i| {
                picture_element(image.clone())
                    .absolute()
                    .left(pt((i % columns) as f32 * tile))
                    .top(pt((i / columns) as f32 * tile))
                    .w(pt(tile))
                    .h(pt(tile))
                    .into_any_element()
            }))
        });
        let light = area_light("start-area-light", still, Some(color(tones.area_light)), window, cx)
            .absolute()
            .top(pt(card_top + geometry::NEW_TAB_INPUT - geometry::AREA_LIGHT / 2.0))
            .left_0()
            .right_0()
            .h(pt(geometry::AREA_LIGHT));

        let falcon = div()
            .relative()
            .w(pt(geometry::START_FALCON_WIDTH))
            .h(pt(geometry::START_FALCON))
            .mb(pt(-geometry::START_FALCON_TUCK))
            .self_center()
            .children(FALCON.iter().zip([tones.paint, tones.shade, tones.light]).filter_map(|((name, bytes), ink)| {
                picture(name, bytes, Some(ink), cx)
                    .map(|image| picture_element(image).absolute().inset_0().size_full().into_any_element())
            }));

        let ready = self.search.typing();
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
        let go = go_button(ready, on_go, cx);
        let card = Panel::new()
            .glass(true)
            .fill(Role::SurfaceStartCard)
            .radius(Radius::Popover)
            .border(Some(Role::SurfaceBorder))
            .elevation(Elevation::Popover)
            .child(
                div()
                    .pt(pt(space::SM))
                    .px(pt(space::SM + space::HAIR))
                    .pb(pt(space::SM + space::HAIR))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(pt(space::MD))
                            .h(pt(geometry::NEW_TAB_INPUT))
                            .px(pt(space::SM))
                            .child(icon(
                                "magnifyingglass",
                                Role::IconSecondary,
                                IconSize::Regular,
                                IconWeight::Regular,
                                &theme,
                                window,
                                cx,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_size(pt(merlin_theme::tokens::font::size::INPUT))
                                    .child(self.search.field.clone()),
                            ),
                    )
                    .when(!rows.is_empty(), |card| {
                        card.child(div().flex().flex_col().gap(pt(space::HAIR)).pb(pt(space::SM)).children(rows))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(pt(space::XS + space::HAIR))
                            .child(
                                Button::new("start-jump", "Jump to a tab or file").icon("plus").size(ButtonSize::Small).on_click(
                                    move |_, _, cx| {
                                        palette.update(cx, |model, cx| {
                                            model.run(Call::ModalCommand { text: "palette menu".into() }, cx);
                                        });
                                    },
                                ),
                            )
                            .child(div().flex_1())
                            .child(go),
                    ),
            );
        let column = div()
            .w(pt(geometry::PALETTE))
            .max_w_full()
            .flex()
            .flex_col()
            .opacity(fade as f32)
            .when(scale != 1.0, |c| c.scale(scale as f32))
            .child(falcon)
            .child(card);
        let below = if private {
            Some(
                div()
                    .mt(pt(space::LG + space::SM))
                    .max_w(pt(geometry::PALETTE))
                    .child(
                        text(
                            "Private window. Its history, cookies and site data go when you close the last private window. Downloads and bookmarks you save stay.",
                            TextVariant::Label,
                            Some(Role::TextSecondary),
                            &theme,
                        )
                        .weight(Weight::Regular)
                        .text_center(),
                    )
                    .into_any_element(),
            )
        } else if !others.is_empty() {
            let links: Vec<AnyElement> = others.iter().map(|other| page_link(model, other, cx)).collect();
            Some(
                div()
                    .mt(pt(space::LG + space::SM))
                    .max_w(pt(geometry::PALETTE))
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_center()
                    .gap(pt(space::XS))
                    .child(
                        text("Open in this window", TextVariant::Label, Some(Role::TextSecondary), &theme)
                            .weight(Weight::Regular)
                            .mr(pt(space::XS)),
                    )
                    .children(links)
                    .into_any_element(),
            )
        } else {
            None
        };
        Some(
            div()
                .id("start-page")
                .absolute()
                .inset_0()
                .overflow_hidden()
                .fill(Role::StartBackground, &theme)
                .child(light)
                .child(div().absolute().inset_0().children(fields).children(grain))
                .child(
                    div()
                        .id("start-scroll")
                        .absolute()
                        .inset_0()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .items_center()
                        .pt(pt(artwork_top))
                        .pb(pt(space::HUGE))
                        .px(pt(space::XL))
                        .child(column)
                        .children(below),
                )
                .into_any_element(),
        )
    }

    /// Return opens; Escape closes a popover first, then empties the field.
    pub fn on_event(&mut self, model: &Entity<WindowModel>, event: &FieldEvent, cx: &mut App) {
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

/// The round Go button: quiet until there is something to go to.
fn go_button(ready: bool, on_go: crate::address_field::OnEdit, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let dark = theme.dark();
    let light_prompt = if ready { !dark } else { dark };
    let (name, bytes) = if light_prompt { ("merlin-prompt-light", PROMPT_LIGHT) } else { ("merlin-prompt", PROMPT) };
    let prompt = picture(name, bytes, None, cx).map(|image| {
        picture_element(image).w(pt(geometry::START_PROMPT)).h(pt(geometry::START_PROMPT)).opacity(if ready {
            1.0
        } else {
            opacity::DIM
        })
    });
    let side = geometry::BUTTON + space::XS;
    div()
        .id("start-go")
        .role(gpui::Role::Button)
        .aria_label("Go")
        .aria_disabled(!ready)
        .size(pt(side))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .fill(if ready { Role::ButtonPrimary } else { Role::FillControl }, &theme)
        .when(ready, |b| b.active(|b| b.opacity(opacity::PRESSED)))
        .children(prompt)
        .when(ready, |b| b.on_click(move |_, window, cx| on_go(window, cx)))
        .into_any_element()
}

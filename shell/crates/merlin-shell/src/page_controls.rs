//! The page controls: the button at the end of the toolbar's address field,
//! and its panel. What the page can do comes first (share, find, zoom, and
//! float or mute while it plays) and how it looks, which has a face of its own
//! ([`crate::restyle`]), then the extensions, then how its site is set up. At
//! its foot is whether the connection is private, and the rest.
//!
//! While the toolbar holds the address it stands in for the Extensions
//! popover ([`crate::extensions`]) under the same name in the store, and
//! questions from sites open from its button.

use gpui::{AnyElement, App, Entity, SharedString, Window, div, prelude::*};
use merlin_protocol::types::{Adblock, HiddenBlock};
use merlin_protocol::vocabulary::{ClearDataType, PreferenceKey, Security};
use merlin_protocol::{Answer, Call, ExtensionInfo, Request, Tab, TabEngine};
use merlin_state::engines::PageEngine;
use merlin_state::link_rules::{LinkPlace, MAX_RULES};
use merlin_state::page_controls::{Blocking, hidden_on, links_open_in, place_of_links, plain_host, site_settings_url, web_host};
use merlin_state::security::{on_this_mac, security_badge};
use merlin_state::settings::Section;
use merlin_state::site_look::styled;
use merlin_state::store::{AnchorName, Panel, PopoverName};
use merlin_state::surfaces::PopoverLayer;
use merlin_theme::chrome::panel_theme;
use merlin_theme::motion::marks::hold;
use merlin_theme::motion::telling;
use merlin_theme::tokens::{geometry, opacity, page_controls as token, space};
use merlin_theme::{Role, Theme};
use merlin_ui::button::{Button, ButtonVariant, IconButton, IconButtonSize};
use merlin_ui::carry::{Carries, CarryButton};
use merlin_ui::feedback::{NoticeTone, notice};
use merlin_ui::fold::{fold, turned};
use merlin_ui::hold::Grip;
use merlin_ui::leaving::use_held;
use merlin_ui::menu::{MenuItem, context_menu, show_menu};
use merlin_ui::motion::use_hover_fade;
use merlin_ui::popover::{Frame, POPOVER_GAP, Placement, Popover, PopoverLook};
use merlin_ui::pour::{Landing, use_pour};
use merlin_ui::stepper::Stepper;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, color, pt, spoken, text, theme};
use merlin_ui::tiles::{CornerButton, Fact, Tile, tile_plate};
use merlin_ui::tooltip::TooltipSpec;
use merlin_ui::torch::torch_lit;

use crate::extensions::{Listing, act, load};
use crate::model::WindowModel;
use crate::restyle::{Restyle, Styling};
use crate::webkit::FindAsk;

/// Where extensions come from.
const STORE: &str = "https://chromewebstore.google.com/";
/// Chromium's smallest and largest page.
const ZOOM: (f64, f64) = (25.0, 500.0);

/// What has opened at the panel's foot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Foot {
    #[default]
    Closed,
    /// What the connection means.
    Connection,
    /// The rest of what it can do.
    More,
    /// Whether to forget the site.
    Forget,
}

/// The panel's own state, and what it asked Chromium for.
#[derive(Debug, Default)]
struct Controls {
    /// It was open last frame: opening it asks again.
    open: bool,
    foot: Foot,
    /// It shows how to restyle the site.
    restyling: bool,
    blocking: Option<Adblock>,
    /// How many parts were hidden when `blocking` was asked for.
    counted: u32,
    forgetting: Forgetting,
}

/// How forgetting the site is getting on, once its tile was held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Forgetting {
    #[default]
    Not,
    Now,
    Done,
}

/// The button, drawn as its neighbours in the field are. What opens from it
/// opens there when `anchors`.
pub fn button(
    model: &Entity<WindowModel>,
    (size, radius): (IconButtonSize, Radius),
    anchors: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (selected, there, connection) = {
        let model = model.read(cx);
        let tab = model.active_tab();
        let web = tab.filter(|tab| tab.start != Some(true)).and_then(|tab| tab.security);
        (crate::pinned::list_is_open(model), tab.is_some(), web.map(|security| security_badge(Some(security)).label))
    };
    let mut tip = TooltipSpec::new("Page controls");
    if let Some(connection) = connection {
        tip = tip.detail(connection);
    }
    let toggle = model.clone();
    let button = IconButton::new("page-controls-button", "Page controls", "slider.horizontal.3")
        .nod(crate::prompt::nod("page-controls-nod", model, window, cx))
        .size(size)
        .radius(radius)
        .selected(selected)
        .disabled(!there)
        .tip((!selected).then_some(tip))
        .on_click(move |_, _, cx| toggle.update(cx, |model, cx| model.toggle_popover(PopoverName::Extensions, cx)));
    if !anchors {
        return button.into_any_element();
    }
    let extensions = crate::footer::anchor(model, AnchorName::Extensions);
    let site = crate::footer::anchor(model, AnchorName::Site);
    button
        .on_frame(move |frame, window, cx| {
            extensions(frame, window, cx);
            site(frame, window, cx);
        })
        .into_any_element()
}

fn anchor(model: &WindowModel, name: AnchorName) -> Option<Frame> {
    let place = model.state().anchors.get(&name)?;
    Some(Frame::new(place.x as f32, place.y as f32, place.width as f32, place.height as f32))
}

/// Under the toolbar, `toolbar` tall, and clear of it, in line with the
/// field's end. The button is a little in from both.
pub(crate) fn under_the_toolbar(model: &WindowModel, toolbar: f32) -> Option<Frame> {
    let button = anchor(model, AnchorName::Extensions)?;
    let Some(field) = anchor(model, AnchorName::Address) else { return Some(button) };
    let under = field.y + (field.height + toolbar) / 2.0 + space::HAIR;
    Some(Frame {
        width: (field.x + field.width - button.x).max(button.width),
        height: (under - POPOVER_GAP - button.y).max(button.height),
        ..button
    })
}

/// Asks how ad blocking is set, and what was hidden.
fn ask_blocking(controls: &Entity<Controls>, model: &Entity<WindowModel>, request: Request, cx: &mut App) {
    let answer = model.read(cx).engine().clone().request(&request, cx);
    let (controls, model) = (controls.clone(), model.clone());
    cx.spawn(async move |cx| {
        let answer = answer.await;
        cx.update(|cx| match answer {
            Ok(Answer::Preferences(prefs)) => controls.update(cx, |controls, cx| {
                controls.blocking = Some(prefs.adblock);
                cx.notify();
            }),
            Ok(_) => {}
            Err(error) => model.update(cx, |model, cx| model.fail(error.0, cx)),
        });
    })
    .detach();
}

/// Everything the panel's parts draw from.
struct Panelled<'a> {
    model: &'a Entity<WindowModel>,
    controls: &'a Entity<Controls>,
    listing: &'a Entity<Listing>,
    styling: &'a Entity<Styling>,
    tab: Option<Tab>,
    /// The host of a web page.
    host: Option<String>,
    webkit: bool,
    /// A page in WebKit has something that plays.
    webkit_plays: bool,
    /// What the person hid on its site.
    hidden: Vec<HiddenBlock>,
    /// Its rows, one after another as it opens.
    landing: Landing,
    theme: &'a Theme,
}

/// The panel. `toolbar` is how tall the toolbar is, when that holds the
/// address and so the panel's button. With the address elsewhere it opens at
/// Restyle, from what the address says about its site.
pub fn page_controls(model: &Entity<WindowModel>, toolbar: Option<f32>, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = panel_theme(&theme(cx));
    let shown = model.read(cx).shown_popover();
    let at_restyle = shown == Some(PopoverLayer::Shell(PopoverName::Restyle));
    let open = at_restyle || toolbar.is_some() && shown == Some(PopoverLayer::Shell(PopoverName::Extensions));
    let controls = window.use_keyed_state("page-controls-state", cx, |_, _| Controls::default());
    let listing = window.use_keyed_state("page-controls-extensions", cx, |_, _| Listing::default());
    let styling = window.use_keyed_state("page-controls-restyle", cx, |_, _| Styling::default());
    let tab = model.read(cx).active_tab().map(|tab| (**tab).clone());
    let opened = open && !controls.read(cx).open;
    controls.update(cx, |controls, _| {
        controls.open = open;
        if opened {
            controls.foot = Foot::Closed;
            controls.restyling = at_restyle;
            controls.forgetting = Forgetting::Not;
        }
    });
    let look = tab.as_ref().and_then(|tab| tab.look.clone()).unwrap_or_default();
    let host = tab.as_ref().filter(|tab| tab.start != Some(true)).and_then(|tab| web_host(&tab.url));
    styling.update(cx, |styling, _| styling.settle(host.as_deref(), &look, opened));
    if !open {
        crate::restyle::stop_comparing(&styling, model, cx);
    }
    // Something was hidden or put back while it is open: the list follows.
    let hidden = tab.as_ref().and_then(|tab| tab.hidden).unwrap_or(0);
    if open && !opened && controls.read(cx).counted != hidden {
        ask_blocking(&controls, model, Request::SettingsGet {}, cx);
    }
    controls.update(cx, |controls, _| controls.counted = hidden);
    if opened {
        load(&listing, model, cx);
        ask_blocking(&controls, model, Request::SettingsGet {}, cx);
        if let Some(tab) = &tab {
            crate::webkit::run_tool(&tab.id, "look", cx);
        }
    }
    let (anchor, bounds) = {
        let model = model.read(cx);
        let size = model.state().window_size;
        // Where it opens, and the button it pours out of.
        let place = match toolbar {
            Some(height) => under_the_toolbar(model, height).zip(anchor(model, AnchorName::Extensions)),
            None => anchor(model, AnchorName::Site).or_else(|| anchor(model, AnchorName::Address)).map(|site| (site, site)),
        };
        (place, (size.0 as f32, size.1 as f32))
    };
    let held = use_held("page-controls-held", anchor.filter(|_| open), telling::panel::GONE, theme.reduce_motion, window, cx);
    let Some(held) = held else {
        return Popover::new("page-controls", "Page controls", false, None, bounds, |_, _, _| {}).into_any_element();
    };
    let pour = use_pour("page-controls-pour", !held.leaving, theme.reduce_motion, window, cx);
    let start = tab.as_ref().is_none_or(|tab| tab.start == Some(true));
    let hidden = {
        let known = controls.read(cx).blocking.as_ref().zip(host.as_deref());
        known.map(|(adblock, host)| hidden_on(&adblock.hidden, host).into_iter().cloned().collect()).unwrap_or_default()
    };
    let panel = Panelled {
        model,
        controls: &controls,
        listing: &listing,
        styling: &styling,
        host,
        webkit: tab.as_ref().is_some_and(|tab| tab.engine == Some(TabEngine::Webkit)),
        webkit_plays: tab.as_ref().and_then(|tab| crate::webkit::tab(&tab.id, cx)).is_some_and(|page| page.media),
        hidden,
        tab: tab.filter(|_| !start),
        landing: pour.landing().clone(),
        theme: &theme,
    };
    let first = panel.tab.is_none();
    let restyling = panel.restyle().filter(|_| controls.read(cx).restyling);
    let turned_to = usize::from(restyling.is_some());
    let face = match restyling {
        Some(restyle) => {
            let (back, hide) = (panel.turn(false), panel.hide(cx));
            panel.landing.row(restyle.face(back, hide, window, cx)).into_any_element()
        }
        None => div()
            .flex()
            .flex_col()
            .children(panel.page(window, cx))
            .child(panel.extensions(first, window, cx))
            .children(panel.site(cx))
            .children(panel.foot(window, cx))
            .into_any_element(),
    };
    let content = div().px(pt(token::INSET)).py(pt(token::INSET - geometry::PANEL_ROW_INSET)).child(turned(
        "page-controls-face",
        turned_to,
        theme.reduce_motion,
        window,
        cx,
        face,
    ));
    let content = torch_lit("page-controls-light", content, &theme, window, cx);
    let close = model.clone();
    let (place, button) = held.value;
    Popover::new("page-controls", "Page controls", open, Some(place), bounds, move |_, _, cx| {
        close.update(cx, |model, cx| model.close_popover(cx));
    })
    .toggled_by_anchor()
    .look(PopoverLook::Plain)
    .placement(Placement::BelowEnd)
    .corner_radius(token::RADIUS)
    .width(token::WIDTH)
    .pours(pour, button)
    .leaving(held.leaving)
    .child(content)
    .into_any_element()
}

/// Tiles side by side, wrapping.
fn row() -> gpui::Div {
    div().flex().flex_row().flex_wrap().gap(pt(token::GAP))
}

/// `tile` in its place in a [`row`], `width` wide.
fn place(width: f32, tile: impl IntoElement) -> gpui::Div {
    div().flex_none().w(pt(width)).child(tile)
}

/// Two to a row; the last has the row to itself if it is alone in it.
pub(crate) fn pairs(tiles: Vec<AnyElement>) -> gpui::Div {
    landing_pairs(tiles, &Landing::default())
}

/// The same, each row landing after the one above it.
fn landing_pairs(tiles: Vec<AnyElement>, landing: &Landing) -> gpui::Div {
    let last = tiles.len().checked_sub(1).filter(|last| last % 2 == 0);
    row().children(tiles.into_iter().enumerate().map(|(index, tile)| {
        let tile = if index % 2 == 0 { landing.row(tile) } else { landing.beside(tile) };
        place(if Some(index) == last { token::ROOM } else { token::HALF }, tile)
    }))
}

pub(crate) fn heading(words: &'static str, first: bool, theme: &Theme) -> gpui::Div {
    text(words, TextVariant::Label, Some(Role::TextPrimary), theme)
        .weight(Weight::Semibold)
        .px(pt(space::HAIR + geometry::HAIRLINE))
        .mt(pt(if first { space::HAIR } else { token::SECTION }))
        .mb(pt(token::GAP))
}

impl Panelled<'_> {
    /// A press that tells the model something.
    fn press(
        &self,
        work: impl Fn(&mut WindowModel, &mut gpui::Context<WindowModel>) + 'static,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        let model = self.model.clone();
        move |_, _, cx| model.update(cx, &work)
    }

    /// The same, and the panel closes first.
    fn leave(
        &self,
        work: impl Fn(&mut WindowModel, &mut gpui::Context<WindowModel>) + 'static,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        self.press(move |model, cx| {
            model.close_popover(cx);
            work(model, cx);
        })
    }

    /// Restyling the site, on Chromium's web pages.
    fn restyle(&self) -> Option<Restyle<'_>> {
        let (tab, host) = (self.tab.as_ref().filter(|_| !self.webkit)?, self.host.as_deref()?);
        Some(Restyle {
            model: self.model,
            styling: self.styling,
            host,
            look: tab.look.clone().unwrap_or_default(),
            hidden: self.hidden.clone(),
            theme: self.theme,
        })
    }

    /// Turns the panel to restyling, or back.
    fn turn(&self, restyling: bool) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        let controls = self.controls.clone();
        move |_, _, cx| {
            controls.update(cx, |controls, cx| {
                controls.restyling = restyling;
                cx.notify();
            })
        }
    }

    /// Starts hiding parts of the page, or lists what is hidden first.
    fn hide(&self, _: &App) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        let (model, controls, blocks) = (self.model.clone(), self.controls.clone(), self.hidden.clone());
        move |_, _, cx| {
            if !blocks.is_empty() {
                return hidden_menu(&model, &controls, blocks.clone(), cx);
            }
            model.update(cx, |model, cx| {
                model.close_popover(cx);
                model.command("hide", cx);
            });
        }
    }

    /// "Dark page" and "Restyle", where they work.
    fn looks(&self, cx: &App) -> Vec<AnyElement> {
        let Some(restyle) = self.restyle() else { return Vec::new() };
        let look = restyle.now(cx);
        let dark = look.dark && !look.off;
        let turn = restyle.change(cx, move |look| look.dark = !dark);
        vec![
            Tile::new("page-dark", "Dark page", "moon").named().on(dark).on_click(move |_, _, cx| turn(cx)).into_any_element(),
            Tile::new("page-restyle", "Restyle", "paintbrush")
                .named()
                .on(styled(&look, self.hidden.len() as u32))
                .on_click(self.turn(true))
                .into_any_element(),
        ]
    }

    /// What the page itself can do.
    fn page(&self, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let tab = self.tab.as_ref()?;
        let url = tab.url.clone();
        let share = Tile::new("page-share", "Share", "square.and.arrow.up")
            .disabled(self.host.is_none())
            .on_click(self.leave(move |model, _| model.share_page(url.clone())));
        let find = Tile::new("page-find", "Find in page", "text.magnifyingglass")
            .tip(Some(TooltipSpec::new("Find in page").keys(["⌘", "F"])))
            .on_click(self.leave(|model, cx| model.find_in_page(cx)));
        let percent = tab.zoom.as_ref().map_or(100.0, |zoom| zoom.percent.round());
        let out = IconButton::new("page-zoom-out", "Zoom out", "minus").keys(["⌘", "−"]);
        let in_ = IconButton::new("page-zoom-in", "Zoom in", "plus").keys(["⌘", "+"]);
        let (steps, whole) = (self.model.clone(), self.model.clone());
        let stepper = Stepper::new(
            "page-zoom-reset",
            format!("{percent}%"),
            (out, in_),
            move |up, _, cx| steps.update(cx, |model, cx| model.zoom_page(if up { "zoom-in" } else { "zoom-out" }, cx)),
            move |_, cx| whole.update(cx, |model, cx| model.zoom_page("zoom-reset", cx)),
        )
        .ends(percent <= ZOOM.0, percent >= ZOOM.1);
        let zoom = tile_plate(self.theme).px(pt(space::HAIR + geometry::HAIRLINE)).child(stepper);
        let first = row().child(place(token::QUARTER, share)).child(place(token::QUARTER, find)).child(place(token::HALF, zoom));

        let mut tools = self.looks(cx);
        let muted = tab.muted == Some(true);
        let plays = tab.audible || tab.media.is_some() || self.webkit_plays;
        if self.webkit_plays {
            let float =
                Tile::new("page-float", "Float video", "pip").named().on_click(self.leave(|model, cx| model.float_video(cx)));
            tools.push(float.into_any_element());
        }
        if plays || muted {
            let id = tab.id.clone();
            let mute = Tile::new(
                "page-mute",
                if muted { "Unmute" } else { "Mute" },
                if muted { "speaker.slash.fill" } else { "speaker.wave.2.fill" },
            )
            .named()
            .on(muted)
            .on_click(self.press(move |model, cx| {
                model.mute_tab(id.clone(), !muted, cx);
            }));
            tools.push(mute.into_any_element());
        }
        let first = self.landing.row(first);
        let tools = (!tools.is_empty()).then(|| landing_pairs(tools, &self.landing));
        let translate = self.model.read(cx).translation().map(|page| {
            let ((words, on), working) = (page.tile(), page.working());
            self.landing.row(Tile::new("page-translate", words, "translate").named().on(on).on_click(
                self.leave(move |model, cx| if on || working { model.show_original(cx) } else { model.translate_page(None, cx) }),
            ))
        });
        Some(div().flex().flex_col().gap(pt(token::GAP)).child(first).children(tools).children(translate).into_any_element())
    }

    /// The extensions, to run one or keep it in the address field.
    fn extensions(&self, first: bool, window: &mut Window, cx: &mut App) -> AnyElement {
        let (data, error, busy) = {
            let listing = self.listing.read(cx);
            (listing.data.clone(), listing.error.clone().or_else(|| listing.action_error.clone()), listing.busy)
        };
        let tiles: Vec<AnyElement> = data.iter().flatten().map(|extension| self.extension(extension, busy, window, cx)).collect();
        let more = Tile::new("extensions-get", "Get extensions", "plus").on_click(self.leave(|model, cx| {
            model.new_tab(Some(STORE.to_owned()), cx);
        }));
        let head = self.landing.row(heading("Extensions", first, self.theme));
        let tiles = tiles.into_iter().chain([place(token::QUARTER, more).into_any_element()]);
        let tiles = row().children(tiles.enumerate().map(|(index, tile)| {
            let tile = if index % token::ACROSS == 0 { self.landing.row(tile) } else { self.landing.beside(tile) };
            tile.flex_none()
        }));
        div()
            .child(head)
            .children(error.map(|error| {
                div().mb(pt(token::GAP)).child(notice("page-extensions-error", NoticeTone::Error, error, window, cx))
            }))
            .child(tiles)
            .into_any_element()
    }

    fn extension(&self, extension: &ExtensionInfo, busy: bool, window: &mut Window, cx: &mut App) -> AnyElement {
        let id = |part: &str| gpui::ElementId::Name(format!("page-extension-{part}{}", extension.id).into());
        let runs = extension.enabled && extension.has_action.unwrap_or(false);
        let said = if !extension.enabled {
            Some("Off".to_owned())
        } else if runs {
            extension.action_title.clone().filter(|title| !title.is_empty() && *title != extension.name)
        } else {
            Some("Runs on its own".to_owned())
        };
        let mut tip = TooltipSpec::new(SharedString::from(extension.name.clone()));
        if let Some(said) = said {
            tip = tip.detail(said);
        }
        let over = window.use_keyed_state(id("over-"), cx, |_, _| false);
        let shows = use_hover_fade(id("pin-shows-"), *over.read(cx), self.theme.reduce_motion, window, cx) as f32;
        let pin = (runs && shows > 0.0).then(|| self.pin(extension, shows));
        let icon = crate::pinned::extension_icon(self.model, &extension.id, &extension.icon, cx);
        let tile = Tile::new(id(""), extension.name.clone(), "puzzlepiece")
            .art(div().when(!extension.enabled, |icon| icon.opacity(opacity::DISABLED)).child(icon))
            .tip(Some(tip))
            .on_click({
                let (panel, extension) = (self.handles(), extension.clone());
                move |_, _, cx| {
                    if !runs {
                        return extension_menu(&panel, &extension, cx);
                    }
                    let id = extension.id.clone();
                    if !busy {
                        panel.0.update(cx, |model, cx| model.run_extension(id, cx));
                    }
                }
            });
        let (panel, of) = (self.handles(), extension.clone());
        let cell = div()
            .id(id("cell-"))
            .relative()
            .flex_none()
            .w(pt(token::QUARTER))
            .on_hover(move |on, _, cx| {
                over.update(cx, |over, cx| {
                    *over = *on;
                    cx.notify();
                })
            })
            .child(tile)
            .children(pin);
        context_menu(cell, move |_, cx| extension_menu(&panel, &of, cx)).into_any_element()
    }

    /// Over an extension's corner while the pointer is on it: kept in the
    /// address field, or not.
    fn pin(&self, extension: &ExtensionInfo, shows: f32) -> AnyElement {
        let (panel, id, kept) = (self.handles(), extension.id.clone(), extension.pinned);
        CornerButton::new(
            gpui::ElementId::Name(format!("page-extension-pin-{id}").into()),
            format!("{} {}", if kept { "Unpin" } else { "Pin" }, extension.name),
            if kept { "pin.fill" } else { "pin" },
        )
        .on(kept)
        .shown(shows)
        .on_click(move |_, _, cx| change(&panel, Request::ExtensionsPin { id: id.clone(), pinned: !kept }, cx))
        .into_any_element()
    }

    fn handles(&self) -> Handles {
        (self.model.clone(), self.listing.clone())
    }

    /// How the page's site is set up.
    fn site(&self, cx: &mut App) -> Option<AnyElement> {
        let (tab, host) = (self.tab.as_ref()?, self.host.as_ref()?);
        let mut facts = vec![self.blocking(tab, host, cx)];
        let (url, to) = (tab.url.clone(), if self.webkit { PageEngine::Chromium } else { PageEngine::Webkit });
        facts.push(
            Fact::new("page-engine", "safari", "Engine", if self.webkit { "WebKit" } else { "Chromium" })
                .on(self.webkit)
                .tip(if self.webkit {
                    "Open this site in Chromium"
                } else {
                    "Open this site in WebKit, which plays protected video"
                })
                .on_click(self.press(move |model, cx| {
                    crate::webkit::move_site(model, &url, to, cx);
                }))
                .into_any_element(),
        );
        // Chromium's own, which don't reach WebKit's pages.
        if !self.webkit {
            let settings = site_settings_url(&tab.url);
            facts.push(
                Fact::new("page-permissions", "hand.raised", "Permissions", "See them all")
                    .tip("Camera, microphone, location and the rest")
                    .on_click(self.leave(move |model, cx| {
                        model.new_tab(settings.clone(), cx);
                    }))
                    .into_any_element(),
            );
        }
        facts.extend(self.links(host, cx));
        let (id, awake) = (tab.id.clone(), tab.keep_awake == Some(true));
        facts.push(
            Fact::new("page-awake", "cup.and.saucer", "Keep awake", if awake { "On" } else { "Off" })
                .on(awake)
                .tip("Never put this tab to sleep")
                .on_click(self.press(move |model, cx| {
                    model.run(Call::TabsKeepAwake { tab_id: id.clone(), awake: !awake }, cx);
                }))
                .into_any_element(),
        );
        let head = self.landing.row(heading("This site", false, self.theme));
        Some(div().child(head).child(landing_pairs(facts, &self.landing)).into_any_element())
    }

    fn blocking(&self, tab: &Tab, host: &str, cx: &App) -> AnyElement {
        let known = self.controls.read(cx).blocking.as_ref().map(|adblock| Blocking::on(adblock, host));
        let words = if self.webkit { "Not in WebKit" } else { known.map_or("…", Blocking::words) };
        let fact = Fact::new("page-blocking", "shield.lefthalf.filled", "Ad blocking", words);
        let (Some(known), false) = (known.filter(|known| *known != Blocking::Missing), self.webkit) else {
            return fact.disabled(true).into_any_element();
        };
        let (controls, model, id, host) = (self.controls.clone(), self.model.clone(), tab.id.clone(), host.to_owned());
        fact.on(known == Blocking::On)
            .on_click(move |_, _, cx| {
                let request = match known {
                    // Off for every site: that is Settings' to change.
                    Blocking::Off | Blocking::Missing => {
                        return model.update(cx, |model, cx| {
                            model.settings_at = Some((Section::Blocking, "Ad and tracker blocking"));
                            model.open_panel(Panel::Settings, cx);
                        });
                    }
                    Blocking::On => {
                        if !model.update(cx, |model, cx| model.command("adblock site toggle", cx)) {
                            return;
                        }
                        Request::SettingsGet {}
                    }
                    Blocking::OffHere => {
                        Request::SettingsSet { key: PreferenceKey::AdblockException, value: serde_json::json!(host) }
                    }
                };
                ask_blocking(&controls, &model, request, cx);
                // The page is drawn again with it, as it would have loaded.
                model.update(cx, |model, cx| model.reload_tab(id.clone(), cx));
            })
            .into_any_element()
    }

    /// The Space the site's links open in. A private window has none.
    fn links(&self, host: &str, cx: &App) -> Option<AnyElement> {
        self.model.read(cx).state().active_space.as_ref()?;
        let prefs = crate::prefs::get(cx);
        let set = place_of_links(&prefs.link_rules, host).map(|place| place.now(&prefs.spaces)).filter(|p| *p != LinkPlace::Tab);
        let words = set.as_ref().map_or("Any Space".to_owned(), |place| place.name(&prefs.spaces));
        let tip = if prefs.link_rules_inside {
            "Where links to this site open"
        } else {
            "Where links to this site from other apps open"
        };
        let (model, host) = (self.model.clone(), host.to_owned());
        let fact = Fact::new("page-links", "square.on.square", "Opens in", words)
            .on(set.is_some())
            .tip(tip)
            .on_click(move |_, _, cx| links_menu(&model, &host, cx));
        Some(fact.into_any_element())
    }

    /// Whether the connection is private, and everything else.
    fn foot(&self, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let tab = self.tab.as_ref()?;
        let open = self.controls.read(cx).foot;
        let turn = |to: Foot| {
            let controls = self.controls.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                controls.update(cx, |controls, cx| {
                    controls.foot = if open == to || (open == Foot::Forget && to == Foot::More) { Foot::Closed } else { to };
                    cx.notify();
                })
            }
        };
        let (name, symbol, tone, means) = connection_said(tab);
        let connection = Tile::new("page-connection", name, symbol)
            .named()
            .foot(false)
            .when(tone != Role::TextPrimary, |tile| tile.tone(tone))
            .busy(matches!(tab.security, Some(Security::Pending) | None))
            .on_click(turn(Foot::Connection));
        let more = Tile::new("page-more", "More", "ellipsis").foot(true).on_click(turn(Foot::More));
        let reduce = self.theme.reduce_motion;
        let explained = fold("page-connection-words", open == Foot::Connection, reduce, window, cx, |_, _| {
            let mut words = means.to_owned();
            if self.webkit {
                words.push_str(" WebKit keeps its own sign-ins.");
            }
            div()
                .pt(pt(token::INSET))
                .px(pt(space::HAIR + geometry::HAIRLINE))
                .child(spoken(
                    text(words.clone(), TextVariant::Label, Some(Role::TextSecondary), self.theme),
                    "page-connection-means",
                    words,
                ))
                .into_any_element()
        });
        let rest = fold("page-more-list", open == Foot::More, reduce, window, cx, |window, cx| self.rest(tab, window, cx));
        let forget = self
            .host
            .as_deref()
            .and_then(|host| fold("page-forget", open == Foot::Forget, reduce, window, cx, |_, _| self.forget(host)));
        let rule = div().h(pt(geometry::HAIRLINE)).bg(color(self.theme.colors.get(Role::BorderDefault)));
        Some(
            self.landing
                .row(
                    div()
                        .mt(pt(token::SECTION))
                        .child(rule)
                        .child(
                            div()
                                .mt(pt(token::INSET))
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(connection)
                                .child(more),
                        )
                        .children(explained)
                        .children(rest)
                        .children(forget),
                )
                .into_any_element(),
        )
    }

    fn rest(&self, tab: &Tab, window: &mut Window, cx: &mut App) -> AnyElement {
        let tile = |id: &'static str, label: &'static str| Tile::new(id, label, "").words();
        let mut tiles = vec![
            tile("page-print", "Print…").on_click(self.leave(|model, cx| model.print_page(cx))).into_any_element(),
            tile("page-save", "Save page…").on_click(self.leave(|model, cx| model.save_page(cx))).into_any_element(),
            tile("page-passwords", "Passwords")
                .on_click(self.leave(|model, cx| {
                    model.command("browser passwords", cx);
                }))
                .into_any_element(),
        ];
        let mut means = None;
        if let Some(host) = &self.host {
            if !self.webkit {
                let settings = site_settings_url(&tab.url);
                let open = self.leave(move |model, cx| {
                    model.new_tab(settings.clone(), cx);
                });
                tiles.push(tile("page-settings", "Site settings").on_click(open).into_any_element());
            }
            // Held until it is full, and its line says what goes meanwhile.
            let grip = window.use_keyed_state("page-forget-grip", cx, |_, _| Grip::default());
            let forgetting = self.controls.read(cx).forgetting;
            let asks = self.controls.clone();
            let (controls, model, host) = (self.controls.clone(), self.model.clone(), host.clone());
            tiles.push(
                CarryButton::new(
                    "page-forget-site",
                    match forgetting {
                        Forgetting::Not => Carries::Ready("Forget this site".into()),
                        Forgetting::Now => Carries::Busy("Forgetting".into()),
                        Forgetting::Done => Carries::Done("Forgotten".into()),
                    },
                )
                .tile()
                .held(&grip, "Keep holding", move |_, cx| {
                    asks.update(cx, |controls, cx| {
                        controls.foot = Foot::Forget;
                        cx.notify();
                    })
                })
                .on_click(move |_, _, cx| forget_held(&controls, &model, host.clone(), cx))
                .into_any_element(),
            );
            let told = grip.read(cx).tells() || forgetting != Forgetting::Not;
            means = fold("page-forget-words", told, self.theme.reduce_motion, window, cx, |_, _| {
                let means = "Signs you out of it. History, bookmarks and downloads stay.";
                div()
                    .pt(pt(space::SM))
                    .px(pt(space::HAIR + geometry::HAIRLINE))
                    .child(spoken(
                        text(means, TextVariant::Label, Some(Role::TextSecondary), self.theme),
                        "page-forget-says",
                        means,
                    ))
                    .into_any_element()
            });
        }
        let extensions = tile("extensions-manage", "Extensions").on_click(self.leave(|model, cx| {
            model.tell(Request::ExtensionsManage { id: None }, cx);
        }));
        tiles.push(extensions.into_any_element());
        div().pt(pt(token::INSET)).child(pairs(tiles)).children(means).into_any_element()
    }

    /// The question VoiceOver gets in place of a press that is held.
    fn forget(&self, host: &str) -> AnyElement {
        let controls = self.controls.clone();
        let (clear, asked) = (host.to_owned(), format!("Forget {}?", plain_host(host)));
        let means = "Its cookies, site data and cached files are removed from Chromium and WebKit, and you are signed out of it. \
                     Your history, bookmarks and downloads stay.";
        let cancel = Button::new("page-forget-cancel", "Cancel").on_click(move |_, _, cx| {
            controls.update(cx, |controls, cx| {
                controls.foot = Foot::More;
                cx.notify();
            })
        });
        let forget = Button::new("page-forget-yes", "Forget")
            .variant(ButtonVariant::Danger)
            .on_click(self.leave(move |model, cx| model.forget_and_say(clear.clone(), cx)));
        div()
            .pt(pt(token::INSET))
            .px(pt(space::HAIR + geometry::HAIRLINE))
            .flex()
            .flex_col()
            .gap_t(Space::Xs)
            .child(spoken(
                text(asked.clone(), TextVariant::Body, Some(Role::TextPrimary), self.theme).weight(Weight::Semibold),
                "page-forget-asks",
                asked,
            ))
            .child(spoken(text(means, TextVariant::Label, Some(Role::TextSecondary), self.theme), "page-forget-means", means))
            .child(div().pt(pt(space::XS)).flex().flex_row().justify_end().gap_t(Space::Sm).child(cancel).child(forget))
            .into_any_element()
    }
}

/// Forgets the site whose tile was held. The tile says so itself while the
/// panel is open; once it isn't, a note does.
fn forget_held(controls: &Entity<Controls>, model: &Entity<WindowModel>, host: String, cx: &mut App) {
    fn to(controls: &Entity<Controls>, forgetting: Forgetting, cx: &mut App) {
        controls.update(cx, |controls, cx| {
            controls.forgetting = forgetting;
            cx.notify();
        });
    }
    to(controls, Forgetting::Now, cx);
    let forgotten = model.update(cx, |model, cx| model.forget_site(&host, cx));
    let (controls, model) = (controls.clone(), model.clone());
    cx.spawn(async move |cx| {
        let result = forgotten.await;
        let told = cx.update(|cx| {
            let told = result.is_ok() && controls.read(cx).open;
            to(&controls, if told { Forgetting::Done } else { Forgetting::Not }, cx);
            if !told {
                model.update(cx, |model, cx| model.say_forgotten(&host, result, cx));
            }
            told
        });
        if told {
            cx.background_executor().timer(hold::DONE).await;
            cx.update(|cx| to(&controls, Forgetting::Not, cx));
        }
    })
    .detach();
}

/// The window, and the list its extensions are in.
type Handles = (Entity<WindowModel>, Entity<Listing>);

/// Changes an extension, then asks for the list again.
fn change(panel: &Handles, request: Request, cx: &mut App) {
    let (model, listing) = panel.clone();
    act(&panel.1, &panel.0, request, move |cx| load(&listing, &model, cx), cx);
}

fn extension_menu(panel: &Handles, extension: &ExtensionInfo, cx: &mut App) {
    let runs = extension.enabled && extension.has_action.unwrap_or(false);
    let mut items = Vec::new();
    if runs {
        let (words, symbol) = if extension.pinned { ("Unpin", "pin.slash") } else { ("Pin to the Address Bar", "pin") };
        items.push(MenuItem::action("pin", words).symbol(symbol));
    }
    items.push(MenuItem::action("switch", if extension.enabled { "Turn Off" } else { "Turn On" }).enabled(extension.can_toggle));
    items.push(MenuItem::Separator);
    items.push(MenuItem::action("manage", "Manage Extension"));
    let (panel, extension) = (panel.clone(), extension.clone());
    show_menu(
        items,
        move |chosen, cx| {
            let id = extension.id.clone();
            match chosen.as_deref() {
                Some("pin") => change(&panel, Request::ExtensionsPin { id, pinned: !extension.pinned }, cx),
                Some("switch") => change(&panel, Request::ExtensionsSetEnabled { id, enabled: !extension.enabled }, cx),
                Some("manage") => panel.0.update(cx, |model, cx| {
                    model.close_popover(cx);
                    model.tell(Request::ExtensionsManage { id: Some(id) }, cx);
                }),
                _ => {}
            }
        },
        cx,
    );
}

/// Something more to hide, or a way back for what is hidden here.
fn hidden_menu(model: &Entity<WindowModel>, controls: &Entity<Controls>, blocks: Vec<HiddenBlock>, cx: &mut App) {
    let mut items = vec![MenuItem::action("hide", "Hide Something…").symbol("eye.slash"), MenuItem::Separator];
    items.extend(blocks.iter().enumerate().map(|(index, block)| {
        let name = if block.label.is_empty() { &block.selector } else { &block.label };
        MenuItem::action(index.to_string(), format!("Put Back {name}"))
    }));
    let (model, controls) = (model.clone(), controls.clone());
    show_menu(
        items,
        move |chosen, cx| {
            let Some(chosen) = chosen else { return };
            if chosen == "hide" {
                return model.update(cx, |model, cx| {
                    model.close_popover(cx);
                    model.command("hide", cx);
                });
            }
            let Some(block) = chosen.parse::<usize>().ok().and_then(|index| blocks.get(index)).cloned() else { return };
            let answer = model
                .read(cx)
                .engine()
                .clone()
                .request(&Request::AdblockPutBack { site: block.site, selector: block.selector }, cx);
            cx.spawn(async move |cx| {
                let answer = answer.await;
                cx.update(|cx| match answer {
                    Ok(_) => ask_blocking(&controls, &model, Request::SettingsGet {}, cx),
                    Err(error) => model.update(cx, |model, cx| model.fail(error.0, cx)),
                });
            })
            .detach();
        },
        cx,
    );
}

fn links_menu(model: &Entity<WindowModel>, host: &str, cx: &mut App) {
    let prefs = crate::prefs::get(cx);
    let now = place_of_links(&prefs.link_rules, host).map(|place| place.now(&prefs.spaces)).unwrap_or_default();
    let mut items = vec![MenuItem::action("any", "Any Space").checked(now == LinkPlace::Tab), MenuItem::Separator];
    items.extend(prefs.spaces.iter().filter(|space| !space.deleting && !space.closed).map(|space| {
        let place = LinkPlace::Space(space.id.clone());
        MenuItem::action(place.encode(), space.name.clone()).checked(now == place)
    }));
    items.push(MenuItem::Separator);
    items.push(MenuItem::action("rules", "Link Rules…"));
    let (model, host) = (model.clone(), host.to_owned());
    show_menu(
        items,
        move |chosen, cx| {
            let Some(chosen) = chosen else { return };
            if chosen == "rules" {
                return model.update(cx, crate::link_rules::show_rules);
            }
            let space = match LinkPlace::parse(&chosen) {
                Some(LinkPlace::Space(id)) => Some(id),
                _ => None,
            };
            match links_open_in(&crate::prefs::get(cx).link_rules, &host, space.as_deref()) {
                Some(rules) => crate::prefs::set_link_rules(cx, rules),
                None => model.update(cx, |model, cx| {
                    model.fail(format!("Merlin keeps {MAX_RULES} link rules. Delete one in Settings first."), cx)
                }),
            }
            model.update(cx, |_, cx| cx.notify());
        },
        cx,
    );
}

/// How the page reached this Mac: a name, its icon and colour, and what it
/// means.
fn connection_said(tab: &Tab) -> (&'static str, &'static str, Role, &'static str) {
    let icon = security_badge(tab.security).icon;
    match tab.security {
        Some(Security::Secure) => (
            "Secure",
            icon,
            Role::TextPrimary,
            "Your connection to this site is private. What you send is encrypted on its way to the site.",
        ),
        Some(Security::Insecure) if on_this_mac(&tab.url) => (
            "On this Mac",
            "desktopcomputer",
            Role::TextPrimary,
            "This site is on this Mac. What you send to it never leaves the Mac.",
        ),
        Some(Security::Insecure) => (
            "Not secure",
            icon,
            Role::TextWarning,
            "Your connection to this site is not private. Do not enter passwords or payment details.",
        ),
        Some(Security::Dangerous) => (
            "Dangerous",
            icon,
            Role::TextDanger,
            "This site is flagged as dangerous, or its certificate is not valid. Do not enter passwords, payment details or \
             other private information.",
        ),
        Some(Security::Internal) => ("Merlin page", icon, Role::TextPrimary, "This page is part of Merlin."),
        Some(Security::Pending) | None => (
            "Checking…",
            icon,
            Role::TextPrimary,
            "This page is still opening. Merlin can say whether the connection is private once it has loaded.",
        ),
    }
}

// Each works in WebKit too, where Chromium's own can't reach the page.
impl WindowModel {
    /// Runs `tool` on a WebKit page, or `command` in Chromium.
    fn page_tool(&mut self, tool: &'static str, command: &'static str, cx: &mut gpui::Context<Self>) {
        let Some(tab_id) = self.active_tab().map(|tab| tab.id.clone()) else { return };
        if !crate::webkit::run_tool(&tab_id, tool, cx) {
            self.command(command, cx);
        }
    }

    /// `zoom-in`, `zoom-out` or `zoom-reset`.
    pub(crate) fn zoom_page(&mut self, tool: &'static str, cx: &mut gpui::Context<Self>) {
        let command = match tool {
            "zoom-in" => "browser zoom-in",
            "zoom-out" => "browser zoom-out",
            _ => "browser zoom-reset",
        };
        self.page_tool(tool, command, cx);
    }

    fn print_page(&mut self, cx: &mut gpui::Context<Self>) {
        self.page_tool("print", "browser print", cx);
    }

    fn save_page(&mut self, cx: &mut gpui::Context<Self>) {
        self.page_tool("save", "browser save-page", cx);
    }

    fn float_video(&mut self, cx: &mut gpui::Context<Self>) {
        if let Some(tab_id) = self.active_tab().map(|tab| tab.id.clone()) {
            crate::webkit::run_tool(&tab_id, "float", cx);
        }
    }

    fn find_in_page(&mut self, cx: &mut gpui::Context<Self>) {
        let Some(tab_id) = self.active_tab().map(|tab| tab.id.clone()) else { return };
        if !crate::webkit::find(&tab_id, FindAsk::Open, cx) {
            self.command("find", cx);
        }
    }

    /// The system's share menu, under the button.
    fn share_page(&mut self, url: String) {
        let (Some(host), Some(anchor)) = (self.host, anchor(self, AnchorName::Extensions)) else { return };
        crate::gpui_app::later(move |_| {
            merlin_macos::share::share(host, &url, (anchor.x, anchor.y, anchor.width, anchor.height));
        });
    }

    /// Clears what both engines keep for the host's site, and signs out.
    fn forget_site(&mut self, host: &str, cx: &mut gpui::Context<Self>) -> gpui::Task<Result<(), String>> {
        let types = vec![ClearDataType::Cookies, ClearDataType::Cache];
        let request = Request::PrivacyClearData { since: 0.0, types, site: Some(host.to_owned()) };
        let answer = self.engine().clone().request(&request, cx);
        cx.spawn(async move |_, _| answer.await.map(|_| ()).map_err(|error| error.0))
    }

    /// The same, and a note says so.
    fn forget_and_say(&mut self, host: String, cx: &mut gpui::Context<Self>) {
        let forgotten = self.forget_site(&host, cx);
        cx.spawn(async move |this, cx| {
            let result = forgotten.await;
            let _ = this.update(cx, |model, cx| model.say_forgotten(&host, result, cx));
        })
        .detach();
    }

    fn say_forgotten(&mut self, host: &str, result: Result<(), String>, cx: &mut gpui::Context<Self>) {
        match result {
            Ok(()) => self.say("checkmark.circle", format!("Forgot {}", plain_host(host)), cx),
            Err(error) => self.fail(error, cx),
        }
    }
}

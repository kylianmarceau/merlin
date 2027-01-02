//! Restyling a site, inside the page controls: a dark page, a colour over it,
//! a font, the size of its text, and what is hidden there. The page follows
//! each change at once, and its site keeps the look (`tab.look`).

use gpui::{
    AnyElement, App, Bounds, ClickEvent, DispatchPhase, ElementId, Entity, MouseButton, MouseDownEvent, MouseUpEvent, Pixels,
    SharedString, Window, canvas, div, fill, linear_color_stop, linear_gradient, point, prelude::*, size,
};
use merlin_protocol::Request;
use merlin_protocol::types::{HiddenBlock, SiteLook};
use merlin_state::note::{NoteAct, SiteAsItWas};
use merlin_state::page_controls::plain_host;
use merlin_state::site_look::{FONTS, Swatch, amount_at, amount_place, changed, hidden_said, other_font, stepped_size, swatches};
use merlin_state::space_colour::worn;
use merlin_theme::motion::{controls::slider as motion, press_scale};
use merlin_theme::tokens::{geometry, page_controls as token, space};
use merlin_theme::{Rgba, Role, Theme};
use merlin_ui::button::{Button, ButtonSize, ButtonVariant, IconButton};
use merlin_ui::controls::Toggle;
use merlin_ui::fold::fold;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::leaving::Ghost;
use merlin_ui::menu::{MenuItem, show_menu};
use merlin_ui::motion::use_latest;
use merlin_ui::press::Interaction;
use merlin_ui::slider::{Slider, SliderPose, slider_place};
use merlin_ui::style::{Radius, TextVariant, Tokens, Weight, color, pt, text};
use merlin_ui::tiles::{Fact, Tile, tile_plate};
use merlin_ui::tooltip::{TooltipSpec, with_tooltip};

use crate::model::WindowModel;
use crate::page_controls::{heading, pairs};

/// How much colour a site starts with, in percent; the slider catches there.
const USUAL: u32 = 60;

/// How far a Space's own colour is lightened to sit beside the others.
const LIGHTER: f32 = 0.35;

/// What the panel changed that Chromium may not have said back yet.
#[derive(Debug, Default)]
pub struct Styling {
    /// The site and how it should look now.
    wanted: Option<(String, SiteLook)>,
    /// A change is on its way; another one waits for its answer, so a drag
    /// along the slider never piles up.
    sending: bool,
    stale: bool,
    /// The site is shown as it is while the button is held.
    comparing: bool,
}

impl Styling {
    /// Forgets what was asked for once Chromium says the same of `host`'s
    /// site, or whatever it says when the panel opens (`anew`).
    pub fn settle(&mut self, host: Option<&str>, look: &SiteLook, anew: bool) {
        let said = |(site, wanted): &(String, SiteLook)| host.is_some_and(|host| plain_host(host) == site) && wanted == look;
        if !self.sending && (anew || self.wanted.as_ref().is_some_and(said)) {
            self.wanted = None;
        }
    }
}

/// Everything the panel's face draws from.
pub struct Restyle<'a> {
    pub model: &'a Entity<WindowModel>,
    pub styling: &'a Entity<Styling>,
    /// The page's host, as it is.
    pub host: &'a str,
    /// Its look as Chromium has it.
    pub look: SiteLook,
    pub hidden: Vec<HiddenBlock>,
    pub theme: &'a Theme,
}

/// Ends a comparison the panel closed on.
pub fn stop_comparing(styling: &Entity<Styling>, model: &Entity<WindowModel>, cx: &mut App) {
    if styling.read(cx).comparing {
        compare(styling, model, None, cx);
    }
}

fn compare(styling: &Entity<Styling>, model: &Entity<WindowModel>, site: Option<String>, cx: &mut App) {
    styling.update(cx, |styling, cx| {
        styling.comparing = site.is_some();
        cx.notify();
    });
    model.update(cx, |model, cx| model.tell(Request::SitesCompare { site }, cx));
}

/// Gives the site `look`, now in the panel and next in its pages.
fn wear(styling: &Entity<Styling>, model: &Entity<WindowModel>, site: String, look: SiteLook, cx: &mut App) {
    let send = styling.update(cx, |styling, cx| {
        styling.wanted = Some((site, look));
        styling.stale = styling.sending;
        cx.notify();
        !std::mem::replace(&mut styling.sending, true)
    });
    if send {
        deliver(styling.clone(), model.clone(), cx);
    }
}

fn deliver(styling: Entity<Styling>, model: Entity<WindowModel>, cx: &mut App) {
    let Some((site, look)) = styling.read(cx).wanted.clone() else { return };
    let answer = model.read(cx).engine().clone().request(&Request::SitesSetLook { site, look, hidden: None }, cx);
    cx.spawn(async move |cx| {
        let answer = answer.await;
        cx.update(|cx| {
            let again = styling.update(cx, |styling, cx| {
                let again = std::mem::take(&mut styling.stale) && answer.is_ok();
                styling.sending = again;
                if answer.is_err() {
                    styling.wanted = None;
                    cx.notify();
                }
                again
            });
            match answer {
                Err(error) => model.update(cx, |model, cx| model.fail(error.0, cx)),
                Ok(_) if again => deliver(styling, model, cx),
                Ok(_) => {}
            }
        });
    })
    .detach();
}

impl WindowModel {
    /// Puts back a look and what was hidden with it.
    pub(crate) fn restyle(&mut self, was: &SiteAsItWas, cx: &mut gpui::Context<Self>) {
        let was = was.clone();
        self.tell(Request::SitesSetLook { site: was.site, look: was.look, hidden: Some(was.hidden) }, cx);
    }
}

impl Restyle<'_> {
    fn site(&self) -> String {
        plain_host(self.host).to_owned()
    }

    /// The look as the panel shows it: what was just asked for, until
    /// Chromium says so too.
    pub fn now(&self, cx: &App) -> SiteLook {
        match &self.styling.read(cx).wanted {
            Some((site, look)) if *site == plain_host(self.host) => look.clone(),
            _ => self.look.clone(),
        }
    }

    /// Changes the look by `change`; it shows even if it was switched off.
    pub fn change(&self, cx: &App, change: impl Fn(&mut SiteLook) + 'static) -> impl Fn(&mut App) + 'static {
        let (styling, model, site, look) = (self.styling.clone(), self.model.clone(), self.site(), self.now(cx));
        move |cx| wear(&styling, &model, site.clone(), changed(&look, &change), cx)
    }

    /// The face: `back` turns the panel to its first one, `hide` starts
    /// hiding parts of the page or lists what is hidden.
    pub fn face(
        &self,
        back: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        hide: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let look = self.now(cx);
        let blocks: Vec<&HiddenBlock> = self.hidden.iter().collect();
        let hiding = Fact::new("restyle-hide", "eye.slash", "Hide parts", hidden_said(&blocks))
            .on(!blocks.is_empty() && !look.off)
            .on_click(hide);
        // How much of it unfolds with a colour, and folds away as it was.
        let tinted = (!look.colour.is_empty()).then(|| look.clone());
        let (open, still) = (tinted.is_some(), self.theme.reduce_motion);
        let last = use_latest("restyle-tint", tinted, window, cx).unwrap_or_default();
        let amount =
            fold("restyle-amount-row", open, still, window, cx, |_, _| Ghost::new(!open, self.amount(&last)).into_any_element());
        div()
            .child(self.head(&look, back))
            .child(self.dark(&look, window, cx))
            .child(heading("Colour", false, self.theme))
            .child(self.colours(&look, window, cx))
            .children(amount)
            .child(heading("Font", false, self.theme))
            .child(self.fonts(&look, cx))
            .child(heading("Text size", false, self.theme))
            .child(self.size(&look, cx))
            .child(div().mt(pt(token::SECTION)).child(hiding))
            .child(self.foot(&look, cx))
            .into_any_element()
    }

    fn head(&self, look: &SiteLook, back: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> AnyElement {
        let (styling, model, site, now) = (self.styling.clone(), self.model.clone(), self.site(), look.clone());
        let title = div()
            .min_w_0()
            .flex_1()
            .flex()
            .flex_col()
            .child(text("Restyle", TextVariant::Body, Some(Role::TextPrimary), self.theme).weight(Weight::Semibold))
            .child(text(self.site(), TextVariant::Caption, Some(Role::TextSecondary), self.theme).truncate());
        div()
            .h(pt(token::HEAD))
            .mb(pt(token::INSET))
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(space::SM))
            .child(IconButton::new("restyle-back", "Back to page controls", "chevron.left").radius(Radius::Pill).on_click(back))
            .child(title)
            .child(Toggle::new("restyle-on", "Use this style", !look.off).on_change(move |on, _, cx| {
                wear(&styling, &model, site.clone(), SiteLook { off: !on, ..now.clone() }, cx);
            }))
            .into_any_element()
    }

    fn dark(&self, look: &SiteLook, window: &mut Window, cx: &mut App) -> AnyElement {
        let dark = look.dark && !look.off;
        let turn = self.change(cx, move |look| look.dark = !dark);
        let moon = icon("moon", Role::TextPrimary, IconSize::Medium, IconWeight::Medium, self.theme, window, cx);
        tile_plate(self.theme)
            .h(pt(token::LINE_ROW))
            .radius(Radius::Card)
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(space::XS))
            .pl(pt(space::XS))
            .pr(pt(space::SM))
            .child(div().flex_none().w(pt(token::MARK)).flex().justify_center().child(moon))
            .child(
                text("Dark page", TextVariant::Body, Some(Role::TextPrimary), self.theme)
                    .weight(Weight::Medium)
                    .min_w_0()
                    .flex_1(),
            )
            .child(Toggle::new("restyle-dark", "Dark page", dark).on_change(move |_, _, cx| turn(cx)))
            .into_any_element()
    }

    fn colours(&self, look: &SiteLook, window: &mut Window, cx: &mut App) -> AnyElement {
        let space = {
            let state = self.model.read(cx).state();
            let prefs = crate::prefs::get(cx);
            let active = state.active_space.as_deref().and_then(|id| prefs.spaces.iter().find(|space| space.id == id));
            let worn = active.map(|space| worn(space.theme.as_ref(), self.theme.accent).0.hex);
            worn.and_then(Rgba::parse_opaque_hex).map(|colour| colour.towards(Rgba::WHITE, LIGHTER).to_hex())
        };
        let dots: Vec<AnyElement> =
            swatches(space, &look.colour).into_iter().map(|swatch| self.dot(swatch, look, window, cx)).collect();
        div()
            .id("restyle-colours")
            .role(gpui::Role::RadioGroup)
            .aria_label("Colour")
            .px(pt(space::HAIR))
            .flex()
            .flex_row()
            .justify_between()
            .children(dots)
            .into_any_element()
    }

    /// A colour to choose, ringed while the site wears it.
    fn dot(&self, swatch: Swatch, look: &SiteLook, window: &mut Window, cx: &mut App) -> AnyElement {
        let id = ElementId::Name(format!("restyle-colour-{}", swatch.name).into());
        let chosen = swatch.colour.eq_ignore_ascii_case(&look.colour);
        let interaction = Interaction::of(&id, window, cx);
        let scale = interaction.scale(press_scale::CONTROL, window, cx);
        let colour = swatch.colour.clone();
        let pick = self.change(cx, move |look| look.colour.clone_from(&colour));
        let ring = Role::TextPrimary;
        let paint = Rgba::parse_opaque_hex(&swatch.colour);
        let line = color(Rgba::WHITE.with_alpha(0.35));
        let face = div().size_full().rounded(pt(token::DOT / 2.0)).border(pt(geometry::HAIRLINE)).border_color(line);
        let face = match paint {
            Some(paint) => face.bg(color(paint)),
            // The site's own colours: half dark, half light.
            None => face.bg(linear_gradient(
                90.0,
                linear_color_stop(color(token::DOT_DARK), 0.5),
                linear_color_stop(color(Rgba::WHITE), 0.5),
            )),
        };
        let focused = window.last_input_was_keyboard() && interaction.focus.is_focused(window);
        let dot = div()
            .id(id.clone())
            .role(gpui::Role::RadioButton)
            .aria_label(swatch.name)
            .aria_selected(chosen)
            .relative()
            .flex_none()
            .size(pt(token::DOT))
            .scale(scale)
            .child(face)
            .when(chosen || focused, |dot| {
                let out = pt(-token::DOT_OUT);
                let tone = if focused { Role::FocusRing } else { ring };
                dot.child(
                    div()
                        .absolute()
                        .top(out)
                        .left(out)
                        .right(out)
                        .bottom(out)
                        .rounded(pt(token::DOT / 2.0 + token::DOT_OUT))
                        .border(pt(token::DOT_RING))
                        .border_color(color(self.theme.colors.get(tone))),
                )
            })
            .on_click(move |_, _, cx| pick(cx));
        let tip = TooltipSpec::new(swatch.name);
        with_tooltip(interaction.wire(dot, true), (id, "tip"), Some(tip), window, cx).into_any_element()
    }

    fn amount(&self, look: &SiteLook) -> AnyElement {
        let (styling, model, site, now) = (self.styling.clone(), self.model.clone(), self.site(), look.clone());
        let place = amount_place(look.amount);
        let end = Rgba::parse_opaque_hex(&look.colour).unwrap_or(Rgba::WHITE);
        let slider = Slider::new("restyle-amount", "How much colour", place, format!("{}%", look.amount))
            .face(token::ROOM, token::SLIDE, move |bounds, pose, window| paint_amount(pose, end, bounds, window))
            .home(amount_place(USUAL))
            .gives(token::INSET - space::HAIR)
            .on_change(move |place, _, cx| {
                let look = changed(&now, |look| look.amount = amount_at(place));
                wear(&styling, &model, site.clone(), look, cx);
            });
        div().mt(pt(token::INSET)).child(slider).into_any_element()
    }

    fn fonts(&self, look: &SiteLook, cx: &mut App) -> AnyElement {
        let letters = |family: SharedString, on: bool| {
            let tone = if on { Role::TextOnAccent } else { Role::TextPrimary };
            text("Aa", TextVariant::Title, Some(tone), self.theme)
                .flex_none()
                .w(pt(token::FACE_ROOM))
                .text_size(pt(token::FACE_LETTERS))
                .font_family(family)
                .into_any_element()
        };
        let own = look.font.is_empty();
        let clear = self.change(cx, |look| look.font.clear());
        let mut tiles = vec![
            Tile::new("restyle-font-own", "Site’s own", "textformat")
                .face()
                .on(own)
                .on_click(move |_, _, cx| clear(cx))
                .into_any_element(),
        ];
        for font in FONTS {
            let on = look.font == font.key;
            let pick = self.change(cx, move |look| font.key.clone_into(&mut look.font));
            tiles.push(
                Tile::new(ElementId::Name(format!("restyle-font-{}", font.key).into()), font.name, "textformat")
                    .art(letters(font.family.into(), on))
                    .face()
                    .on(on)
                    .on_click(move |_, _, cx| pick(cx))
                    .into_any_element(),
            );
        }
        let other = other_font(look).map(str::to_owned);
        let on = other.is_some();
        let family = other.clone().unwrap_or_else(|| "Avenir Next".to_owned());
        let (styling, model, site, now) = (self.styling.clone(), self.model.clone(), self.site(), look.clone());
        tiles.push(
            Tile::new("restyle-font-other", other.unwrap_or_else(|| "All fonts…".to_owned()), "textformat")
                .art(letters(family.into(), on))
                .face()
                .on(on)
                .on_click(move |_, _, cx| {
                    let (styling, model, site, now) = (styling.clone(), model.clone(), site.clone(), now.clone());
                    let items = merlin_macos::system::font_families()
                        .into_iter()
                        .map(|name| MenuItem::action(name.clone(), name.clone()).checked(name == now.font))
                        .collect();
                    show_menu(
                        items,
                        move |chosen, cx| {
                            if let Some(font) = chosen {
                                let look = changed(&now, |look| look.font = font.to_string());
                                wear(&styling, &model, site, look, cx);
                            }
                        },
                        cx,
                    );
                })
                .into_any_element(),
        );
        pairs(tiles).into_any_element()
    }

    fn size(&self, look: &SiteLook, cx: &mut App) -> AnyElement {
        let step = |id: &'static str, label: &'static str, symbol: &'static str, up: bool| {
            let turn = self.change(cx, move |look| look.size = stepped_size(look.size, up));
            IconButton::new(id, label, symbol)
                .disabled(stepped_size(look.size, up) == look.size)
                .on_click(move |_, _, cx| turn(cx))
        };
        let usual = self.change(cx, |look| look.size = 100);
        tile_plate(self.theme)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(pt(space::HAIR + geometry::HAIRLINE))
            .child(step("restyle-smaller", "Smaller text", "textformat.size.smaller", false))
            .child(
                Button::new("restyle-size", format!("{}%", look.size))
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Small)
                    .on_click(move |_, _, cx| usual(cx)),
            )
            .child(step("restyle-bigger", "Bigger text", "textformat.size.larger", true))
            .into_any_element()
    }

    /// "Start over", which can be undone, and "Hold to compare".
    fn foot(&self, look: &SiteLook, cx: &mut App) -> AnyElement {
        let nothing = *look == SiteLook::default() && self.hidden.is_empty();
        let was = SiteAsItWas { site: self.site(), look: look.clone(), hidden: self.hidden.clone() };
        let (model, styling) = (self.model.clone(), self.styling.clone());
        let over =
            Tile::new("restyle-reset", "Start over", "").words().foot(false).disabled(nothing).on_click(move |_, _, cx| {
                let was = was.clone();
                styling.update(cx, |styling, _| styling.wanted = Some((was.site.clone(), SiteLook::default())));
                model.update(cx, |model, cx| {
                    model.restyle(&SiteAsItWas { site: was.site.clone(), look: SiteLook::default(), hidden: Vec::new() }, cx);
                    let said = format!("{} looks as it did", was.site);
                    model.say_with("arrow.counterclockwise", said, Some(("Undo", NoteAct::Restyle(Box::new(was)))), cx);
                });
            });
        let rule = div().h(pt(geometry::HAIRLINE)).bg(color(self.theme.colors.get(Role::BorderDefault)));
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
                    .child(over)
                    .child(self.compare_button(nothing, cx)),
            )
            .into_any_element()
    }

    /// Shows the site as it is for as long as it is held. The keyboard turns
    /// it on and off instead.
    fn compare_button(&self, nothing: bool, cx: &mut App) -> AnyElement {
        let comparing = self.styling.read(cx).comparing;
        let turn = {
            let (styling, model, site) = (self.styling.clone(), self.model.clone(), self.site());
            move |on: bool, cx: &mut App| {
                if styling.read(cx).comparing != on {
                    compare(&styling, &model, on.then(|| site.clone()), cx);
                }
            }
        };
        let keyed = turn.clone();
        let tile = Tile::new("restyle-compare", "Hold to compare", "")
            .words()
            .foot(false)
            .on(comparing)
            .disabled(nothing && !comparing)
            .on_click(move |event, _, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    keyed(!comparing, cx);
                }
            });
        let listen = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, (), window, _| {
                let press = turn.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left && bounds.contains(&event.position) {
                        press(true, cx);
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        turn(false, cx);
                    }
                });
            },
        );
        div()
            .relative()
            .child(tile)
            .when(!nothing || comparing, |cell| cell.child(listen.absolute().inset_0()))
            .into_any_element()
    }
}

/// The colour's own track, from none of it to all of it, and the thumb.
/// Pulled past an end, the bounds are longer that way.
fn paint_amount(pose: SliderPose, end: Rgba, bounds: Bounds<Pixels>, window: &mut Window) {
    let (left, width) = (bounds.left() - pt(pose.give.min(0.0)), f32::from(bounds.size.width) - pose.give.abs());
    let middle = bounds.center().y;
    let track =
        Bounds::new(point(bounds.left(), middle - pt(token::SLIDE_TRACK / 2.0)), size(bounds.size.width, pt(token::SLIDE_TRACK)));
    let from = linear_color_stop(color(Rgba::WHITE.with_alpha(0.18)), 0.0);
    let to = linear_color_stop(color(end), 1.0);
    window.paint_quad(fill(track, linear_gradient(90.0, from, to)).corner_radii(pt(token::SLIDE_TRACK / 2.0)));
    let size_now = 1.0 + motion::THUMB * pose.near - motion::THUMB_HELD * pose.held;
    let (long, tall) = (token::SLIDE_THUMB.0 * size_now, token::SLIDE_THUMB.1 * size_now);
    let at = slider_place(pose.value, width).clamp(long / 2.0, width - long / 2.0) + pose.give;
    let thumb = Bounds::new(point(left + pt(at - long / 2.0), middle - pt(tall / 2.0)), size(pt(long), pt(tall)));
    window.paint_quad(fill(thumb, color(Rgba::WHITE)).corner_radii(pt(tall / 2.0)));
}

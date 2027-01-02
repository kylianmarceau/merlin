//! The address and search field (`omnibox/AddressField.tsx`).
//!
//! In the sidebar ("shell") it is the pill showing just the site. In the
//! toolbar it runs to the end and has no box: at rest it reads as Dia's
//! breadcrumb, the site then the page's title, with the pinned extensions
//! and the page controls ([`crate::page_controls`]) at its end. The pointer
//! brings a tint of the toolbar's own colour, the whole address and the
//! page's actions (bookmark, copy link, split view). A filled bookmark says
//! the page is already saved. With modal browsing, Insert mode rings it in
//! the accent.
//! While it is typed in it opens into a panel ([`crate::suggestions`]), and
//! only its text is drawn, over that panel and where it was.

use std::rc::Rc;
use std::sync::Arc;

use gpui::{AnyElement, App, Entity, Focusable, InteractiveElement, MouseButton, SharedString, Window, div, prelude::*};
use merlin_protocol::{Call, Tab, TabEngine};
use merlin_state::format::{address_parts, is_start_url, left_to_right, page_title};
use merlin_state::prompts::{prompt_chip_label, prompt_icon};
use merlin_state::security::{BadgeTone, security_badge, security_warning};
use merlin_state::store::AnchorName;
use merlin_theme::chrome::{GlassState, address_theme, warning_ink};
use merlin_theme::motion::{curve, duration, marks};
use merlin_theme::tokens::{geometry, radius, space};
use merlin_theme::{Role, Theme};
use merlin_ui::button::{IconButton, IconButtonSize, frame_probe};
use merlin_ui::feedback::loading_bar;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::motion::use_tween;
use merlin_ui::petals::{burst, use_burst};
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, pt, spoken, text};
use merlin_ui::surface::control_plate;
use merlin_ui::tooltip::TooltipSpec;
use merlin_ui::waiting::sheen;

use crate::chrome::FieldGround;
use crate::model::WindowModel;
use crate::suggestions::AddressSheet;

/// Starts editing the address.
pub type OnEdit = Rc<dyn Fn(&mut Window, &mut App)>;

/// Where the field sits and what it may do.
pub struct AddressField {
    /// Keys its hover state; two fields can be on screen.
    pub id: &'static str,
    /// The toolbar's field; the sidebar's pill without it.
    pub toolbar: Option<InToolbar>,
    /// Being typed in: the text field shows.
    pub editing: bool,
    /// The panel it has opened into.
    pub sheet: Option<AddressSheet>,
    /// Reports its frame, for the panel to open from.
    pub anchors: bool,
    /// Starts editing.
    pub on_edit: OnEdit,
}

/// The toolbar's field.
#[derive(Clone, Copy, Debug)]
pub struct InToolbar {
    pub ground: FieldGround,
    pub compact: bool,
    /// What opens from the page controls opens there: the sidebar has no
    /// field of its own out.
    pub anchors: bool,
}

impl InToolbar {
    /// The buttons in it.
    fn button(self) -> IconButtonSize {
        if self.compact { IconButtonSize::Small } else { IconButtonSize::Regular }
    }

    fn height(self) -> f32 {
        if self.compact { geometry::CONTROL_COMPACT } else { geometry::CONTROL_LARGE }
    }

    /// The same all round its last button, inside its edge line.
    fn inset(self) -> f32 {
        (self.height() - self.button().side()) / 2.0 - geometry::HAIRLINE
    }
}

pub fn site_tone(tone: BadgeTone) -> Role {
    match tone {
        BadgeTone::SiteSecure => Role::SiteSecure,
        BadgeTone::SiteInsecure => Role::SiteInsecure,
        BadgeTone::Danger => Role::Danger,
    }
}

impl AddressField {
    pub fn render(
        self,
        model: &Entity<WindowModel>,
        input: &Entity<merlin_ui::field::TextField>,
        theme: &Theme,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let id = self.id;
        let shell = self.toolbar.is_none();
        let key = move |part: &str| gpui::ElementId::Name(format!("{id}-{part}").into());
        let hovered_state = window.use_keyed_state(key("hovered"), cx, |_, _| false);
        let hovered = *hovered_state.read(cx);
        let sheet = self.sheet.filter(|sheet| self.editing && !sheet.leaving);
        let (tab, insert, bookmarks, waiting) = {
            let model_ref = model.read(cx);
            let tab: Option<Arc<Tab>> = model_ref.active_tab().cloned();
            let insert = model_ref.snapshot().is_some_and(|s| s.modal.modal_browsing != Some(false) && s.modal.mode == "Insert");
            // A quiet question waits on its chip until it is asked to show.
            let revealed = model_ref.state().revealed_prompt_id.as_deref();
            let waiting = model_ref
                .snapshot()
                .and_then(|s| s.prompt.as_ref())
                .filter(|p| p.quiet.unwrap_or(false) && Some(p.id.as_str()) != revealed)
                .cloned();
            (tab, insert, crate::prefs::get(cx).show_bookmarks, waiting)
        };
        // Its text takes the panel's colours, even on a site whose toolbar
        // has the opposite light/dark appearance.
        let panel_colours = sheet.is_some().then(|| address_theme(&merlin_ui::style::theme(cx)));
        let theme = panel_colours.as_ref().unwrap_or(theme);
        let url = tab.as_ref().map_or("", |t| t.url.as_str());
        let start = is_start_url(Some(url));
        let page = tab.is_some()
            && !start
            && ["http:", "https:", "file:"].iter().any(|s| url.get(..s.len()).is_some_and(|p| p.eq_ignore_ascii_case(s)));
        let webkit = tab.as_ref().is_some_and(|t| t.engine == Some(TabEngine::Webkit));
        let bookmarked = tab.as_ref().is_some_and(|t| t.bookmarked == Some(true));
        let reduce = theme.reduce_motion;
        let saved = use_burst(key("saved"), bookmarked, tab.as_ref().map(|t| t.id.clone()), reduce, window, cx);
        // What was copied, again in the accent, where the light falls.
        let mut lit = None;

        // The pointer brings the tint and the page's actions together.
        let over = !shell && hovered && !self.editing;
        let reveal = use_tween(key("reveal"), f64::from(u8::from(over)), duration::BASE, curve::ENTER, reduce, window, cx) as f32;
        let fill = if !shell {
            Role::OmniboxActive
        } else if self.editing || hovered {
            Role::FillShellControlActive
        } else {
            Role::FillShellControl
        };
        let ring = if insert && !self.editing {
            Some(Role::ModeInsert)
        } else if self.editing && !shell {
            Some(Role::BorderDefault)
        } else {
            None
        };
        let height = self.toolbar.map_or(geometry::ADDRESS, InToolbar::height);
        let radius = if shell { Radius::Field } else { Radius::Address };

        // While not editing, the site reads first and the rest of the address
        // stays quiet, as Chromium formats it.
        let middle = if self.editing {
            div().flex_1().min_w_0().type_style(TextVariant::Body).child(input.clone()).into_any_element()
        } else if start {
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .child(
                    text(
                        if shell { "Search or type a URL" } else { "Search or enter an address" },
                        TextVariant::Body,
                        Some(Role::TextSecondary),
                        theme,
                    )
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap(),
                )
                .into_any_element()
        } else {
            let parts = tab
                .as_ref()
                .map(|t| address_parts(&t.url, t.display_url.as_deref(), t.display_host.as_deref()))
                .unwrap_or_else(|| address_parts(url, None, None));
            let label = parts.host.clone();
            let title = page_title(tab.as_ref().map(|t| t.title.as_str())).to_owned();
            let crumb_title = (!title.is_empty()
                && title != label
                && Some(title.as_str()) != tab.as_ref().and_then(|t| t.display_url.as_deref()))
            .then_some(title);
            let crumb = !shell && !hovered && crumb_title.is_some();
            let quiet = |content: String, tone: Role| {
                text(content, TextVariant::Body, Some(tone), theme)
                    .flex_shrink(1.0)
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
            };
            let line = |tone: Option<Role>| {
                div()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .overflow_hidden()
                    .child(
                        text(left_to_right(&label), TextVariant::Body, tone, theme)
                            .weight(Weight::Medium)
                            .flex_none()
                            .max_w_full()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap(),
                    )
                    .when(crumb, |row| {
                        let slash = tone.unwrap_or(Role::TextTertiary);
                        row.child(text("  /  ", TextVariant::Body, Some(slash), theme).flex_none().whitespace_nowrap())
                            .child(quiet(crumb_title.clone().unwrap_or_default(), tone.unwrap_or(Role::TextSecondary)))
                    })
                    .when(!shell && !crumb && !parts.rest.is_empty(), |row| {
                        row.child(quiet(left_to_right(&parts.rest), tone.unwrap_or(Role::TextSecondary)))
                    })
            };
            let copied = crate::copied::copied_since(model, self.id, cx).filter(|_| !reduce);
            lit = copied.and_then(|since| sheen(line(Some(Role::TextAccent)), since, window));
            line(None).flex_1().into_any_element()
        };
        let edit = self.on_edit.clone();
        let focus = input.focus_handle(cx);
        let label: SharedString = "Address and search".into();
        let middle = div()
            .id(key("text"))
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .h_full()
            .flex()
            .items_center()
            .cursor(gpui::CursorStyle::IBeam)
            .relative()
            .child(middle)
            .children(lit.map(|lit| div().absolute().left_0().top_0().bottom_0().max_w_full().flex().items_center().child(lit)))
            .when(!self.editing, |m| {
                // At rest it reads to VoiceOver as the field it becomes, with the address.
                m.role(gpui::Role::TextInput)
                    .aria_label(label.clone())
                    .aria_value(SharedString::from(url.to_owned()))
                    .aria_pressable()
            });

        let mut trailing: Vec<AnyElement> = Vec::new();
        if let (false, Some(waiting)) = (self.editing, waiting.as_ref()) {
            let label = prompt_chip_label(waiting.into());
            let (model, id) = (model.clone(), waiting.id.clone());
            trailing.push(
                div()
                    .id(key("request"))
                    .role(gpui::Role::Button)
                    .aria_label(SharedString::from(label))
                    .aria_description("Shows a request this page is waiting on")
                    .min_w(pt(IconSize::Small.points() + 2. * Space::Sm.value()))
                    .max_w(gpui::relative(0.4))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(pt(Space::Xs.value()))
                    .h(pt(geometry::CONTROL - Space::Xs.value()))
                    .px(pt(Space::Sm.value()))
                    .rounded(pt(radius::SM))
                    .bg(merlin_ui::style::color(theme.colors.get(Role::AccentSoft)))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| model.update(cx, |model, cx| model.reveal_prompt(id.clone(), cx)))
                    .child(icon(
                        prompt_icon(waiting.into()),
                        Role::AccentSoftText,
                        IconSize::Small,
                        IconWeight::Regular,
                        theme,
                        window,
                        cx,
                    ))
                    .child(
                        text(label, TextVariant::Caption, Some(Role::AccentSoftText), theme)
                            .weight(Weight::Semibold)
                            .min_w_0()
                            .truncate(),
                    )
                    .into_any_element(),
            );
        }
        if let (false, true, Some(tab)) = (self.editing, page, tab.as_ref()) {
            // In the toolbar each comes in from nothing, closing up behind.
            let (size, round) = self.toolbar.map_or((IconButtonSize::Small, Radius::Control), |t| (t.button(), Radius::Pill));
            let shown = if shell { f32::from(u8::from(hovered)) } else { reveal };
            let slot = move |amount: f32| {
                let slot = div().flex_none().h(pt(size.side())).opacity(amount);
                slot.when(amount < 1.0, |slot| slot.w(pt(size.side() * amount)).overflow_hidden())
            };
            let shows = if bookmarked { 1.0 } else { shown };
            if bookmarks && shows > 0.0 {
                let (inks, accent) = (crate::joy::space_inks(model.read(cx), theme, cx), theme.colors.get(Role::Accent));
                let (model, tab_id) = (model.clone(), tab.id.clone());
                let button = IconButton::new(
                    key("bookmark"),
                    if bookmarked { "Remove bookmark" } else { "Add to Bookmarks bar" },
                    if bookmarked { "bookmark.fill" } else { "bookmark" },
                )
                .size(size)
                .radius(round)
                .keys(["⌘", "D"])
                .dips(marks::bookmark::HELD)
                .when(bookmarked, |b| b.tone(Role::TextAccent))
                // Nothing until it pops in, out of the ring.
                .map(|b| if saved.size > 0.0 { b.grow(saved.size - 1.0) } else { b.art(div()) })
                .on_click(move |_, _, cx| {
                    model.update(cx, |model, cx| {
                        model.bookmark_tab(tab_id.clone(), cx);
                    });
                });
                let burst = saved.since.map(|since| burst(since, inks, accent));
                trailing.push(slot(shows).relative().child(button).children(burst).into_any_element());
            }
            let (sheets, copying) =
                crate::copied::copy_sheets(model, self.id, (size.icon(), Role::IconPrimary), theme, window, cx);
            let shows = if copying { 1.0 } else { shown };
            if shows > 0.0 {
                let (model, from, url) = (model.clone(), self.id, tab.url.clone());
                let button = IconButton::new(key("copy"), "Copy link", "doc.on.doc")
                    .art(sheets)
                    .size(size)
                    .radius(round)
                    .keys(["⇧", "⌘", "C"])
                    .on_click(move |_, _, cx| model.update(cx, |model, cx| model.copy_link(url.clone(), Some(from), cx)));
                trailing.push(slot(shows).child(button).into_any_element());
            }
            if !shell && shown > 0.0 {
                let split = tab.split.is_some();
                let model = model.clone();
                let button = IconButton::new(
                    key("split"),
                    if split { "Separate split view" } else { "Open split view" },
                    if split { "rectangle" } else { "rectangle.split.2x1" },
                )
                .size(size)
                .radius(round)
                .on_click(move |_, _, cx| {
                    model.update(cx, |model, cx| {
                        model.command(if split { "unsplit" } else { "vsplit" }, cx);
                    });
                });
                trailing.push(slot(shown).child(button).into_any_element());
            }
        }
        if shell && !self.editing && !start && webkit {
            let menu = model.clone();
            trailing.push(
                IconButton::new(key("engine"), "Shown in WebKit. Show site controls and engine options", "safari")
                    .size(IconButtonSize::Small)
                    .tone(Role::SiteSecure)
                    .when(self.anchors, |button| button.on_frame(crate::footer::anchor(model, AnchorName::Site)))
                    .on_click(move |_, _, cx| menu.update(cx, crate::webkit::engine_menu))
                    .into_any_element(),
            );
        }
        if shell && !self.editing && !start && !webkit {
            let badge = security_badge(tab.as_ref().and_then(|t| t.security));
            let site = model.clone();
            let hidden = tab.as_ref().and_then(|tab| tab.hidden).unwrap_or(0);
            let mut label = format!("{}. Show site controls", badge.label);
            if hidden > 0 {
                label = format!("{label}. {hidden} hidden by you");
            }
            let button = IconButton::new(key("site"), label, badge.icon)
                .nod(crate::prompt::nod(key("site-nod"), model, window, cx))
                .size(IconButtonSize::Small)
                .tone(site_tone(badge.tone))
                .tip(Some(TooltipSpec::new(format!("{} · Site settings", badge.label))))
                .when(self.anchors, |button| button.on_frame(crate::footer::anchor(model, AnchorName::Site)))
                .on_click(move |_, _, cx| {
                    site.update(cx, |model, cx| {
                        model.run(Call::SiteInfo {}, cx);
                    });
                });
            // What is missing from the page by the person's own hand.
            let count = (hidden > 0).then(|| {
                div().absolute().top(pt(-space::XS)).right(pt(-space::XS)).child(merlin_ui::feedback::badge(
                    hidden.to_string(),
                    merlin_ui::feedback::BadgeTone::Accent,
                    theme,
                ))
            });
            trailing.push(div().relative().flex_none().child(button).children(count).into_any_element());
        }

        // A secure page goes without saying. What isn't is said first.
        // It makes way as the field opens, and the address goes with it to
        // where the rows are.
        let (length, along) = if self.editing { (duration::ADDRESS_OPEN, curve::ENTER) } else { (duration::FAST, curve::EXIT) };
        let there = use_tween(key("warning-there"), f64::from(u8::from(!self.editing)), length, along, reduce, window, cx) as f32;
        let warning = tab.as_ref().and_then(|t| t.security).filter(|_| !shell && !start && there > 0.0);
        let warning = warning.and_then(|security| Some((security_badge(Some(security)), security_warning(security, url)?)));
        let room = window.use_keyed_state(key("warning-room"), cx, |_, _| 0.0_f32);
        let warning = warning.map(|(badge, words)| {
            let tone = site_tone(badge.tone);
            // The toolbar may be light in a dark window, and the other way.
            let read = self.toolbar.map(|place| warning_ink(theme.colors.get(tone), place.ground.bar));
            let theme = &read.map_or_else(|| theme.clone(), |ink| theme.with_roles(&[(tone, ink)]));
            let words = text(words, TextVariant::Body, Some(tone), theme).weight(Weight::Medium).whitespace_nowrap();
            let measured = room.clone();
            let whole = div()
                .flex_none()
                .relative()
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(space::XS + geometry::HAIRLINE))
                .pr(pt(space::SM))
                .child(icon(badge.icon, tone, IconSize::Small, IconWeight::Medium, theme, window, cx))
                .child(spoken(words, key("warning"), badge.label))
                .child(
                    gpui::canvas(
                        move |bounds, _, cx| measured.update(cx, |room, _| *room = f32::from(bounds.size.width)),
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                );
            div()
                .flex_none()
                .flex()
                .when(there < 1.0, |d| d.w(pt(*room.read(cx) * there)).overflow_hidden().opacity(there))
                .child(whole)
        });
        // They stay as the panel opens over them, and are there once it has gone.
        let ending = self.toolbar.map(|place| {
            let page = model.read(cx).state().anchors.get(&AnchorName::Page).map_or(0.0, |page| page.width as f32);
            // The toggle, three for the page, the field's own four, and the address.
            let taken = 8.0 * (geometry::CONTROL + space::HAIR) + 2.0 * space::SM + crate::pinned::ADDRESS_ROOM;
            let look = (place.button(), Radius::Pill);
            let pins = crate::pinned::pinned_extensions(model, look, page - taken, 0.0, window, cx);
            div()
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .opacity(AddressSheet::uncovered(self.sheet.as_ref()))
                .children(pins)
                .child(crate::page_controls::button(model, look, place.anchors, window, cx))
        });
        let (ending, under) = if sheet.is_some() { (None, ending) } else { (ending, None) };

        let watch = hovered_state.clone();
        let probe = self.anchors.then(|| frame_probe(Rc::new(crate::footer::anchor(model, AnchorName::Address))));
        let bar = (!start && sheet.is_none()).then(|| {
            loading_bar(
                key(&format!("loading-{}", tab.as_ref().map_or("", |t| t.id.as_str()))),
                tab.as_ref().is_some_and(|t| t.loading),
                radius,
                window,
                cx,
            )
            .into_any_element()
        });
        // The panel has an icon of its own before the text, which moves up
        // to where this one was.
        let glass = IconSize::Small.points() + Space::Xs.value();
        let given_up = sheet.filter(|sheet| start && sheet.place.covers_buttons()).map(|sheet| glass * (1.0 - sheet.shown));
        let search = (start && given_up.is_none()).then(|| {
            icon("magnifyingglass", Role::IconSecondary, IconSize::Small, IconWeight::Regular, theme, window, cx)
                .into_any_element()
        });
        let field = div()
            .id(self.id)
            .relative()
            .flex_1()
            .min_w_0()
            .when(shell, |f| f.w_full())
            .flex()
            .flex_row()
            .items_center()
            .when(shell || self.editing, |f| f.gap(pt(Space::Xs.value())))
            .h(pt(height))
            .pl(pt(Space::Md.value() + given_up.unwrap_or_default()))
            .pr(pt(match self.toolbar {
                _ if self.editing => Space::Md.value(),
                Some(place) => place.inset(),
                None => Space::Xs.value(),
            }))
            .when(self.editing, |f| {
                f.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    window.focus(&focus, cx);
                })
            })
            .when(sheet.is_none(), |f| {
                f.radius(radius)
                    .border(pt(geometry::HAIRLINE))
                    .border_color(merlin_ui::style::color(theme.colors.get(ring.unwrap_or(Role::FillTransparent))))
                    .when(if shell { !theme.glass.on } else { self.editing }, |f| f.fill(fill, theme))
            })
            .children(self.toolbar.filter(|_| reveal > 0.0 && !self.editing).map(|place| {
                // Out to the edge line, which is clear.
                let edge = pt(-geometry::HAIRLINE);
                place.ground.tint(reveal, radius).absolute().top(edge).left(edge).right(edge).bottom(edge)
            }))
            .on_hover(move |over, _, cx| {
                watch.update(cx, |hovered, cx| {
                    *hovered = *over;
                    cx.notify();
                })
            })
            // Only the sidebar's field is glass.
            .children((theme.glass.on && shell && sheet.is_none()).then(|| {
                let state = if self.editing || hovered { GlassState::Lit } else { GlassState::Rest };
                control_plate(radius::FIELD, state, None, theme)
            }))
            .children(bar)
            .children(search.map(|search| div().when(!shell && !self.editing, |s| s.mr(pt(space::SM))).child(search)))
            .children(warning)
            .child(middle)
            .children(trailing)
            .children(ending);
        // Include the insets and search glyph. Child controls stop the
        // press there so copying or opening site controls never edits.
        let field = if self.editing { field } else { merlin_ui::gesture::press_or_move(field, self.id, edit, window, cx) };
        if let Some(sheet) = sheet {
            // Leave the probe in the field's original slot, including its
            // border inset. Only the live editor extends across the panel,
            // which it is painted over without replacing its input.
            let editor = field.absolute().left_0().top_0().w(pt(sheet.place.editor_width())).h_full().occlude();
            return div()
                .relative()
                .flex_1()
                .min_w_0()
                .when(shell, |f| f.w_full())
                .h(pt(height))
                .border(pt(geometry::HAIRLINE))
                .border_color(merlin_ui::style::color(theme.colors.get(Role::FillTransparent)))
                .children(probe)
                .children(under.map(|under| {
                    let inset = self.toolbar.map_or(0.0, InToolbar::inset);
                    div().absolute().top_0().bottom_0().right(pt(inset)).flex().items_center().child(under)
                }))
                .child(gpui::deferred(merlin_ui::style::ThemeScope::new(theme.clone(), editor)))
                .into_any_element();
        }
        field.children(probe).into_any_element()
    }
}

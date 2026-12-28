//! The address and search field (`omnibox/AddressField.tsx`).
//!
//! In the sidebar ("shell") it is the pill showing just the site; in the
//! toolbar, at rest it reads as Dia's breadcrumb, the site then the page's
//! title, and with the pointer on it the whole address and the page's
//! actions (bookmark, copy link) show. A filled bookmark says the page is
//! already saved. With modal browsing, Insert mode rings it in the accent.
//! While it is typed in it opens into a panel ([`crate::suggestions`]), and
//! only its text is drawn, over that panel and where it was.

use std::rc::Rc;
use std::sync::Arc;

use gpui::{AnyElement, App, Entity, Focusable, InteractiveElement, MouseButton, SharedString, Window, div, prelude::*};
use merlin_protocol::{Call, Tab, TabEngine};
use merlin_state::format::{address_parts, is_start_url, left_to_right, page_title};
use merlin_state::prompts::{prompt_chip_label, prompt_icon};
use merlin_state::security::{BadgeTone, security_badge};
use merlin_state::store::AnchorName;
use merlin_theme::chrome::{GlassState, address_theme};
use merlin_theme::tokens::{geometry, radius, space};
use merlin_theme::{Role, Theme};
use merlin_ui::button::{IconButton, IconButtonSize, frame_probe};
use merlin_ui::feedback::loading_bar;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::motion::use_pop;
use merlin_ui::style::{Space, TextVariant, Tokens, Weight, pt, text};
use merlin_ui::surface::control_plate;
use merlin_ui::tooltip::TooltipSpec;

use crate::model::WindowModel;
use crate::suggestions::AddressSheet;

/// Starts editing the address.
pub type OnEdit = Rc<dyn Fn(&mut Window, &mut App)>;

/// Where the field sits and what it may do.
pub struct AddressField {
    /// Keys its hover state; two fields can be on screen.
    pub id: &'static str,
    /// The sidebar's pill, rather than the toolbar's field.
    pub shell: bool,
    pub compact: bool,
    /// Being typed in: the text field shows.
    pub editing: bool,
    /// The panel it has opened into.
    pub sheet: Option<AddressSheet>,
    /// Reports its frame, for the panel to open from.
    pub anchors: bool,
    /// Starts editing.
    pub on_edit: OnEdit,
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
        let saved = use_pop(key("saved"), bookmarked, tab.as_ref().map(|t| t.id.clone()), reduce, window, cx);

        let fill = if self.shell {
            if self.editing || hovered { Role::FillShellControlActive } else { Role::FillShellControl }
        } else if self.editing {
            Role::OmniboxActive
        } else if hovered {
            Role::OmniboxHover
        } else {
            Role::OmniboxIdle
        };
        let ring = if insert && !self.editing {
            Some(Role::ModeInsert)
        } else if self.editing && !self.shell {
            Some(Role::BorderDefault)
        } else {
            None
        };
        let height = if self.shell {
            geometry::ADDRESS
        } else if self.compact {
            geometry::CONTROL_COMPACT
        } else {
            geometry::CONTROL_LARGE
        };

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
                        if self.shell { "Search or type a URL" } else { "Search or enter an address" },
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
            let crumb = !self.shell && !hovered && crumb_title.is_some();
            let quiet = |content: String, tone: Role| {
                text(content, TextVariant::Body, Some(tone), theme)
                    .flex_shrink(1.0)
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
            };
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_row()
                .items_center()
                .overflow_hidden()
                .child(
                    text(left_to_right(&label), TextVariant::Body, None, theme)
                        .weight(Weight::Medium)
                        .flex_none()
                        .max_w_full()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap(),
                )
                .when(crumb, |row| {
                    row.child(text("  /  ", TextVariant::Body, Some(Role::TextTertiary), theme).flex_none().whitespace_nowrap())
                        .child(quiet(crumb_title.clone().unwrap_or_default(), Role::TextSecondary))
                })
                .when(!self.shell && !crumb && !parts.rest.is_empty(), |row| {
                    row.child(quiet(left_to_right(&parts.rest), Role::TextSecondary))
                })
                .into_any_element()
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
            .child(middle)
            .when(!self.editing, |m| {
                // At rest it reads to VoiceOver as the field it becomes, with the address.
                m.role(gpui::Role::TextInput)
                    .aria_label(label.clone())
                    .aria_value(SharedString::from(url.to_owned()))
                    .aria_pressable()
            });

        let mut trailing: Vec<AnyElement> = Vec::new();
        if webkit && !self.editing && !self.shell {
            trailing.push(
                text("WebKit", TextVariant::Caption, Some(Role::TextTertiary), theme)
                    .whitespace_nowrap()
                    .flex_none()
                    .into_any_element(),
            );
        }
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
            if bookmarks && (hovered || bookmarked) {
                let (model, tab_id) = (model.clone(), tab.id.clone());
                let button = IconButton::new(
                    key("bookmark"),
                    if bookmarked { "Remove bookmark" } else { "Add to Bookmarks bar" },
                    if bookmarked { "bookmark.fill" } else { "bookmark" },
                )
                .size(IconButtonSize::Small)
                .keys(["⌘", "D"])
                .when(bookmarked, |b| b.tone(Role::TextAccent))
                .on_click(move |_, _, cx| {
                    model.update(cx, |model, cx| {
                        model.bookmark_tab(tab_id.clone(), cx);
                    });
                });
                trailing.push(div().when(saved != 1.0, |d| d.scale(saved as f32)).child(button).into_any_element());
            }
            let copied = crate::copied::copy_tick(model, self.id, reduce, window, cx);
            if hovered || copied.is_some() {
                let (model, from, url) = (model.clone(), self.id, tab.url.clone());
                trailing.push(
                    IconButton::new(key("copy"), "Copy link", "link")
                        .becoming(copied)
                        .size(IconButtonSize::Small)
                        .keys(["⇧", "⌘", "C"])
                        .on_click(move |_, _, cx| model.update(cx, |model, cx| model.copy_link(url.clone(), Some(from), cx)))
                        .into_any_element(),
                );
            }
        }
        if !self.editing && !start && webkit {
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
        if !self.editing && !start && !webkit {
            let badge = security_badge(tab.as_ref().and_then(|t| t.security));
            let site = model.clone();
            let hidden = tab.as_ref().and_then(|tab| tab.hidden).unwrap_or(0);
            let mut label = format!("{}. Show site controls", badge.label);
            if hidden > 0 {
                label = format!("{label}. {hidden} hidden by you");
            }
            let button = IconButton::new(key("site"), label, badge.icon)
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

        let watch = hovered_state.clone();
        let probe = self.anchors.then(|| frame_probe(Rc::new(crate::footer::anchor(model, AnchorName::Address))));
        let bar = (!start && sheet.is_none()).then(|| {
            loading_bar(
                key(&format!("loading-{}", tab.as_ref().map_or("", |t| t.id.as_str()))),
                tab.as_ref().is_some_and(|t| t.loading),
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
            .when(self.shell, |f| f.w_full())
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(Space::Xs.value()))
            .h(pt(height))
            .pl(pt(Space::Md.value() + given_up.unwrap_or_default()))
            .pr(pt(if self.editing { Space::Md.value() } else { Space::Xs.value() }))
            .when(self.editing, |f| {
                f.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    window.focus(&focus, cx);
                })
            })
            .when(sheet.is_none(), |f| {
                f.rounded(pt(radius::FIELD))
                    .border(pt(geometry::HAIRLINE))
                    .border_color(merlin_ui::style::color(theme.colors.get(ring.unwrap_or(Role::FillTransparent))))
                    .when(!(theme.glass.on && self.shell), |f| f.bg(merlin_ui::style::color(theme.colors.get(fill))))
            })
            .on_hover(move |over, _, cx| {
                watch.update(cx, |hovered, cx| {
                    *hovered = *over;
                    cx.notify();
                })
            })
            // Only the sidebar's field is glass. The toolbar's is painted, as
            // its buttons are, in colours that follow the site's own.
            .children((theme.glass.on && self.shell && sheet.is_none()).then(|| {
                let state = if self.editing || hovered { GlassState::Lit } else { GlassState::Rest };
                control_plate(radius::FIELD, state, None, theme)
            }))
            .children(bar)
            .children(search)
            .child(middle)
            .children(trailing);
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
                .when(self.shell, |f| f.w_full())
                .h(pt(height))
                .border(pt(geometry::HAIRLINE))
                .border_color(merlin_ui::style::color(theme.colors.get(Role::FillTransparent)))
                .children(probe)
                .child(gpui::deferred(merlin_ui::style::ThemeScope::new(theme.clone(), editor)))
                .into_any_element();
        }
        field.children(probe).into_any_element()
    }
}

//! The card beside a tab the pointer rests on (`tabs/HoverCard.tsx`,
//! `tabs/tabHover.ts`), as in Dia and Ardia: its whole title, its address,
//! and what can be done to it in one press. Beside a sidebar row it opens
//! to the right; under a pinned tile, below. It stays while the pointer is
//! on it, and fades in as it arrives. There is one for all the tabs: going
//! from one to the next it slides along and changes what it says.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, Context, Div, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, Pixels,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, canvas, div, prelude::FluentBuilder,
};
use merlin_protocol::{Snapshot, Tab};
use merlin_state::format::tab_title;
use merlin_state::geometry::Rect;
use merlin_state::hover::{HoverGate, HoverTiming};
use merlin_state::pinned::away_from_home;
use merlin_state::store::{CardSide, HoverCard};
use merlin_theme::chrome::{GlassRole, panel_theme};
use merlin_theme::motion::{duration, passing};
use merlin_theme::tokens::geometry;
use merlin_theme::{Role, Theme};
use merlin_ui::button::{ButtonVariant, IconButton, IconButtonSize};
use merlin_ui::glide::{Words, natural_height, use_glide};
use merlin_ui::motion::use_eased;
use merlin_ui::popover::Frame;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, pt, spoken, text, theme};
use merlin_ui::surface::{Elevation, Panel};

use crate::model::WindowModel;

/// What one of a card's buttons does to the window.
type CardAction = Box<dyn Fn(&mut WindowModel, &mut Context<WindowModel>)>;

/// The gate a window's hover cards pass through, keyed by tab.
pub type CardGate = HoverGate<String, (Rect, CardSide)>;

/// Cards wait half a second under a still pointer, open at once for a
/// while after one closes, and linger a moment after the pointer leaves.
pub fn card_gate() -> CardGate {
    HoverGate::new(HoverTiming {
        open: duration::HOVER_CARD.as_millis() as u64,
        warm: duration::HOVER_WARM.as_millis() as u64,
        close: duration::HOVER_CARD_CLOSE.as_millis() as u64,
    })
}

fn now() -> u64 {
    crate::recovery::now_ms()
}

impl WindowModel {
    /// Shows what the gate shows, and wakes it at its next deadline.
    fn follow_cards(&mut self, cx: &mut Context<Self>) {
        let shown =
            self.cards.shown().map(|(tab_id, (anchor, side))| HoverCard { tab_id: tab_id.clone(), anchor: *anchor, side: *side });
        if self.state().hover_card != shown {
            self.update_state(cx, |state| state.hover_card = shown);
        }
        self.card_timer = self.cards.deadline().map(|deadline| {
            let wait = Duration::from_millis(deadline.saturating_sub(now()));
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |this, cx| {
                    this.cards.tick(now());
                    this.follow_cards(cx);
                });
            })
        });
    }

    /// The pointer arrived on a tab, which is at `anchor`.
    pub fn hover_tab(&mut self, tab_id: String, anchor: Option<Rect>, side: CardSide, cx: &mut Context<Self>) {
        self.cards.enter(tab_id.clone());
        if let Some(anchor) = anchor {
            self.cards.place(tab_id, (anchor, side), now());
        }
        self.follow_cards(cx);
    }

    /// The pointer left a tab.
    pub fn leave_tab(&mut self, tab_id: &str, cx: &mut Context<Self>) {
        self.cards.leave(&tab_id.to_owned(), now());
        self.follow_cards(cx);
    }

    /// The pointer is on the card itself, or left it.
    pub fn hold_hover_card(&mut self, on: bool, cx: &mut Context<Self>) {
        if on {
            self.cards.hold();
        } else {
            self.cards.release(now());
        }
        self.follow_cards(cx);
    }

    /// A press, a menu or a drag puts the card away at once.
    pub fn close_hover_card(&mut self, cx: &mut Context<Self>) {
        self.cards.dismiss(now());
        self.follow_cards(cx);
    }

    /// The store puts a card away when its tab closes or a key is
    /// pressed; the gate lets it go too, so it doesn't come back.
    pub(crate) fn drop_lost_card(&mut self, cx: &mut Context<Self>) {
        if self.state().hover_card.is_none() && self.cards.shown().is_some() {
            self.cards.dismiss(now());
            self.follow_cards(cx);
        }
    }
}

/// Wraps a tab (a row or tile) so resting the pointer on it brings up its
/// card on `side`.
/// `reach` stretches the card's anchor up and down past the tab, so a card
/// below a tab across the top keeps its place under the strip. The caller
/// places the wrapper the tab sits in.
pub fn with_hover_card(
    element: AnyElement,
    model: &Entity<WindowModel>,
    tab_id: &str,
    side: CardSide,
    reach: f32,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let id = ElementId::from(SharedString::from(format!("card-{tab_id}")));
    let bounds = window.use_keyed_state((id.clone(), "bounds"), cx, |_, _| Rc::new(Cell::new(None::<Bounds<Pixels>>)));
    let bounds = bounds.read(cx).clone();
    let record = bounds.clone();
    let scrolling = model.clone();
    let (model, tab_id) = (model.clone(), tab_id.to_owned());
    div()
        .id(id)
        .relative()
        .child(element)
        .child(canvas(move |b, _, _| record.set(Some(b)), |_, (), _, _| {}).absolute().inset_0())
        // The card is in window coordinates. Never leave it floating over
        // another tab when its owner scrolls away.
        .on_scroll(move |_, _, cx| scrolling.update(cx, |model, cx| model.close_hover_card(cx)))
        .on_hover(move |over, _, cx| {
            let anchor = bounds.get().map(|b| Rect {
                x: f64::from(f32::from(b.origin.x)),
                y: f64::from(f32::from(b.origin.y) - reach),
                width: f64::from(f32::from(b.size.width)),
                height: f64::from(f32::from(b.size.height) + reach * 2.0),
            });
            let tab_id = tab_id.clone();
            model.update(cx, |model, cx| {
                if *over {
                    model.hover_tab(tab_id, anchor, side, cx);
                } else {
                    model.leave_tab(&tab_id, cx);
                }
            });
        })
}

/// The card over the window, if one shows.
pub fn hover_card_overlay(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let theme = panel_theme(&theme(cx));
    let state = model.read(cx);
    // A panel or the naming dialog open over the window hides the card.
    let card = state.state().hover_card.clone().filter(|_| state.state().panel.is_none() && state.state().group_dialog.is_none());
    let snapshot = state.snapshot().cloned();
    let homes = state.state().pinned_homes.clone();
    let shown = use_eased("hover-card", card.is_some(), theme.reduce_motion, window, cx);
    let (card, snapshot) = (card?, snapshot?);
    let tab = snapshot.tabs.iter().find(|t| t.id == card.tab_id)?.clone();
    let home = if tab.pinned { homes.get(&tab.id).cloned() } else { None };
    let away = away_from_home(&tab, home.as_ref());
    let title = tab_title(&tab, "New Tab");
    let address = tab.display_url.clone().unwrap_or_else(|| tab.url.clone());
    let page = is_page(&tab);
    let says = Said {
        tab: tab.id.clone(),
        title,
        address: (page && !address.is_empty()).then_some(address),
        home: home
            .filter(|_| away)
            .map(|home| format!("Pinned on {}", if home.title.is_empty() { home.url } else { home.title })),
        asleep: tab.discarded == Some(true),
    };
    // Measured, with a wrapped title and any extra lines, to place it. Its
    // actions stay within reach at the bottom of the sidebar.
    let margin = Space::Sm.value();
    let view = window.viewport_size().map(f32::from);
    let width = geometry::HOVER_CARD.min(view.width - 2.0 * margin);
    let room = width - 2.0 * (PAD.0 + geometry::HAIRLINE);
    let (above, below) = (PAD.1 + geometry::HAIRLINE, PAD.2 + geometry::HAIRLINE);
    let words = natural_height(said(&says, false, &theme).w(pt(room)), room, window, cx);
    let row = natural_height(div().w(pt(room)).child(actions(model, &snapshot, &tab, away, None)), room, window, cx);
    let height = (above + words + Space::Hair.value() + row + below).ceil();
    let anchor = card.anchor;
    // Beside a folded sidebar's names, which come out before the card does.
    let names = if snapshot.modal.sidebar_hidden == Some(true) && crate::rail::folds(model.read(cx), cx) {
        crate::resize_edge::visible_width(view.width, crate::prefs::sidebar_width(cx)) - geometry::SIDEBAR_LIST_INSET
    } else {
        0.0
    };
    let (left, top) = match card.side {
        CardSide::Right => (((anchor.x + anchor.width) as f32).max(names) + margin, anchor.y as f32 - Space::Xs.value()),
        CardSide::Below => (anchor.x as f32, (anchor.y + anchor.height) as f32 + Space::Xs.value()),
    };
    let inside = |at: f32, size: f32, room: f32| at.min(room - size - margin).max(margin);
    let place = Frame::new(inside(left, width, view.width), inside(top, height, view.height), width, height);
    // One card for all tabs: while it shows it goes along to the next one.
    let slides = shown > passing::tip::SLIDES_FROM && !theme.reduce_motion;
    let seen = use_glide("hover-card-glide", &says, place, &passing::card::passage(), slides, window, cx);
    let line = |said: Div, words: Words| words.place(said.w(pt(room)), (PAD.0, PAD.1));
    let (sheets, _) =
        crate::copied::copy_sheets(model, COPY, (IconButtonSize::Card.icon(), Role::IconPrimary), &theme, window, cx);
    let hold = model.clone();
    let body = Panel::new()
        .glass(GlassRole::Popover)
        .fill(Role::SurfacePopoverSolid)
        .radius(Radius::Card)
        .elevation(Elevation::Menu)
        .size_full()
        .overflow_hidden()
        .children(seen.was.map(|(was, words)| line(said(&was, false, &theme), words)))
        .child(line(said(&says, true, &theme), seen.words))
        .child(div().absolute().left(pt(PAD.0)).bottom(pt(PAD.2)).w(pt(room)).child(actions(
            model,
            &snapshot,
            &tab,
            away,
            Some(sheets),
        )));
    Some(
        gpui::anchored()
            .position(gpui::point(pt(seen.frame.x), pt(seen.frame.y)))
            .snap_to_window()
            .child(
                div()
                    .id("hover-card")
                    .w(pt(seen.frame.width))
                    .h(pt(seen.frame.height))
                    .opacity(shown as f32)
                    .occlude()
                    .on_hover(move |over, _, cx| hold.update(cx, |model, cx| model.hold_hover_card(*over, cx)))
                    .child(body),
            )
            .into_any_element(),
    )
}

/// The room around a card's content: to the sides, above and below.
const PAD: (f32, f32, f32) =
    (Space::Md.value(), Space::Sm.value() + Space::Hair.value(), Space::Xs.value() + Space::Hair.value());

/// What a card says about its tab.
#[derive(Clone, Debug, PartialEq)]
struct Said {
    tab: String,
    title: String,
    address: Option<String>,
    home: Option<String>,
    asleep: bool,
}

/// Those words, `read` aloud unless they are on their way out.
fn said(words: &Said, read: bool, theme: &Theme) -> Div {
    // Glass can be as dark or light as the quietest tone.
    let quiet = if theme.glass.on { Role::TextSecondary } else { Role::TextTertiary };
    let line = |line: Div, id: &'static str, words: &str| {
        if read { spoken(line, id, words.to_owned()).into_any_element() } else { line.into_any_element() }
    };
    let caption = |words: &str, tone: Role| text(words.to_owned(), TextVariant::Caption, Some(tone), theme);
    let title = text(words.title.clone(), TextVariant::BodyStrong, None, theme).line_clamp(2).overflow_hidden();
    let asleep = "Asleep to save memory; it reloads when you open it";
    div()
        .flex()
        .flex_col()
        .gap(pt(Space::Hair.value()))
        .child(line(title, "card-title", &words.title))
        .children(words.address.as_ref().map(|at| line(caption(at, Role::TextSecondary).truncate(), "card-address", at)))
        .children(words.home.as_ref().map(|home| line(caption(home, quiet).truncate(), "card-home", home)))
        .when(words.asleep, |card| card.child(line(caption(asleep, quiet), "card-asleep", asleep)))
}

/// The card's Copy link, among the buttons that copy.
const COPY: &str = "card";

/// What can be done to the tab in one press. `sheets` is how Copy link's stand
/// on a card that shows.
fn actions(model: &Entity<WindowModel>, snapshot: &Snapshot, tab: &Tab, away: bool, sheets: Option<AnyElement>) -> Div {
    let page = is_page(tab);
    let act = |model: &Entity<WindowModel>, run: CardAction| {
        let model = model.clone();
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            model.update(cx, |model, cx| {
                model.close_hover_card(cx);
                run(model, cx);
            });
        }
    };
    let button = |id: &str, label: &str, symbol: &str| {
        IconButton::new(SharedString::from(format!("card-{id}")), label.to_owned(), symbol.to_owned())
            .size(IconButtonSize::Card)
            .glass(true)
            .variant(ButtonVariant::Plate)
    };
    let id = tab.id.clone();
    let mut actions =
        div().flex().flex_row().flex_wrap().items_center().gap_t(Space::Xs).mt(pt(Space::Xs.value())).ml(pt(-Space::Xs.value()));
    if away {
        let id = id.clone();
        actions = actions.child(button("home", "Back to pinned page", "arrow.uturn.backward").on_click(act(
            model,
            Box::new(move |m, cx| {
                m.return_to_pinned_page(id.clone(), cx);
            }),
        )));
    }
    {
        let (id, pinned) = (id.clone(), tab.pinned);
        actions = actions.child(
            button("pin", if pinned { "Unpin tab" } else { "Pin tab" }, if pinned { "pin.slash" } else { "pin" }).on_click(act(
                model,
                Box::new(move |m, cx| {
                    m.pin_tab(id.clone(), !pinned, cx);
                }),
            )),
        );
    }
    if page {
        let (id, marked) = (id.clone(), tab.bookmarked == Some(true));
        actions = actions.child(
            button(
                "bookmark",
                if marked { "Remove bookmark" } else { "Add to Bookmarks bar" },
                if marked { "bookmark.fill" } else { "bookmark" },
            )
            .on_click(act(
                model,
                Box::new(move |m, cx| {
                    m.bookmark_tab(id.clone(), cx);
                }),
            )),
        );
    }
    if snapshot.active_tab_id.as_deref() != Some(tab.id.as_str()) && tab.split.is_none() {
        let id = id.clone();
        actions = actions.child(button("split", "Open in split view", "rectangle.split.2x1").on_click(act(
            model,
            Box::new(move |m, cx| {
                m.split_tab(id.clone(), cx);
            }),
        )));
    }
    let muted = tab.muted == Some(true);
    if tab.audible || muted {
        let id = id.clone();
        actions = actions.child(
            button(
                "mute",
                if muted { "Unmute tab" } else { "Mute tab" },
                if muted { "speaker.slash.fill" } else { "speaker.wave.2.fill" },
            )
            .on_click(act(
                model,
                Box::new(move |m, cx| {
                    m.mute_tab(id.clone(), !muted, cx);
                }),
            )),
        );
    }
    if page {
        // The card stays, to say that it did.
        let (model, url) = (model.clone(), tab.url.clone());
        let mut copy = button("copy", "Copy link", "doc.on.doc")
            .on_click(move |_, _, cx| model.update(cx, |model, cx| model.copy_link(url.clone(), Some(COPY), cx)));
        if let Some(sheets) = sheets {
            copy = copy.art(sheets);
        }
        actions = actions.child(copy);
    }
    actions
}

/// A page of the web, with an address worth showing.
fn is_page(tab: &Tab) -> bool {
    !tab.url.is_empty() && !["about:", "chrome:", "merlin:"].iter().any(|own| tab.url.starts_with(own))
}

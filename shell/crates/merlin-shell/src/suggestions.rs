//! The panel the address field opens into while it is typed in, with
//! Chromium's suggestions in it (`omnibox/Suggestions.tsx`,
//! `useAddressDropdown.ts`).

use std::rc::Rc;

use gpui::{AnyElement, App, Entity, ScrollHandle, Window, prelude::*};
use merlin_protocol::{Suggestion, SuggestionKind};
use merlin_state::format::display_host;
use merlin_state::omnibox::{SearchOwner, current_suggestions, leads_to, open_page_action, open_page_mark, row_highlighted};
use merlin_state::store::{AnchorName, Panel};
use merlin_theme::chrome::address_theme;
use merlin_theme::motion::{curve, duration};
use merlin_theme::tokens::{address_panel as token, geometry};
use merlin_theme::{Rgba, Role};
use merlin_ui::address_panel::{AddressPanel, AddressRow, PanelPlace, RowShape};
use merlin_ui::dismiss::CloseReason;
use merlin_ui::highlight::{Highlight, use_highlight};
use merlin_ui::icon::{IconWeight, icon_ink};
use merlin_ui::leaving::use_held;
use merlin_ui::motion::{use_deadline, use_tween};
use merlin_ui::popover::Frame;
use merlin_ui::results::{Results, Stand, use_results};
use merlin_ui::rows::selection_scroll;
use merlin_ui::style::theme;

use crate::model::WindowModel;
use crate::sidebar_bookmarks::page_icon_slot;

/// The panel this frame: where it is, and how much of the way open.
#[derive(Clone, Copy, Debug)]
pub struct AddressSheet {
    pub place: PanelPlace,
    pub shown: f32,
    /// Editing has ended, and it is on its way back into the field.
    pub leaving: bool,
}

impl AddressSheet {
    /// How much of the toolbar's buttons it opens over is still seen.
    pub fn uncovered(sheet: Option<&Self>) -> f32 {
        sheet.filter(|sheet| sheet.place.covers_buttons()).map_or(1.0, |sheet| 1.0 - sheet.shown)
    }
}

/// The address field's panel, from when editing starts until it has gone.
pub fn use_address_sheet(
    model: &Entity<WindowModel>,
    editing: bool,
    sidebar: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<AddressSheet> {
    let place = {
        let state = model.read(cx).state();
        let popup = matches!(state.panel, Some(Panel::NewTab | Panel::Location));
        let anchor = |name| {
            state.anchors.get(&name).filter(|r| r.width > 0.0).map(|r| Frame {
                x: r.x as f32,
                y: r.y as f32,
                width: r.width as f32,
                height: r.height as f32,
            })
        };
        let bounds = (state.window_size.0 as f32, state.window_size.1 as f32);
        anchor(AnchorName::Address).filter(|_| editing && !popup).map(|inside| {
            // It is measured inside its edge line.
            let line = geometry::HAIRLINE;
            let field = Frame::new(inside.x - line, inside.y - line, inside.width + 2.0 * line, inside.height + 2.0 * line);
            if sidebar { PanelPlace::sidebar(field, bounds) } else { PanelPlace::toolbar(field, bounds) }
        })
    };
    let reduce = theme(cx).reduce_motion;
    let (to, length, curve) =
        if place.is_some() { (1.0, duration::ADDRESS_OPEN, curve::ENTER) } else { (0.0, duration::FAST, curve::EXIT) };
    let shown = use_tween("address-panel-shown", to, length, curve, reduce, window, cx) as f32;
    let held = use_held("address-panel-held", place, duration::FAST, reduce, window, cx)?;
    Some(AddressSheet { place: held.value, shown, leaving: held.leaving })
}

/// What a panel lists. Kept as it was while the panel, or its list, closes.
#[derive(Clone)]
pub(crate) struct Listed {
    pub items: Vec<Suggestion>,
    /// What they answer.
    pub typed: String,
    pub selected: Option<usize>,
    /// Rows of an older query, which can't be chosen.
    pub pending: bool,
    /// They have been for a while.
    pub stale: bool,
}

/// The panel round a list.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Around {
    pub shape: RowShape,
    /// How tall the list may be.
    pub room: f32,
    /// It is on its way out, with what it had in it.
    pub leaving: bool,
}

/// A panel's list this frame: the address field's, or Echo's on a new tab page.
pub(crate) struct PanelList {
    listed: Option<Listed>,
    /// Its rows are on their way out, or answer an older query.
    dead: bool,
    /// Where each row is on its way to its place.
    results: Results<Suggestion>,
    pub height: f32,
    pub scroll: ScrollHandle,
    pub highlight: Highlight,
}

impl PanelList {
    /// `listed` in the panel there is `around` it, if there is one. It opens
    /// and folds as rows come and go, and a panel that has closed starts
    /// again from nothing.
    pub fn new(listed: Listed, around: Option<&Around>, window: &mut Window, cx: &mut App) -> Self {
        let reduce = theme(cx).reduce_motion;
        let leaving = around.is_some_and(|around| around.leaving);
        let open = around.is_some() && !leaving;
        let listed = Some(listed).filter(|listed| open && !listed.items.is_empty());
        let rows = listed.as_ref().map_or(0, |listed| listed.items.len());
        // They stay while the panel closes over them, and while a list that
        // has emptied folds up.
        let kept = use_held("panel-list-held", listed, duration::GROW, reduce, window, cx);
        let rows = if leaving { kept.as_ref().map_or(0, |kept| kept.value.items.len()) } else { rows };
        let height = use_tween(
            "panel-list-height",
            f64::from(around.map_or(0.0, |around| around.shape.list(rows).min(around.room))),
            duration::GROW,
            curve::ENTER,
            reduce || !open,
            window,
            cx,
        ) as f32;
        let dead = kept.as_ref().is_some_and(|kept| kept.leaving || kept.value.pending);
        let listed = kept.map(|kept| kept.value);
        let selected = listed.as_ref().and_then(|listed| listed.selected);
        let scroll = selection_scroll("panel-list-scroll", selected, window, cx);
        let highlight = use_highlight("panel-list-highlight", Some(&scroll), window, cx).at_once();
        let typed = listed.as_ref().map_or("", |listed| &listed.typed);
        let answer = listed.as_ref().filter(|_| !dead).map(|listed| listed.items.as_slice());
        // A list that is gone starts again from nothing.
        let answer = answer.or(listed.is_none().then_some(&[]));
        let step = around.map_or(0.0, |around| around.shape.step());
        let results = use_results("panel-list-results", answer, |item| leads_to(item, typed), step, selected, window, cx);
        Self { listed, dead, results, height, scroll, highlight }
    }

    /// What goes before the field's text: the icon of what Return opens.
    pub fn lead(&self, model: Option<&Entity<WindowModel>>, glass: (f32, Rgba), window: &mut Window, cx: &mut App) -> AnyElement {
        let chosen = self.listed.as_ref().and_then(|listed| listed.items.get(listed.selected?));
        match chosen {
            Some(item) => row_icon(model, item, glass, window, cx),
            None => magnifier(glass, window, cx),
        }
    }

    /// Its rows. `glass` is the size and ink of a search's magnifying glass;
    /// `on_open` is given the row, and whether to open it in a new tab, once
    /// more if it is open in one. Without a `model` to load them, pages have a
    /// globe for an icon.
    pub fn rows(
        &self,
        model: Option<&Entity<WindowModel>>,
        shape: RowShape,
        glass: (f32, Rgba),
        on_open: impl Fn(&(usize, bool), &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let Some(listed) = &self.listed else { return Vec::new() };
        let on_open = Rc::new(on_open);
        let command = window.modifiers().platform;
        let on_return = crate::prefs::get(cx).open_page_return;
        let mut row = |id: (&'static str, usize), item: &Suggestion, stand: Stand, lit: bool, dead: bool| {
            let title = if item.title.is_empty() { item.url.clone() } else { item.title.clone() };
            let tab = item.kind == SuggestionKind::Tab;
            let detail = if tab { display_host(&item.url) } else { item.detail.clone() };
            // A page without a title goes by its address already.
            let detail = Some(detail).filter(|detail| !detail.is_empty() && *detail != title);
            let opener = on_open.clone();
            let icon = row_icon(model, item, glass, window, cx);
            let row = AddressRow::new(id, shape, icon, title, &self.highlight, move |event, window, cx| {
                if !dead {
                    opener(&(id.1, event.modifiers().platform), window, cx);
                }
            })
            .stand(stand)
            .detail(detail)
            .selected(lit)
            .disabled(listed.stale);
            let row = match (tab, lit) {
                (false, _) => row,
                (true, false) => row.hint(open_page_mark(on_return), None),
                (true, true) => row.hint(open_page_action(on_return, command), Some(if command { "⌘↩" } else { "↩" })),
            };
            row.into_any_element()
        };
        let gone = self.results.gone().iter().enumerate();
        let gone = gone.map(|(index, (item, stand))| row(("suggestion-gone", index), item, *stand, false, true)).collect();
        let rows = listed.items.iter().enumerate().map(|(index, item)| {
            row(("suggestion", index), item, self.results.stand(index), listed.selected == Some(index), self.dead)
        });
        let rows = rows.collect();
        self.results.list(rows, gone)
    }
}

/// A row's icon: the page's own, or a magnifying glass for a search.
fn row_icon(
    model: Option<&Entity<WindowModel>>,
    item: &Suggestion,
    glass: (f32, Rgba),
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match model {
        _ if item.kind == SuggestionKind::Search => magnifier(glass, window, cx),
        Some(model) => page_icon_slot(model, &item.url, cx).blank_until_known().into_any_element(),
        None => symbol("globe", glass, window, cx),
    }
}

fn magnifier(glass: (f32, Rgba), window: &mut Window, cx: &mut App) -> AnyElement {
    symbol("magnifyingglass", glass, window, cx)
}

fn symbol(name: &'static str, (points, ink): (f32, Rgba), window: &mut Window, cx: &mut App) -> AnyElement {
    let glass = icon_ink(name, ink, points, IconWeight::Medium, window, cx);
    gpui::div().flex_none().min_w(merlin_ui::style::pt(geometry::FAVICON)).flex().justify_center().child(glass).into_any_element()
}

/// The panel, under the field that is drawn over it. Rows of an older query
/// stay until the new ones arrive and can't be chosen; they grey out only
/// if the answer is slow, or the list would flash on every keystroke.
/// `on_open` is given the row, and whether to open it in a new tab, once
/// more if it is open in one.
pub fn suggestions(
    model: &Entity<WindowModel>,
    sheet: Option<&AddressSheet>,
    on_open: impl Fn(&(usize, bool), &mut Window, &mut App) + 'static,
    on_close: impl Fn(&CloseReason, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let omnibox = model.read(cx).state().omnibox.clone().filter(|o| o.owner == SearchOwner::Address);
    let items = omnibox.as_ref().map(|o| o.items.clone()).unwrap_or_default();
    let pending = current_suggestions(omnibox.as_ref()).is_empty();
    let stale = use_deadline("suggestions-waiting", pending && !items.is_empty(), true, duration::STALE_ROWS, window, cx);
    let selected = items.iter().enumerate().position(|(i, item)| row_highlighted(omnibox.as_ref(), i, item.default, stale));
    let typed = omnibox.as_ref().map(|omnibox| omnibox.text.clone()).unwrap_or_default();
    let listed = Listed { items, typed, selected, pending, stale };
    // The panel itself keeps to the room there is under it.
    let around = sheet.map(|sheet| Around { shape: sheet.place.rows(), room: f32::MAX, leaving: sheet.leaving });
    let list = window.with_element_namespace("address-list", |window| PanelList::new(listed, around.as_ref(), window, cx));
    let AddressSheet { place, shown, leaving } = *sheet?;

    let ink = address_theme(&theme(cx)).colors.get(Role::IconSecondary);
    let lead = list.lead(Some(model), (token::LEAD, ink), window, cx);
    let rows = list.rows(Some(model), place.rows(), (token::GLYPH, ink), on_open, window, cx);
    let panel = AddressPanel::new(place, shown, (list.height, list.scroll, list.highlight), rows, move |reason, window, cx| {
        on_close(&reason, window, cx);
    })
    .leaving(leaving)
    .icon(lead);
    Some(panel.into_any_element())
}

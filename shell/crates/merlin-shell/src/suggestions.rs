//! The panel the address field opens into while it is typed in, with
//! Chromium's suggestions in it (`omnibox/Suggestions.tsx`,
//! `useAddressDropdown.ts`).

use std::rc::Rc;

use gpui::{AnyElement, App, Entity, Window, prelude::*};
use merlin_protocol::{Suggestion, SuggestionKind};
use merlin_state::format::display_host;
use merlin_state::omnibox::{SearchOwner, current_suggestions, row_highlighted};
use merlin_state::store::{AnchorName, Panel};
use merlin_theme::chrome::address_theme;
use merlin_theme::motion::{curve, duration};
use merlin_theme::tokens::{address_panel as token, geometry};
use merlin_theme::{Rgba, Role};
use merlin_ui::address_panel::{AddressPanel, AddressRow, PanelPlace, list_height};
use merlin_ui::dismiss::CloseReason;
use merlin_ui::highlight::use_highlight;
use merlin_ui::icon::{IconWeight, icon_ink};
use merlin_ui::leaving::use_held;
use merlin_ui::motion::{use_deadline, use_tween};
use merlin_ui::popover::Frame;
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
    /// How much of the toolbar's buttons beside the field is still seen.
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
            if sidebar {
                PanelPlace::sidebar(field, bounds)
            } else {
                PanelPlace::toolbar(field, anchor(AnchorName::Extensions).map(|last| last.x + last.width), bounds)
            }
        })
    };
    let reduce = theme(cx).reduce_motion;
    let (to, length, curve) =
        if place.is_some() { (1.0, duration::ADDRESS_OPEN, curve::ENTER) } else { (0.0, duration::FAST, curve::EXIT) };
    let shown = use_tween("address-panel-shown", to, length, curve, reduce, window, cx) as f32;
    let held = use_held("address-panel-held", place, duration::FAST, reduce, window, cx)?;
    Some(AddressSheet { place: held.value, shown, leaving: held.leaving })
}

/// What the panel lists. Kept as it was while the panel, or its list, closes.
#[derive(Clone)]
struct Listed {
    items: Vec<Suggestion>,
    selected: Option<usize>,
    /// Rows of an older query, which can't be chosen.
    pending: bool,
}

/// A row's icon: the page's own, or a magnifying glass for a search.
fn row_icon(model: &Entity<WindowModel>, item: &Suggestion, glass: (f32, Rgba), window: &mut Window, cx: &mut App) -> AnyElement {
    if item.kind == SuggestionKind::Search {
        return magnifier(glass, window, cx);
    }
    page_icon_slot(model, &item.url, cx).blank_until_known().into_any_element()
}

fn magnifier((points, ink): (f32, Rgba), window: &mut Window, cx: &mut App) -> AnyElement {
    let glass = icon_ink("magnifyingglass", ink, points, IconWeight::Medium, window, cx);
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
    let reduce = theme(cx).reduce_motion;
    let rows = if sheet.is_some_and(|sheet| !sheet.leaving) { items.len() } else { 0 };
    let listed = (rows > 0).then(|| {
        let selected = items.iter().enumerate().position(|(i, item)| row_highlighted(omnibox.as_ref(), i, item.default, stale));
        Listed { items, selected, pending }
    });
    // They stay while the panel closes over them, and while a list that has
    // emptied folds up.
    let kept = use_held("address-suggestions-held", listed, duration::GROW, reduce, window, cx);
    let open = sheet.is_some_and(|sheet| !sheet.leaving);
    let natural =
        if sheet.is_some_and(|sheet| sheet.leaving) { kept.as_ref().map_or(0, |kept| kept.value.items.len()) } else { rows };
    // A panel that has closed starts again from nothing.
    let list = use_tween(
        "address-suggestions-height",
        f64::from(list_height(natural)),
        duration::GROW,
        curve::ENTER,
        reduce || !open,
        window,
        cx,
    ) as f32;
    let selected = kept.as_ref().and_then(|kept| kept.value.selected);
    let scroll = selection_scroll("address-suggestion-scroll", selected, window, cx);
    let highlight = use_highlight("address-suggestion-highlight", Some(&scroll), window, cx);
    let AddressSheet { place, shown, leaving } = *sheet?;

    let on_open = Rc::new(on_open);
    let (items, dead) = kept.map(|kept| (kept.value.items, kept.leaving || kept.value.pending)).unwrap_or_default();
    let command = window.modifiers().platform;
    let ink = address_theme(&theme(cx)).colors.get(Role::IconSecondary);
    let lead = match selected.and_then(|index| items.get(index)) {
        Some(item) => row_icon(model, item, (token::LEAD, ink), window, cx),
        None => magnifier((token::LEAD, ink), window, cx),
    };
    let rows = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let title = if item.title.is_empty() { item.url.clone() } else { item.title.clone() };
            let tab = item.kind == SuggestionKind::Tab;
            let detail = if tab { display_host(&item.url) } else { item.detail.clone() };
            // A page without a title goes by its address already.
            let detail = Some(detail).filter(|detail| !detail.is_empty() && *detail != title);
            let lit = selected == Some(index);
            let opener = on_open.clone();
            let icon = row_icon(model, item, (token::GLYPH, ink), window, cx);
            let row = AddressRow::new(("suggestion", index), place, icon, title, &highlight, move |event, window, cx| {
                if !dead {
                    opener(&(index, event.modifiers().platform), window, cx);
                }
            })
            .detail(detail)
            .selected(lit)
            .disabled(stale);
            let row = match (tab, lit) {
                (false, _) => row,
                (true, false) => row.hint("Switch to tab", None),
                (true, true) if command => row.hint("Open again", Some("⌘↩")),
                (true, true) => row.hint("Switch to tab", Some("↩")),
            };
            row.into_any_element()
        })
        .collect();
    let panel = AddressPanel::new(place, shown, (list, scroll, highlight), rows, move |reason, window, cx| {
        on_close(&reason, window, cx);
    })
    .leaving(leaving)
    .icon(lead);
    Some(panel.into_any_element())
}

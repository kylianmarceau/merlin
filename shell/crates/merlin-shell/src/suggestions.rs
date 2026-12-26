//! Chromium's suggestions for what is typed in the address field
//! (`omnibox/Suggestions.tsx`, `useAddressDropdown.ts`). They unfold out of
//! the field. In Glass the editor and its results share a single lens.

use gpui::{AnyElement, App, Entity, ParentElement, Window, prelude::*};
use merlin_protocol::{Suggestion, SuggestionKind};
use merlin_state::format::display_host;
use merlin_state::omnibox::{SearchOwner, current_suggestions, row_highlighted};
use merlin_state::store::{AnchorName, Panel};
use merlin_theme::Role;
use merlin_theme::motion::{curve, duration};
use merlin_theme::tokens::{geometry, radius, space};
use merlin_ui::enter_choice::{ChoiceLook, enter_choice};
use merlin_ui::highlight::use_highlight;
use merlin_ui::motion::{use_deadline, use_tween};
use merlin_ui::popover::{Frame, Placement, Popover, PopoverLook, place_popover};
use merlin_ui::rows::{MenuRow, selection_scroll};
use merlin_ui::style::{TextVariant, theme};

use crate::model::WindowModel;

/// The width from which a row has room for both of what Return and
/// Command-Return do beside its title.
const CHOICE_ROOM: f32 = 440.0;

/// The dropdown's rows, where it hangs and how it meets the field.
pub struct Dropdown {
    pub items: Vec<Suggestion>,
    pub anchor: Option<Frame>,
    pub bounds: (f32, f32),
    pub width: f32,
    /// The edges shared with the field, or None when closed.
    pub joined: Option<(bool, bool)>,
}

/// What the address field's dropdown shows (`useAddressDropdown`).
pub fn address_dropdown(model: &Entity<WindowModel>, sidebar: bool, cx: &App) -> Dropdown {
    let state = model.read(cx).state();
    let popup = matches!(state.panel, Some(Panel::NewTab | Panel::Location));
    let items =
        state.omnibox.as_ref().filter(|o| !popup && o.owner == SearchOwner::Address).map(|o| o.items.clone()).unwrap_or_default();
    let anchor = state.anchors.get(&AnchorName::Address).map(|r| Frame {
        x: r.x as f32,
        y: r.y as f32,
        width: r.width as f32,
        height: r.height as f32,
    });
    let bounds = (state.window_size.0 as f32, state.window_size.1 as f32);
    let glass = theme(cx).glass.on;
    // The sidebar editor has room to extend over the page. A toolbar
    // editor must stay between its buttons even in a narrow window.
    let minimum = if glass && !sidebar { 0.0 } else { geometry::DIALOG_WIDE };
    let width = (bounds.0 - space::SM * 2.0).min(anchor.map_or(0.0, |a| a.width).max(minimum));
    let joined = anchor.filter(|_| !items.is_empty() && width > 0.0).map(|anchor| {
        if glass {
            return (true, true);
        }
        let left = place_popover(anchor, width, bounds, Placement::BelowStart, 0.0).left;
        ((left - anchor.x).abs() < geometry::HAIRLINE, (left + width - anchor.x - anchor.width).abs() < geometry::HAIRLINE)
    });
    Dropdown { items, anchor, bounds, width, joined }
}

fn icon(kind: SuggestionKind) -> &'static str {
    match kind {
        SuggestionKind::Search => "magnifyingglass",
        SuggestionKind::Url => "globe",
        SuggestionKind::Tab => "square.on.square",
    }
}

/// The dropdown, while the address field is being typed in and Chromium
/// has suggestions. Rows of an older query stay until the new ones arrive
/// and can't be chosen; they grey out only if the answer is slow, or the
/// list would flash on every keystroke. `on_open` is given the row, and
/// whether to open a page that is open in a tab once more.
pub fn suggestions(
    model: &Entity<WindowModel>,
    sidebar: bool,
    on_open: impl Fn(&(usize, bool), &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let on_open = std::rc::Rc::new(on_open);
    let dropdown = address_dropdown(model, sidebar, cx);
    let omnibox = model.read(cx).state().omnibox.clone();
    let pending = current_suggestions(omnibox.as_ref()).is_empty();
    let waiting = pending && !dropdown.items.is_empty();
    let stale = use_deadline("suggestions-waiting", waiting, true, duration::STALE_ROWS, window, cx);
    let reduce = theme(cx).reduce_motion;
    let open = dropdown.joined.is_some();
    // It unfolds the first time it opens; later answers change its height at once.
    let unfold =
        use_tween("suggestions-unfold", if open { 1.0 } else { 0.0 }, duration::GROW, curve::EXPO_OUT, reduce, window, cx);
    let (left, right) = dropdown.joined.unwrap_or((true, true));
    let closing = model.clone();
    let selected =
        dropdown.items.iter().enumerate().position(|(index, item)| row_highlighted(omnibox.as_ref(), index, item.default, stale));
    let scroll = selection_scroll("address-suggestion-scroll", selected, window, cx);
    let highlight = use_highlight("address-suggestion-highlight", Some(&scroll), window, cx);
    let rows: Vec<AnyElement> = dropdown
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let label = if item.title.is_empty() { item.url.clone() } else { item.title.clone() };
            let detail = match item.kind {
                SuggestionKind::Tab => Some(display_host(&item.url)).filter(|host| !host.is_empty()),
                _ => Some(item.detail.clone()).filter(|d| !d.is_empty()),
            };
            let lit = selected == Some(index);
            let end = (item.kind == SuggestionKind::Tab).then(|| {
                let theme = theme(cx);
                if !lit {
                    return merlin_ui::style::text("Switch to tab", TextVariant::Label, Some(Role::TextTertiary), &theme)
                        .flex_none()
                        .into_any_element();
                }
                let again = on_open.clone();
                let look = ChoiceLook::new(theme.colors.get(Role::SuggestionSelectedText)).narrow(dropdown.width < CHOICE_ROOM);
                let act = move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                    if !pending {
                        again(&(index, true), window, cx);
                    }
                };
                enter_choice(format!("suggestion-{index}-enter"), look, act, &theme, window, cx)
            });
            let opener = on_open.clone();
            let mut row = MenuRow::new(("suggestion", index), label)
                .icon(icon(item.kind))
                .disabled(stale)
                .selected(lit)
                .highlight(&highlight)
                .on_click(move |_, window, cx| {
                    if !pending {
                        opener(&(index, false), window, cx);
                    }
                });
            if let Some(detail) = detail {
                row = row.detail(detail);
            }
            if let Some(end) = end {
                row = row.trailing(end);
            }
            row.into_any_element()
        })
        .collect();
    let natural = dropdown.items.len() as f32 * geometry::PANEL_ROW;
    Popover::new("suggestions", "Suggestions", open, dropdown.anchor, dropdown.bounds, move |_, _, cx| {
        closing.update(cx, |model, cx| model.stop_suggesting(cx));
    })
    .look(PopoverLook::Joined(left, right))
    .instant()
    .menu()
    .corner_radius(if theme(cx).glass.on { radius::FIELD } else { radius::POPOVER })
    .width(dropdown.width)
    .scroll_list(scroll, (unfold < 1.0).then_some(natural * unfold as f32))
    .highlight(highlight)
    .children(rows)
    .into_any_element()
}

//! A search-or-address field with Chromium's suggestions shown in place,
//! as the toolbar's address field has them under it (`omnibox/useSearch.ts`):
//! the start page's field and the new-tab pop-up's.

use gpui::{AnyElement, App, AppContext as _, Entity, IntoElement, Window};
use merlin_protocol::{Suggestion, SuggestionKind};
use merlin_state::format::display_host;
use merlin_state::omnibox::{Omnibox, SearchOwner, answered, inline_completion, search_rows, suggestion_detail};
use merlin_state::prefs::OpenPageReturn;
use merlin_theme::Role;
use merlin_theme::motion::duration;
use merlin_ui::enter_choice::{ChoiceLook, enter_choice};
use merlin_ui::field::{FieldEvent, FieldKey, TextField};
use merlin_ui::highlight::Highlight;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::motion::use_deadline;
use merlin_ui::overlay::PopupRow;
use merlin_ui::style::theme;

use crate::model::WindowModel;

/// What the owner of the field is to do after an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchOutcome {
    Nothing,
    /// Something opened.
    Opened,
    /// Escape was pressed.
    Escape,
}

pub struct SearchField {
    pub field: Entity<TextField>,
    /// The text as last typed, to tell a deletion.
    typed: String,
    /// What it started with: the page's address in the ⌘L pop-up.
    initial: String,
    /// It shows the rest of the address Return would open.
    completes: bool,
    /// The last edit deleted something, or turned that rest down.
    deleting: bool,
}

impl std::fmt::Debug for SearchField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SearchField").field("typed", &self.typed).finish_non_exhaustive()
    }
}

fn opened(opened: bool) -> SearchOutcome {
    if opened { SearchOutcome::Opened } else { SearchOutcome::Nothing }
}

pub(crate) struct Results<'a> {
    pub items: &'a [Suggestion],
    pub selected: isize,
    pub pending: bool,
    pub stale: bool,
}

fn kind_icon(kind: SuggestionKind) -> &'static str {
    match kind {
        SuggestionKind::Search => "magnifyingglass",
        SuggestionKind::Url => "globe",
        SuggestionKind::Tab => "square.on.square",
    }
}

impl SearchField {
    /// `glass`: it sits on a glass pop-up rather than on a page.
    pub fn new(label: &'static str, glass: bool, cx: &mut App) -> Self {
        let field = cx.new(|cx| {
            let field = TextField::new(label, cx).with_label(label).handing_keys();
            if glass { field.on_glass() } else { field }
        });
        Self { field, typed: String::new(), initial: String::new(), completes: false, deleting: false }
    }

    /// Something to search for or go to has been typed.
    pub fn typing(&self) -> bool {
        !self.typed.trim().is_empty()
    }

    /// Something other than what it started with has been typed.
    pub fn edited(&self) -> bool {
        self.typed != self.initial
    }

    /// Starts again with `text`, selected so typing replaces it.
    pub fn start_with(&mut self, text: String, model: &Entity<WindowModel>, cx: &mut App) {
        self.deleting = false;
        self.typed = text.clone();
        self.initial = text.clone();
        self.field.update(cx, |field, cx| field.set_text(text, cx));
        model.update(cx, |model, cx| model.stop_suggesting(cx));
    }

    /// Empties the field and stops its suggestions.
    pub fn reset(&mut self, model: &Entity<WindowModel>, cx: &mut App) {
        self.clear(cx);
        model.update(cx, |model, cx| model.stop_suggesting(cx));
    }

    /// Empties the field alone.
    pub fn clear(&mut self, cx: &mut App) {
        self.typed.clear();
        self.initial.clear();
        self.deleting = false;
        self.field.update(cx, |field, cx| field.set_text("", cx));
    }

    /// Whether the field shows the rest of the address Return would open,
    /// selected after what was typed, as the toolbar's does; asked as it is
    /// drawn. Not once another row is chosen, and what is left of the last
    /// answer stays while the next is on its way.
    pub fn complete(&mut self, completes: bool, model: &Entity<WindowModel>, cx: &mut App) {
        self.completes = completes;
        let omnibox = model.read(cx).state().omnibox.as_ref().filter(|o| completes && o.owner == SearchOwner::Search);
        if answered(omnibox) {
            let first = omnibox.filter(|omnibox| omnibox.selected <= 0);
            let rest = inline_completion(first, &self.typed, self.deleting).to_owned();
            self.field.update(cx, |field, _| field.set_completion(&rest));
        }
    }

    /// Makes the rest it shows part of what was typed.
    pub fn take_completion(&self, window: &Window, cx: &mut App) {
        self.field.update(cx, |field, cx| {
            let rest = field.completion().to_owned();
            if !rest.is_empty() {
                field.append(&rest, window, cx);
            }
        });
    }

    /// Opens the highlighted suggestion, or what was typed. The row is
    /// opened by index: a field without inline completion would never send
    /// the text Chromium's default is for, and would search for "youtu"
    /// instead of opening youtube.com. Before the rows are there it is the
    /// text, with the completion it shows.
    ///
    /// `command`: with Command, which does the other thing with an open page.
    pub fn submit(&mut self, model: &Entity<WindowModel>, new_tab: bool, command: bool, cx: &mut App) -> bool {
        if !self.typing() {
            return false;
        }
        let chosen = search_rows(model.read(cx).state().omnibox.as_ref(), &self.typed).chosen;
        let typed = format!("{}{}", self.typed, self.field.read(cx).completion());
        model.update(cx, |model, cx| {
            if chosen >= 0 {
                model.open_suggestion(chosen as usize, new_tab, command, cx);
            } else {
                model.submit_address(typed, new_tab, command, cx);
            }
        });
        true
    }

    pub fn on_event(&mut self, model: &Entity<WindowModel>, event: &FieldEvent, cx: &mut App) -> SearchOutcome {
        match event {
            FieldEvent::Changed => {
                let next = self.field.read(cx).text().to_owned();
                // The same text again is a completion turned down.
                let deleting = next.len() < self.typed.len() || self.completes && next == self.typed;
                self.deleting = deleting;
                self.typed = next.clone();
                model.update(cx, |model, cx| {
                    if next.trim().is_empty() {
                        model.stop_suggesting(cx);
                    } else {
                        model.suggest(&next, deleting, SearchOwner::Search, None, cx);
                    }
                });
                SearchOutcome::Nothing
            }
            FieldEvent::Key(FieldKey::Down) => {
                model.update(cx, |model, cx| model.move_suggestion(1, cx));
                SearchOutcome::Nothing
            }
            FieldEvent::Key(FieldKey::Up) => {
                model.update(cx, |model, cx| model.move_suggestion(-1, cx));
                SearchOutcome::Nothing
            }
            FieldEvent::Submit => opened(self.submit(model, false, false, cx)),
            FieldEvent::Key(FieldKey::CommandReturn) => opened(self.submit(model, true, true, cx)),
            FieldEvent::Cancel => SearchOutcome::Escape,
            _ => SearchOutcome::Nothing,
        }
    }

    /// Keep old rows visible while a new query is pending, but never let
    /// either new-tab surface activate them. Dim only a slow response.
    pub(crate) fn results<'a>(
        &self,
        id: &'static str,
        omnibox: Option<&'a Omnibox>,
        window: &mut Window,
        cx: &mut App,
    ) -> Results<'a> {
        let rows = search_rows(omnibox, &self.typed);
        let stale = use_deadline(
            gpui::ElementId::Name(format!("{id}-pending").into()),
            rows.pending,
            !rows.items.is_empty(),
            duration::STALE_ROWS,
            window,
            cx,
        );
        Results { items: rows.items, selected: rows.selected(stale), pending: rows.pending, stale }
    }

    /// The standalone new-tab pop-up keeps the window's normal menu style.
    /// `on_open` is given the row, and whether it was chosen as with Command.
    pub fn rows(
        &self,
        id: &'static str,
        omnibox: Option<&Omnibox>,
        highlight: &Highlight,
        on_open: impl Fn(usize, bool, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> (Vec<AnyElement>, Option<usize>) {
        let Results { items, selected, pending, stale } = self.results(id, omnibox, window, cx);
        let on_open = std::rc::Rc::new(on_open);
        let theme = theme(cx);
        let on_return = crate::prefs::get(cx).open_page_return;
        let rows = items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let lit = selected == index as isize;
                let open = on_open.clone();
                let leading = icon(
                    kind_icon(item.kind),
                    if lit { Role::PaletteSelectedText } else { Role::IconSecondary },
                    IconSize::Small,
                    IconWeight::Regular,
                    &theme,
                    window,
                    cx,
                );
                let title = if item.title.is_empty() { item.url.clone() } else { item.title.clone() };
                let mut row =
                    PopupRow::new(gpui::ElementId::Name(format!("{id}-{index}").into()), title, lit, move |_, window, cx| {
                        if !pending {
                            open(index, false, window, cx);
                        }
                    })
                    .leading(leading)
                    .highlight(highlight)
                    .disabled(stale);
                if let Some(detail) = suggestion_detail(item, &display_host(&item.url), on_return) {
                    row = row.detail(detail);
                }
                if lit && item.kind == SuggestionKind::Tab {
                    let other = on_open.clone();
                    let look =
                        ChoiceLook::new(theme.colors.get(Role::PaletteSelectedText)).opens(on_return == OpenPageReturn::Open);
                    let act = move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                        if !pending {
                            other(index, true, window, cx);
                        }
                    };
                    row = row.trailing(enter_choice(format!("{id}-{index}-enter"), look, act, &theme, window, cx));
                }
                row.into_any_element()
            })
            .collect();
        (rows, usize::try_from(selected).ok().filter(|&i| i < items.len()))
    }
}

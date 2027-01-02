//! The Library (`library/Library.tsx`): history, bookmarks and downloads in
//! one sheet, a segment each. Their rows can be picked, pushed aside and put
//! back alike ([`shelf`]); what each list is, and what else it can do, is in
//! a file of its own.

mod bookmarks;
mod downloads;
mod editor;
mod history;
mod shelf;

use std::rc::Rc;

use gpui::{AnyElement, App, AppContext as _, Context, Entity, SharedString, Window, div, prelude::*};
use merlin_protocol::Request;
use merlin_state::library::Taken;
use merlin_state::store::Panel;
use merlin_theme::motion::{duration, presence};
use merlin_theme::tokens::{geometry, lists, space};
use merlin_theme::{Role, Theme};
use merlin_ui::button::Button;
use merlin_ui::feedback::empty_state;
use merlin_ui::field::{Field, FieldEvent, TextField};
use merlin_ui::leaving::use_held;
use merlin_ui::overlay::{Sheet, SheetNav, SheetSection};
use merlin_ui::style::{TextVariant, Tokens, Weight, color, pt, text, theme};

pub(crate) use self::shelf::{picks, window_closes};
use self::{bookmarks::Folders, downloads::Files, history::Visits, shelf::Shelf};
use crate::model::WindowModel;

type Model = Entity<WindowModel>;
type Data = Entity<LibraryData>;

/// Room under each list's last row, so that the bar at its foot never lies
/// over what is there to be read.
const FOOT: f32 = lists::BAR_FOOT + lists::BAR + space::MD;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    History,
    Bookmarks,
    Downloads,
}

impl Section {
    fn id(self) -> &'static str {
        match self {
            Self::History => "history",
            Self::Bookmarks => "bookmarks",
            Self::Downloads => "downloads",
        }
    }

    fn of(panel: Option<Panel>) -> Option<Self> {
        match panel {
            Some(Panel::History) => Some(Self::History),
            Some(Panel::Bookmarks) => Some(Self::Bookmarks),
            Some(Panel::Downloads) => Some(Self::Downloads),
            _ => None,
        }
    }
}

/// What the sheet has read, and how reading went. Fresh each time it opens.
#[derive(Default)]
pub struct LibraryData {
    visits: Visits,
    folders: Folders,
    files: Files,
    shelf: Shelf,
}

pub struct Library {
    section: Section,
    /// Open last frame, and the panel it was opened as.
    open: Option<Panel>,
    /// Its data is to be let go once it has gone.
    filled: bool,
    pub history_field: Entity<TextField>,
    pub bookmarks_field: Entity<TextField>,
    pub downloads_field: Entity<TextField>,
    pub name_field: Entity<TextField>,
    pub address_field: Entity<TextField>,
    data: Data,
}

impl std::fmt::Debug for Library {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Library").field("section", &self.section).field("open", &self.open).finish_non_exhaustive()
    }
}

/// The browser has answered for what was taken out. What it `refused` comes
/// back, and its list says why.
fn told(data: &Data, model: &Model, taken: &Taken, refused: Option<String>, cx: &mut App) {
    match taken {
        Taken::History(pages) => data.update(cx, |d, cx| {
            match refused {
                Some(error) => {
                    d.shelf.bring_back(pages);
                    d.visits.error = Some(error);
                }
                None => d.visits.drop_pages(pages, &mut d.shelf),
            }
            cx.notify();
        }),
        Taken::Bookmarks(ids) => {
            if let Some(error) = refused {
                data.update(cx, |d, _| {
                    d.shelf.bring_back(ids);
                    d.folders.action_error = Some(error);
                });
            }
            bookmarks::refresh(data, model, cx);
        }
        Taken::Downloads(_) => downloads::load(data, model, false, cx),
    }
}

/// A list that could not be read: says so, unlike an empty one, and offers to try again.
fn load_failed(what: &str, error: String, retry: impl Fn(&mut App) + 'static, window: &mut Window, cx: &mut App) -> AnyElement {
    let action =
        Button::new(SharedString::from(format!("library-retry-{what}")), "Try Again").on_click(move |_, _, cx| retry(cx));
    empty_state(
        "exclamationmark.triangle",
        format!("Couldn’t load {what}"),
        Some(error.into()),
        Some(action.into_any_element()),
        window,
        cx,
    )
    .into_any_element()
}

/// The search field and actions under the Library's title.
fn header(field: &Entity<TextField>, actions: Option<AnyElement>) -> AnyElement {
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::SM))
        .px(pt(space::LG + space::XS))
        .pb(pt(space::MD))
        .child(div().flex_1().min_w_0().child(Field::new(field.clone()).icon("magnifyingglass")))
        .children(actions.map(|action| div().flex_none().child(action)))
        .into_any_element()
}

/// Opens `url` in a new tab and puts the Library away.
fn open_url(model: &Model, url: String, cx: &mut App) {
    model.update(cx, |model, cx| {
        model.new_tab(Some(url), cx);
        model.close_panel(cx);
    });
}

impl Library {
    pub fn new(cx: &mut App) -> Self {
        let search = |placeholder: &'static str, cx: &mut App| {
            cx.new(|cx| TextField::new(placeholder, cx).with_label(placeholder).passing_on())
        };
        Self {
            section: Section::History,
            open: None,
            filled: false,
            history_field: search("Search history", cx),
            bookmarks_field: search("Search bookmarks", cx),
            downloads_field: search("Search downloads", cx),
            name_field: cx.new(|cx| TextField::new("", cx).with_label("Name")),
            address_field: cx.new(|cx| TextField::new("", cx).with_label("Address")),
            data: cx.new(|_| LibraryData::default()),
        }
    }

    /// Starts a section's reading the first time it shows.
    fn show(&mut self, section: Section, model: &Model, cx: &mut App) {
        self.section = section;
        let data = self.data.clone();
        let (visits, folders) = (&data.read(cx).visits, &data.read(cx).folders);
        match section {
            Section::History if visits.generation == 0 => history::load(&data, model, cx),
            Section::Bookmarks if folders.shown.is_none() && folders.error.is_none() => bookmarks::refresh(&data, model, cx),
            _ => {}
        }
    }

    pub fn render<T>(&mut self, model: &Model, window: &mut Window, cx: &mut Context<T>) -> AnyElement {
        let panel = model.read(cx).state().panel;
        let section = Section::of(panel);
        let open = section.is_some();
        if panel != self.open {
            // What was taken out of the list that goes is gone for good.
            shelf::settle(&self.data, model, cx);
            shelf::pick_none(&self.data, cx);
            if self.open.is_none() && open {
                // Outstanding replies can only reach the old entity, never a
                // later opening of this sheet.
                self.data = cx.new(|_| LibraryData::default());
                for field in [&self.history_field, &self.bookmarks_field, &self.downloads_field] {
                    field.update(cx, |f, cx| f.set_text("", cx));
                }
            }
            if let Some(section) = section {
                self.show(section, model, cx);
            }
            self.open = panel.filter(|_| open);
        }
        let theme = theme(cx);
        let height = f32::from(window.viewport_size().height);
        let section = |id: &'static str, label: &'static str, icon: &'static str, badge| SheetSection {
            id: id.into(),
            label: label.into(),
            icon: icon.into(),
            badge,
        };
        let sections = vec![
            section("history", "History", "clock", None),
            section("bookmarks", "Bookmarks", "bookmark", None),
            section("downloads", "Downloads", "arrow.down.to.line", downloads::arriving(model, cx)),
        ];
        let held = use_held("library-held", open.then_some(()), presence::SHEET.exit, theme.reduce_motion, window, cx);
        if held.is_none() && std::mem::take(&mut self.filled) {
            // Release large folders as soon as the sheet has gone.
            self.data = cx.new(|_| LibraryData::default());
        }
        self.filled |= open;
        let close = model.clone();
        let picked = model.clone();
        let mut sheet = Sheet::new("library", "Library", open, height, move |_, cx| {
            close.update(cx, |model, cx| model.close_panel(cx));
        })
        .leaving(held.is_some_and(|held| held.leaving))
        .nav(SheetNav::Segments)
        .sections(sections, self.section.id(), move |id, _, cx| {
            let panel = match id.as_ref() {
                "bookmarks" => Panel::Bookmarks,
                "downloads" => Panel::Downloads,
                _ => Panel::History,
            };
            picked.update(cx, |model, cx| model.update_state(cx, |state| state.panel = Some(panel)));
        });
        if let Some(footer) = self.footer(model, &theme) {
            sheet = sheet.footer(footer);
        }
        let mut hand = None;
        if held.is_some() {
            let (body, holds) = match self.section {
                Section::History => history::history(self, model, window, cx),
                Section::Bookmarks => bookmarks::bookmarks(self, model, window, cx),
                Section::Downloads => downloads::downloads(self, model, window, cx),
            };
            sheet = sheet.child(div().size_full().flex().flex_col().child(body));
            hand = (open && self.data.read(cx).folders.editing.is_none()).then_some(holds);
        }
        let editor = self.editor(model, window, cx);
        let (data, model) = (self.data.clone(), model.clone());
        div()
            .absolute()
            .inset_0()
            .when_some(hand, |all, hand| {
                // The sheet takes the keyboard as it opens, so keys for the
                // whole list are heard around it.
                all.on_key_down(move |event, window, cx| {
                    if shelf::hear_key(&data, &model, &hand, event, cx) {
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                })
            })
            .child(sheet)
            .child(editor)
            .into_any_element()
    }

    fn footer(&self, model: &Model, theme: &Theme) -> Option<AnyElement> {
        match self.section {
            Section::History => {
                let action = model.clone();
                let clear = move |cx: &mut App| {
                    let request = Request::SettingsOpenPage { key: "clear-data".into() };
                    let answer = action.read(cx).engine().clone().request(&request, cx);
                    let model = action.clone();
                    cx.spawn(async move |cx| {
                        let result = answer.await;
                        model.update(cx, |model, cx| match result {
                            Err(error) => model.fail(error.0, cx),
                            Ok(_) if model.state().panel == Some(Panel::History) => model.close_panel(cx),
                            _ => {}
                        });
                    })
                    .detach();
                };
                Some(footer("History stays on this Mac.", Some(("Clear browsing data…", Rc::new(clear))), theme))
            }
            Section::Bookmarks => {
                let (up, down, remove) = (bookmarks::MOVE_UP.glyphs(), bookmarks::MOVE_DOWN.glyphs(), bookmarks::REMOVE.glyphs());
                Some(footer(&format!("On a bookmark: {up} {down} moves it, {remove} deletes it."), None, theme))
            }
            Section::Downloads => None,
        }
    }

    /// Search as typing pauses, including items outside the loaded pages.
    pub fn on_search(&mut self, model: &Model, which: SearchField, event: &FieldEvent, cx: &mut App) {
        if !matches!(event, FieldEvent::Changed) {
            return;
        }
        let field = match which {
            SearchField::History => &self.history_field,
            SearchField::Bookmarks => &self.bookmarks_field,
            SearchField::Downloads => &self.downloads_field,
        };
        let typed = field.read(cx).text().trim().to_owned();
        let (data, model) = (self.data.clone(), model.clone());
        let task = cx.spawn(async move |cx| {
            cx.background_executor().timer(duration::SEARCH).await;
            cx.update(|cx| {
                // What is picked may not be among what is found.
                shelf::pick_none(&data, cx);
                match which {
                    SearchField::History => {
                        data.update(cx, |d, _| d.visits.text = typed);
                        history::load(&data, &model, cx);
                    }
                    SearchField::Bookmarks => {
                        data.update(cx, |d, _| d.folders.look_for(typed));
                        bookmarks::search(&data, &model, cx);
                    }
                    SearchField::Downloads => {
                        data.update(cx, |d, _| d.files.look_for(typed));
                        downloads::load(&data, &model, false, cx);
                    }
                }
            });
        });
        self.data.update(cx, |d, _| match which {
            SearchField::History => d.visits.debounce = Some(task),
            SearchField::Bookmarks => d.folders.debounce = Some(task),
            SearchField::Downloads => d.files.debounce = Some(task),
        });
    }
}

/// Which of the Library's search fields spoke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchField {
    History,
    Bookmarks,
    Downloads,
}

type OnLink = Rc<dyn Fn(&mut App)>;

/// The note under a section, with a link at its end.
fn footer(note: &str, link: Option<(&'static str, OnLink)>, theme: &Theme) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .flex_none()
        .gap(pt(space::SM))
        .items_center()
        .justify_between()
        .px(pt(space::LG + space::XS))
        .py(pt(space::MD))
        .border_t(pt(geometry::HAIRLINE))
        .border_color(color(theme.colors.get(Role::BorderSubtle)))
        .child(text(note.to_owned(), TextVariant::Label, Some(Role::TextSecondary), theme).weight(Weight::Regular))
        .children(link.map(|(label, press)| {
            div()
                .id(SharedString::from(format!("library-link-{label}")))
                .role(gpui::Role::Link)
                .aria_label(label)
                .cursor_pointer()
                .on_click(move |_, _, cx| press(cx))
                .child(text(label, TextVariant::Label, Some(Role::TextLink), theme))
        }))
        .into_any_element()
}

fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

//! Editing a bookmark, renaming a folder or making one.

use gpui::{AnyElement, App, Context, Entity, Focusable, Window, div, prelude::*};
use merlin_protocol::Request;
use merlin_theme::Role;
use merlin_theme::motion::presence;
use merlin_ui::button::{Button, ButtonVariant};
use merlin_ui::feedback::{NoticeTone, notice};
use merlin_ui::field::{Field, FieldEvent, TextField};
use merlin_ui::leaving::use_held;
use merlin_ui::overlay::{Dialog, dialog_theme};
use merlin_ui::style::{Space, TextVariant, pt, text};

use super::bookmarks::{self, Editing};
use super::{Data, Library, Model};

/// What saving asks of the browser, once there is enough to save.
fn saves(library: &Library, editing: Option<Editing>, cx: &App) -> Option<Request> {
    let typed = |field: &Entity<TextField>| field.read(cx).text().trim().to_owned();
    let (title, url) = (typed(&library.name_field), typed(&library.address_field));
    if title.is_empty() {
        return None;
    }
    match editing? {
        Editing::Item(item) if item.folder => Some(Request::BookmarksEdit { id: item.id, title, url: None }),
        Editing::Item(_) if url.is_empty() => None,
        Editing::Item(item) => Some(Request::BookmarksEdit { id: item.id, title, url: Some(url) }),
        Editing::NewFolder => {
            let parent_id = library.data.read(cx).folders.shown.as_ref()?.folder_id.clone();
            Some(Request::BookmarksCreateFolder { parent_id, title })
        }
    }
}

fn cancel(data: &Data, cx: &mut App) {
    data.update(cx, |d, cx| {
        d.folders.editing = None;
        d.folders.action_error = None;
        cx.notify();
    });
}

impl Library {
    pub(super) fn editor<T>(&self, model: &Model, window: &mut Window, cx: &mut Context<T>) -> AnyElement {
        let theme = dialog_theme(cx);
        let data = self.data.clone();
        let editing = data.read(cx).folders.editing.clone();
        // Filled once, as each editing starts.
        let started = window.use_keyed_state("bookmark-editor-started", cx, |_, _| None::<String>);
        let key = editing.as_ref().map(|e| format!("{e:?}"));
        if *started.read(cx) != key {
            started.update(cx, |s, _| *s = key.clone());
            if let Some(editing) = &editing {
                let (title, url) = match editing {
                    Editing::NewFolder => (String::new(), String::new()),
                    Editing::Item(item) => (item.title.clone(), item.url.clone().unwrap_or_default()),
                };
                self.name_field.update(cx, |f, cx| f.set_text(title, cx));
                self.address_field.update(cx, |f, cx| f.set_text(url, cx));
                window.focus(&self.name_field.focus_handle(cx), cx);
            }
        }
        let held = use_held("bookmark-editor-held", editing, presence::DIALOG.exit, theme.reduce_motion, window, cx);
        let Some(held) = held else {
            return Dialog::new("bookmark-editor", "", false).into_any_element();
        };
        let (editing, leaving) = (held.value, held.leaving);
        let (busy, error) = (data.read(cx).folders.busy, data.read(cx).folders.action_error.clone());
        let folder = !matches!(&editing, Editing::Item(item) if !item.folder);
        let title = match &editing {
            Editing::Item(item) if item.folder => "Rename Folder",
            Editing::Item(_) => "Edit Bookmark",
            Editing::NewFolder => "New Folder",
        };
        let request = saves(self, Some(editing), cx);
        let (closes, cancels) = (data.clone(), data.clone());
        let (save_data, save_model, ready) = (data.clone(), model.clone(), request.is_some());
        let labelled = |label: &'static str, field: &Entity<TextField>| {
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(pt(Space::Xs.value()))
                .child(text(label, TextVariant::Label, Some(Role::TextSecondary), &theme))
                .child(Field::new(field.clone()))
        };
        Dialog::new("bookmark-editor", title, !leaving)
            .leaving(leaving)
            .on_close(move |_, cx| cancel(&closes, cx))
            .dismiss_on_scrim(true)
            .action(Button::new("bookmark-editor-cancel", "Cancel").on_click(move |_, _, cx| cancel(&cancels, cx)))
            .action(
                Button::new("bookmark-editor-save", "Save").variant(ButtonVariant::Primary).disabled(!ready || busy).on_click(
                    move |_, _, cx| {
                        if let Some(request) = request.clone() {
                            bookmarks::change(&save_data, &save_model, request, cx);
                        }
                    },
                ),
            )
            .child(labelled("Name", &self.name_field))
            .when(!folder, |d| d.child(labelled("Address", &self.address_field)))
            .children(error.map(|e| notice("bookmark-editor-error", NoticeTone::Error, e, window, cx)))
            .into_any_element()
    }

    /// Return in the editor's fields saves, once it can.
    pub fn on_editor(&mut self, model: &Model, event: &FieldEvent, cx: &mut App) {
        match event {
            FieldEvent::Changed => self.data.update(cx, |_, cx| cx.notify()),
            FieldEvent::Cancel => cancel(&self.data, cx),
            FieldEvent::Submit => {
                let editing = self.data.read(cx).folders.editing.clone();
                if let Some(request) = saves(self, editing, cx) {
                    bookmarks::change(&self.data, model, request, cx);
                }
            }
            _ => {}
        }
    }
}

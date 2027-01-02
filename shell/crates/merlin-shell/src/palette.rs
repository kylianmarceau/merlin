//! Merlin's command bar (`:` and Command-K, `palette/CommandMenu.tsx`):
//! tabs, workspaces and commands from the native controller, in the same
//! place and size as every other centred pop-up. And Run a Command
//! (`palette/CommandDialog.tsx`): one Merlin command typed in, as from the
//! app menu, in the same place.

use std::sync::Arc;

use gpui::{AnyElement, App, AppContext as _, Context, Entity, Focusable, Window, div, prelude::*};
use merlin_protocol::vocabulary::PaletteKey;
use merlin_protocol::{Call, CommandPalette, PaletteRow, Snapshot};
use merlin_state::store::Panel;
use merlin_state::surfaces::overlays;
use merlin_theme::Role;
use merlin_theme::chrome::panel_theme;
use merlin_theme::tokens::{geometry, space};
use merlin_ui::feedback::Refusals;
use merlin_ui::field::{FieldEvent, FieldKey, TextField};
use merlin_ui::highlight::use_highlight;
use merlin_ui::overlay::{CenteredPopup, PopupRow, popup_field, popup_footer, popup_hint, popup_list, popup_progress};
use merlin_ui::results::{Stand, use_results};
use merlin_ui::rows::selection_scroll;
use merlin_ui::rule::KeyCap;
use merlin_ui::style::{pt, text, theme};

use crate::model::WindowModel;

/// The command bar's field, the text typed into it that the controller
/// hasn't echoed yet, and Run a Command's field.
pub struct Palette {
    pub field: Entity<TextField>,
    pub command: Entity<TextField>,
    /// What the field was last filled for: the prompt and placeholder.
    shown: Option<(String, String)>,
    /// The controller's text last seen, and typing it hasn't echoed yet:
    /// an answer can arrive before the echo, and older results never
    /// replace typing.
    echoed: String,
    draft: Option<String>,
    refusals: Refusals,
    command_open: bool,
    /// The browser's state as the command bar last showed it, to draw while
    /// it leaves: the controller has dropped its rows by then.
    last: Option<Arc<Snapshot>>,
}

impl std::fmt::Debug for Palette {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Palette").field("shown", &self.shown).field("draft", &self.draft).finish_non_exhaustive()
    }
}

impl Palette {
    pub fn new(cx: &mut App) -> Self {
        let field = cx.new(|cx| TextField::new("", cx).with_label("Search commands").handing_keys().on_glass());
        let command = cx.new(|cx| {
            TextField::new("Run a command, for example: workspace open research", cx).with_label("Merlin command").on_glass()
        });
        Self {
            field,
            command,
            shown: None,
            echoed: String::new(),
            draft: None,
            refusals: Refusals::default(),
            command_open: false,
            last: None,
        }
    }

    /// The command bar, while the controller shows it and no browser
    /// question comes first; else Run a Command, while its panel is open.
    pub fn render<T>(&mut self, model: &Entity<WindowModel>, window: &mut Window, cx: &mut Context<T>) -> Option<AnyElement> {
        let (palette, command) = {
            let model = model.read(cx);
            let state = model.state();
            match model.snapshot() {
                Some(snapshot) => {
                    let shown = overlays(snapshot, state.panel, state.popover, state.revealed_prompt_id.as_deref());
                    let palette = shown.palette.then(|| snapshot.clone());
                    (palette, shown.panel == Some(Panel::Command))
                }
                None => (None, false),
            }
        };
        let height = f32::from(window.viewport_size().height);
        let palette = palette.filter(|s| s.modal.palette.is_some());
        let command = command && palette.is_none();
        // Both are asked every frame, so each sees itself open and close.
        let menu_progress = popup_progress("palette", palette.is_some(), window, cx);
        let command_progress = popup_progress("command-dialog", command, window, cx);
        if let Some((snapshot, progress)) = palette.zip(menu_progress) {
            self.command_open = false;
            let menu = snapshot.modal.palette.as_ref().map(|palette| {
                self.follow(palette, window, cx);
                self.menu(model, palette, snapshot.revision, true, progress, height, window, cx)
            });
            self.last = Some(snapshot);
            return menu;
        }
        self.shown = None;
        self.refusals.see(None);
        if !command {
            self.command_open = false;
            // One on its way out, as it last looked.
            if let Some(progress) = menu_progress {
                let last = self.last.clone()?;
                let palette = last.modal.palette.as_ref()?;
                return Some(self.menu(model, palette, last.revision, false, progress, height, window, cx));
            }
            self.last = None;
            return command_progress.map(|progress| self.run_a_command(model, false, progress, height, window, cx));
        }
        self.last = None;
        if !self.command_open {
            self.command_open = true;
            self.command.update(cx, |field, cx| field.set_text("", cx));
            let focus = self.command.focus_handle(cx);
            window.focus(&focus, cx);
        }
        command_progress.map(|progress| self.run_a_command(model, true, progress, height, window, cx))
    }

    fn run_a_command(
        &self,
        model: &Entity<WindowModel>,
        open: bool,
        progress: f64,
        height: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let theme = panel_theme(&theme(cx));
        let close = model.clone();
        CenteredPopup::new("command-dialog", "Run a Command", height, move |_, cx| {
            close.update(cx, |model, cx| model.close_panel(cx));
        })
        .moving(open, progress)
        .child(popup_field(&self.command, open, "command", None, &theme, window, cx))
        .child(popup_footer("Run", Vec::new(), &theme))
        .into_any_element()
    }

    /// Brings the open command bar's field up to the controller's text.
    fn follow(&mut self, palette: &CommandPalette, window: &mut Window, cx: &mut App) {
        let key = (palette.prompt.clone(), palette.placeholder.clone());
        if self.shown.as_ref() != Some(&key) {
            // A new prompt starts from the controller's text.
            let fresh = self.shown.is_none();
            self.shown = Some(key);
            self.draft = None;
            self.echoed = palette.text.clone();
            let shown_text = palette.text.clone();
            self.field.update(cx, |field, cx| {
                field.set_hint(
                    if palette.placeholder.is_empty() { palette.prompt.clone() } else { palette.placeholder.clone() },
                    "Search commands",
                    cx,
                );
                field.set_text_at_end(shown_text, cx);
            });
            if fresh {
                let focus = self.field.focus_handle(cx);
                window.focus(&focus, cx);
            }
        } else if self.echoed != palette.text {
            self.echoed = palette.text.clone();
            if self.draft.as_deref() == Some(palette.text.as_str()) {
                self.draft = None;
            } else if self.draft.is_none() {
                let shown_text = palette.text.clone();
                self.field.update(cx, |field, cx| field.set_text_at_end(shown_text, cx));
            }
        }
        // A command it doesn't know, or one that failed, shakes the bar.
        self.refusals.see(Some(palette.error.as_str()));
    }

    /// The command bar with `palette`: `open`, or on its way out as it last
    /// looked.
    #[allow(clippy::too_many_arguments, reason = "the bar's facts, each read once")]
    fn menu(
        &self,
        model: &Entity<WindowModel>,
        palette: &CommandPalette,
        revision: f64,
        open: bool,
        progress: f64,
        height: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let selected = palette.selected.max(0.0) as usize;
        let list = selection_scroll("palette-selection", (selected < palette.rows.len()).then_some(selected), window, cx);
        let highlight = use_highlight("palette-highlight", Some(&list), window, cx).at_once();
        let theme = panel_theme(&theme(cx));
        // A command is known by what it says it is.
        let key = |row: &PaletteRow| (row.title.clone(), row.detail.clone());
        let step = geometry::PALETTE_ROW + geometry::HAIRLINE;
        let results = use_results("palette-results", Some(&palette.rows), key, step, Some(selected), window, cx);
        let drawn = |id: (&'static str, usize), row: &PaletteRow, stand: Stand, lit: bool| {
            let chooser = model.clone();
            let mut item = PopupRow::new(id, row.title.clone(), lit, move |_, _, cx| {
                chooser.update(cx, |model, cx| {
                    model.run(Call::ModalPaletteSelect { index: id.1 as i64, revision }, cx);
                });
            })
            .stand(stand)
            .highlight(&highlight);
            if !row.detail.is_empty() {
                item = item.detail(row.detail.clone());
            }
            if !row.keys.is_empty() {
                item = item.keys(row.keys.clone());
            }
            div().flex_none().pl(pt(row.indent.clamp(0.0, 5.0) as f32 * space::MD)).child(item).into_any_element()
        };
        let gone = results.gone().iter().enumerate();
        let gone = gone.map(|(index, (row, stand))| drawn(("palette-gone", index), row, *stand, false)).collect();
        let rows = palette.rows.iter().enumerate();
        let rows = rows.map(|(index, row)| drawn(("palette-row", index), row, results.stand(index), index == selected));
        let mut rows = results.list(rows.collect(), gone);
        let status = if palette.status.is_empty() { "No matching commands".to_owned() } else { palette.status.clone() };
        // The error already says why the list is empty; the same words twice read as a glitch.
        let empty = (palette.rows.is_empty() && status != palette.error).then(|| {
            div().flex_none().p(pt(space::MD)).child(text(
                status,
                merlin_ui::style::TextVariant::Body,
                Some(Role::TextSecondary),
                &theme,
            ))
        });
        let error = (!palette.error.is_empty()).then(|| {
            div()
                .id("palette-error")
                .max_h(pt(geometry::PALETTE_INPUT))
                .overflow_y_scroll()
                .px(pt(space::LG + space::XS))
                .pt(pt(space::MD))
                .child(text(palette.error.clone(), merlin_ui::style::TextVariant::Body, Some(Role::TextDanger), &theme))
        });
        let trailing = (!palette.prompt.is_empty() && !palette.placeholder.is_empty())
            .then(|| KeyCap(palette.prompt.clone().into()).into_any_element());
        let move_hint = (!palette.rows.is_empty()).then(|| popup_hint("↑↓", "Move".into(), &theme).into_any_element());
        rows.extend(empty.map(IntoElement::into_any_element));
        let cancel = model.clone();
        let label = if palette.prompt.is_empty() { "Commands".to_owned() } else { palette.prompt.clone() };
        CenteredPopup::new("palette", label, height, move |_, cx| {
            cancel.update(cx, |model, cx| {
                model.run(Call::ModalPaletteKey { key: PaletteKey::Cancel }, cx);
            });
        })
        .moving(open, progress)
        .shake(self.refusals.count)
        .child(popup_field(&self.field, open, "magnifyingglass", trailing, &theme, window, cx))
        .children(error)
        .child(popup_list("palette-list", &list, &highlight, geometry::HAIRLINE, false, rows, window, cx))
        .child(popup_footer("Open", move_hint.into_iter().collect(), &theme))
        .into_any_element()
    }

    /// The command bar's keys go to the controller, as does its text.
    pub fn on_field_event(&mut self, model: &Entity<WindowModel>, event: &FieldEvent, cx: &mut App) {
        let key = match event {
            FieldEvent::Changed => {
                let typed = self.field.read(cx).text().to_owned();
                self.draft = Some(typed.clone());
                let result = model.read(cx).engine().call(&Call::ModalPaletteText { text: typed });
                if let Err(error) = result {
                    self.draft = None;
                    model.update(cx, |model, cx| model.fail(error.0, cx));
                }
                return;
            }
            FieldEvent::Key(FieldKey::Down) => PaletteKey::Next,
            FieldEvent::Key(FieldKey::Up) => PaletteKey::Previous,
            FieldEvent::Submit => PaletteKey::Accept,
            FieldEvent::Cancel => PaletteKey::Cancel,
            _ => return,
        };
        model.update(cx, |model, cx| {
            model.run(Call::ModalPaletteKey { key }, cx);
        });
    }

    /// Run a Command: Return runs the command and closes on success.
    pub fn on_command_event(&mut self, model: &Entity<WindowModel>, event: &FieldEvent, cx: &mut App) {
        match event {
            FieldEvent::Submit => {
                let typed = self.command.read(cx).text().to_owned();
                if typed.trim().is_empty() {
                    return;
                }
                model.update(cx, |model, cx| {
                    if model.run(Call::ModalCommand { text: typed }, cx) {
                        model.close_panel(cx);
                    }
                });
            }
            FieldEvent::Cancel => model.update(cx, |model, cx| model.close_panel(cx)),
            _ => {}
        }
    }
}

impl WindowModel {
    /// Closes the open panel; one opened from the menu bar gives the
    /// keyboard back to the page, as it has no control in the window to
    /// go back to.
    pub fn close_panel(&mut self, cx: &mut Context<Self>) {
        let back = self.state().return_to_page;
        self.update_state(cx, |state| {
            state.panel = None;
            state.return_to_page = false;
        });
        if back {
            // Quiet: nothing asked for it.
            let _ = self.engine().call(&Call::PageFocus {});
        }
    }
}

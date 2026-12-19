//! Merlin's command bar (`:` and Command-K, `palette/CommandMenu.tsx`):
//! tabs, workspaces and commands from the native controller, in the same
//! place and size as every other centred pop-up. And Run a Command
//! (`palette/CommandDialog.tsx`): one Merlin command typed in, as from the
//! app menu, in the same place.

use gpui::{AnyElement, App, AppContext as _, Context, Entity, Focusable, Window, div, prelude::*};
use merlin_protocol::vocabulary::PaletteKey;
use merlin_protocol::{Call, CommandPalette};
use merlin_state::store::Panel;
use merlin_state::surfaces::overlays;
use merlin_theme::Role;
use merlin_theme::tokens::{geometry, space};
use merlin_ui::feedback::Refusals;
use merlin_ui::field::{FieldEvent, FieldKey, TextField};
use merlin_ui::overlay::{CenteredPopup, PopupRow, popup_field, popup_footer, popup_hint};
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
}

impl std::fmt::Debug for Palette {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Palette").field("shown", &self.shown).field("draft", &self.draft).finish_non_exhaustive()
    }
}

impl Palette {
    pub fn new(cx: &mut App) -> Self {
        let field = cx.new(|cx| TextField::new("", cx).with_label("Search commands").handing_keys());
        let command =
            cx.new(|cx| TextField::new("Run a command, for example: workspace open research", cx).with_label("Merlin command"));
        Self {
            field,
            command,
            shown: None,
            echoed: String::new(),
            draft: None,
            refusals: Refusals::default(),
            command_open: false,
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
        if let Some(palette) = palette.as_ref().and_then(|s| s.modal.palette.as_ref()) {
            self.command_open = false;
            return Some(self.menu(model, palette, height, window, cx));
        }
        self.shown = None;
        self.refusals.see(None);
        if !command {
            self.command_open = false;
            return None;
        }
        if !self.command_open {
            self.command_open = true;
            self.command.update(cx, |field, cx| field.set_text("", cx));
            let focus = self.command.focus_handle(cx);
            window.focus(&focus, cx);
        }
        let theme = theme(cx);
        let close = model.clone();
        Some(
            CenteredPopup::new("command-dialog", "Run a Command", height, move |_, cx| {
                close.update(cx, |model, cx| model.close_panel(cx));
            })
            .child(popup_field(&self.command, "command", None, &theme, window, cx))
            .child(popup_footer("Run", Vec::new(), &theme))
            .into_any_element(),
        )
    }

    fn menu<T>(
        &mut self,
        model: &Entity<WindowModel>,
        palette: &CommandPalette,
        height: f32,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> AnyElement {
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
        let selected = palette.selected.max(0.0) as usize;
        let list = selection_scroll("palette-selection", (selected < palette.rows.len()).then_some(selected), window, cx);
        let theme = theme(cx);
        let revision = model.read(cx).snapshot().map_or(0.0, |s| s.revision);
        let rows: Vec<AnyElement> = palette
            .rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let chooser = model.clone();
                let mut item = PopupRow::new(("palette-row", index), row.title.clone(), index == selected, move |_, _, cx| {
                    chooser.update(cx, |model, cx| {
                        model.run(Call::ModalPaletteSelect { index: index as i64, revision }, cx);
                    });
                });
                if !row.detail.is_empty() {
                    item = item.detail(row.detail.clone());
                }
                if !row.keys.is_empty() {
                    item = item.keys(row.keys.clone());
                }
                div().flex_none().pl(pt(row.indent.clamp(0.0, 5.0) as f32 * space::MD)).child(item).into_any_element()
            })
            .collect();
        let status = if palette.status.is_empty() { "No matching commands".to_owned() } else { palette.status.clone() };
        // The error already says why the list is empty; the same words twice read as a glitch.
        let empty = (palette.rows.is_empty() && status != palette.error).then(|| {
            div().p(pt(space::MD)).child(text(status, merlin_ui::style::TextVariant::Body, Some(Role::TextSecondary), &theme))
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
        let cancel = model.clone();
        let label = if palette.prompt.is_empty() { "Commands".to_owned() } else { palette.prompt.clone() };
        CenteredPopup::new("palette", label, height, move |_, cx| {
            cancel.update(cx, |model, cx| {
                model.run(Call::ModalPaletteKey { key: PaletteKey::Cancel }, cx);
            });
        })
        .shake(self.refusals.count)
        .child(popup_field(&self.field, "magnifyingglass", trailing, &theme, window, cx))
        .children(error)
        .child(
            div()
                .id("palette-list")
                .track_scroll(&list)
                .min_h_0()
                .overflow_y_scroll()
                .max_h(pt(geometry::POPUP_LIST))
                .p(pt(space::SM))
                .flex()
                .flex_col()
                .gap(pt(geometry::HAIRLINE))
                .children(rows)
                .children(empty),
        )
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

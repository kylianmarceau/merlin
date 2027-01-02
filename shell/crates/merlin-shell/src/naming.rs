//! Naming a new tab group or renaming one, giving a tab a name of its own
//! (Rename Tab, as in Ardia), naming a favourite folder, and naming a new
//! space or renaming one (`tabs/GroupNameDialog.tsx`): in the same place as
//! the command menu. A tab left without a name shows its page's title
//! again, and a folder its count.

use std::time::Instant;

use gpui::{AnyElement, App, AppContext as _, Context, Entity, Focusable, IntoElement, ParentElement, Styled, Window, div};
use merlin_protocol::{Call, Request};
use merlin_state::favourite_folders::rename_folder;
use merlin_state::naming::{Mistake, mistake, naming};
use merlin_state::spaces::{clean_name, next_name};
use merlin_state::store::GroupDialog;
use merlin_state::tab_looks::TabLook;
use merlin_theme::Role;
use merlin_theme::chrome::panel_theme;
use merlin_theme::motion::telling;
use merlin_theme::tokens::space;
use merlin_ui::controls::Toggle;
use merlin_ui::field::{FieldEvent, FieldKey, TextField};
use merlin_ui::glyph::{tick, tick_at};
use merlin_ui::icon::IconSize;
use merlin_ui::mistake::{Wrong, mistake as mistake_line, typed};
use merlin_ui::overlay::{CenteredPopup, popup_field, popup_footer, popup_hint, popup_progress};
use merlin_ui::style::{Space, TextVariant, pt, text, theme};

use crate::model::WindowModel;
use crate::prefs;

/// What came of the name that was given.
#[derive(Debug, Default)]
enum Reply {
    #[default]
    None,
    Wrong(Mistake),
    /// A name that is free types itself in over the one that isn't.
    Typing {
        over: String,
        name: String,
        since: Instant,
    },
    Taken(Instant),
}

/// The dialog's field and what it was last filled for.
pub struct Naming {
    pub field: Entity<TextField>,
    key: Option<String>,
    /// Refusals so far: each one shakes the pop-up.
    refusals: usize,
    reply: Entity<Reply>,
    /// What it last showed, to draw while it leaves.
    last: Option<merlin_state::naming::Naming>,
}

impl std::fmt::Debug for Naming {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Naming").field("key", &self.key).finish_non_exhaustive()
    }
}

impl Naming {
    pub fn new(cx: &mut App) -> Self {
        let field = cx.new(|cx| TextField::new("", cx).handing_keys().on_glass());
        Self { field, key: None, refusals: 0, reply: cx.new(|_| Reply::None), last: None }
    }

    /// The dialog over the window, if one is open.
    pub fn render<T>(&mut self, model: &Entity<WindowModel>, window: &mut Window, cx: &mut Context<T>) -> Option<AnyElement> {
        let dialog = model.read(cx).state().group_dialog.clone();
        let asked = dialog.is_some();
        let shown = dialog.and_then(|dialog| {
            let prefs = prefs::get(cx);
            let (folders, _) = model.read(cx).folders(cx);
            naming(&dialog, model.read(cx).snapshot().map(|s| &**s), &prefs.spaces, &folders)
        });
        let progress = popup_progress("naming", shown.is_some(), window, cx);
        let Some(shown) = shown else {
            self.key = None;
            if asked {
                model.update(cx, |model, cx| model.close_group_dialog(cx));
            }
            let Some(progress) = progress else {
                self.last = None;
                return None;
            };
            return self.last.as_ref().map(|last| self.draw(last, false, progress, model, window, cx));
        };
        if self.key.as_deref() != Some(shown.key.as_str()) {
            self.key = Some(shown.key.clone());
            self.refusals = 0;
            self.reply.update(cx, |reply, _| *reply = Reply::None);
            let (name, label, placeholder) = (shown.name.clone(), shown.label, shown.placeholder.clone());
            self.field.update(cx, |field, cx| {
                field.set_hint(placeholder, label, cx);
                field.set_text(name, cx);
                field.set_refused(false, cx);
                field.set_editable(true, cx);
            });
            let focus = self.field.focus_handle(cx);
            window.focus(&focus, cx);
        }
        self.take_free_name(model, window, cx);
        let popup = progress.map(|progress| self.draw(&shown, true, progress, model, window, cx));
        self.last = Some(shown);
        popup
    }

    /// A name that was free types itself in and is taken, and the panel
    /// closes once its tick has been seen.
    fn take_free_name(&self, model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) {
        let now = Instant::now();
        let next = match self.reply.read(cx) {
            Reply::None | Reply::Wrong(_) => return,
            Reply::Taken(since) if now.duration_since(*since) < telling::mistake::CLOSES => None,
            Reply::Taken(_) => return model.update(cx, |model, cx| model.close_group_dialog(cx)),
            Reply::Typing { over, name, since } => {
                Some((typed(over, name, now.duration_since(*since), theme(cx).reduce_motion), name.clone()))
            }
        };
        window.request_animation_frame();
        let Some(((shown, whole), name)) = next else { return };
        self.field.update(cx, |field, cx| field.set_text_at_end(shown, cx));
        if whole {
            self.reply.update(cx, |reply, _| *reply = Reply::Taken(now));
            model.update(cx, |model, cx| model.submit_group_dialog(&name, true, cx));
        }
    }

    /// What is wrong with the name, with the one that is free on a button.
    fn wrong(&self, model: &Entity<WindowModel>, cx: &App) -> Option<Wrong> {
        let Reply::Wrong(mistake) = self.reply.read(cx) else { return None };
        let wrong = Wrong::new(mistake.says);
        let Some(free) = mistake.free.clone() else { return Some(wrong) };
        let (reply, field, model) = (self.reply.clone(), self.field.clone(), model.clone());
        Some(wrong.instead(free.clone(), move |_, cx| {
            let over = field.read(cx).text().trim().to_owned();
            field.update(cx, |field, cx| {
                field.set_refused(false, cx);
                field.set_editable(false, cx);
            });
            reply.update(cx, |reply, _| *reply = Reply::Typing { over, name: free.clone(), since: Instant::now() });
            model.update(cx, |_, cx| cx.notify());
        }))
    }

    /// The dialog showing `shown`: `open`, or on its way out as it last looked.
    fn draw(
        &self,
        shown: &merlin_state::naming::Naming,
        open: bool,
        progress: f64,
        model: &Entity<WindowModel>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let theme = panel_theme(&theme(cx));
        let height = f32::from(window.viewport_size().height);
        let close = model.clone();
        let own = shown.own_data;
        let toggle = model.clone();
        let choice = own.map(|own| {
            let flip = toggle.clone();
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(Space::Md.value()))
                .px(pt(Space::Lg.value() + Space::Xs.value()))
                .py(pt(Space::Sm.value()))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(pt(Space::Hair.value()))
                        .child(text("Keep its own data", TextVariant::Body, None, &theme).truncate())
                        .child(
                            text(
                                if own {
                                    "Logged out everywhere, with its own history, passwords, bookmarks and extensions."
                                } else {
                                    "Shares logins, history and bookmarks with the space showing."
                                },
                                TextVariant::Caption,
                                Some(Role::TextSecondary),
                                &theme,
                            )
                            .line_clamp(2),
                        ),
                )
                .child(Toggle::new("naming-own-data", "Keep its own data", own).on_change(move |_, _, cx| {
                    flip.update(cx, |model, cx| model.flip_own_data(cx));
                }))
        });
        let extra = own.map(|_| vec![popup_hint("⇥", "Own Data".into(), &theme).into_any_element()]).unwrap_or_default();
        let taken = match self.reply.read(cx) {
            Reply::Taken(since) => Some(tick_at(since.elapsed(), theme.reduce_motion).0),
            _ => None,
        };
        let taken = taken.map(|drawn| tick(drawn, IconSize::Regular, Role::TextPrimary, &theme).into_any_element());
        let wrong = self.wrong(model, cx);
        let wrong = mistake_line("naming-mistake", wrong, space::LG + space::XS, &theme, window, cx);
        CenteredPopup::new("naming", shown.label, height, move |_, cx| {
            close.update(cx, |model, cx| model.close_group_dialog(cx));
        })
        .moving(open, progress)
        .shake(self.refusals)
        .child(popup_field(&self.field, open, shown.icon, taken, &theme, window, cx))
        .children(wrong)
        .children(choice)
        .child(popup_footer(shown.accept, extra, &theme))
        .into_any_element()
    }

    /// What the field says: Return submits, Escape closes, and Tab flips a
    /// new space's data.
    pub fn on_event(&mut self, model: &Entity<WindowModel>, event: &FieldEvent, cx: &mut App) {
        match event {
            FieldEvent::Submit => {
                if matches!(self.reply.read(cx), Reply::Typing { .. } | Reply::Taken(_)) {
                    return;
                }
                let name = self.field.read(cx).text().to_owned();
                let Some(dialog) = model.read(cx).state().group_dialog.clone() else { return };
                let groups = model.read(cx).snapshot().and_then(|s| s.groups.clone()).unwrap_or_default();
                if let Some(mistake) = mistake(&dialog, &name, &groups) {
                    self.refusals += 1;
                    self.reply.update(cx, |reply, _| *reply = Reply::Wrong(mistake));
                    self.field.update(cx, |field, cx| field.set_refused(true, cx));
                    model.update(cx, |_, cx| cx.notify());
                    return;
                }
                model.update(cx, |model, cx| model.submit_group_dialog(&name, false, cx));
            }
            // It is being put right.
            FieldEvent::Changed if matches!(self.reply.read(cx), Reply::Wrong(_)) => {
                self.reply.update(cx, |reply, _| *reply = Reply::None);
                self.field.update(cx, |field, cx| field.set_refused(false, cx));
                model.update(cx, |_, cx| cx.notify());
            }
            FieldEvent::Cancel => model.update(cx, |model, cx| model.close_group_dialog(cx)),
            FieldEvent::Key(FieldKey::Tab) => model.update(cx, |model, cx| model.flip_own_data(cx)),
            _ => {}
        }
    }
}

impl WindowModel {
    /// Opens the naming dialog, closing any panel or popover.
    pub fn name_group(&mut self, dialog: GroupDialog, cx: &mut Context<Self>) {
        self.update_state(cx, |state| {
            state.group_dialog = Some(dialog);
            state.panel = None;
            state.popover = None;
        });
    }

    pub fn close_group_dialog(&mut self, cx: &mut Context<Self>) {
        self.update_state(cx, |state| state.group_dialog = None);
    }

    /// A new space keeps its own data, or shares the space showing's.
    fn flip_own_data(&mut self, cx: &mut Context<Self>) {
        self.update_state(cx, |state| {
            if let Some(GroupDialog::NewSpace { own_data, .. }) = &mut state.group_dialog {
                *own_data = !*own_data;
            }
        });
    }

    /// The dialog's answer: names the new group, renames the group, tab,
    /// folder or space, or makes the space. Empty names are allowed for
    /// groups, tabs and folders. A group's dialog may stay a moment, to show
    /// that the name was taken.
    pub fn submit_group_dialog(&mut self, title: &str, stays: bool, cx: &mut Context<Self>) {
        let Some(dialog) = self.state().group_dialog.clone() else { return };
        let name = title.trim().to_owned();
        match dialog {
            GroupDialog::RenameTab { tab_id } => {
                self.set_tab_look(&tab_id, TabLook { name: Some(name), symbol: None }, cx);
                self.close_group_dialog(cx);
            }
            GroupDialog::RenameFolder { folder_id } => {
                let (folders, session) = self.folders(cx);
                prefs::set_favourite_folders(cx, rename_folder(&folders, &folder_id, &name), session.as_deref());
                self.close_group_dialog(cx);
            }
            GroupDialog::NewSpace { theme, own_data } => {
                self.close_group_dialog(cx);
                if !own_data {
                    self.with_spaces(cx, |manager, facts| manager.create(facts, Some(&name), theme, None));
                    return;
                }
                // Data of its own first, as Arc's New Space makes a profile.
                let named =
                    Some(clean_name(&name)).filter(|n| !n.is_empty()).unwrap_or_else(|| next_name(&prefs::get(cx).spaces));
                let answer = self.engine().request(&Request::SpacesNewData { name: named.clone() }, cx);
                cx.spawn(async move |this, cx| {
                    let answer = answer.await;
                    let _ = this.update(cx, |model, cx| match answer {
                        Ok(merlin_protocol::Answer::SpaceData(data)) => {
                            model.with_spaces(cx, |manager, facts| manager.create(facts, Some(&named), theme, Some(data)));
                        }
                        Ok(other) => model.fail(format!("spaces.newData answered {other:?}"), cx),
                        Err(error) => model.fail(error.0, cx),
                    });
                })
                .detach();
            }
            GroupDialog::RenameSpace { space_id } => {
                self.close_group_dialog(cx);
                if !name.is_empty() {
                    self.with_spaces(cx, |manager, facts| manager.rename(facts, &space_id, &name));
                }
            }
            GroupDialog::New { tab_id } => {
                if self.run(Call::TabsGroup { tab_id, group_id: None, title: Some(name) }, cx) && !stays {
                    self.close_group_dialog(cx);
                }
            }
            GroupDialog::Rename { group_id } => {
                if self.run(Call::GroupsUpdate { group_id, title: Some(name), color: None, collapsed: None }, cx) && !stays {
                    self.close_group_dialog(cx);
                }
            }
        }
    }
}

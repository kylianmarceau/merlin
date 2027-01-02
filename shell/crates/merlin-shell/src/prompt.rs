//! The browser's current question (`site/PromptOverlay.tsx`,
//! `site/PromptBody.tsx`). Site questions (permissions, passwords,
//! translation, site information) open beside the address and leave the
//! page usable, and close like any popover, on Escape or a press outside
//! them (on the page too), with their quiet answer: Done, or Not now. Page
//! and window questions are dialogs, removed only by an answer or by
//! Chromium withdrawing the question.
//!
//! Each question starts afresh: typed input and a pending answer never
//! carry into the next. Answers are ignored for its first moments, as in
//! Chromium, so a stray click cannot grant a permission. A sign-in asks
//! for a name and a password; when the site refused the last one it
//! arrives shaking, as a refused field does.
//!
//! A question about a permission leads with what it is about, on a disc
//! that acts it out, and reads as one sentence. Allowing draws a tick on the
//! disc and blocking strikes it out; then the question folds and the disc
//! flies to the page controls, where the answer can be changed. Any other
//! answer just folds the question.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use gpui::{AnyElement, App, AppContext as _, Context, Entity, Focusable, SharedString, Task, Window, div, prelude::*};
use merlin_protocol::types::HiddenBlock;
use merlin_protocol::vocabulary::Security;
use merlin_protocol::{Call, Emphasis, Prompt, PromptAnchor, PromptKind, Request};
use merlin_state::prompts::{asked_for, asker, light_dismiss_action, prompt_icon};
use merlin_state::store::{AnchorName, PopoverName};
use merlin_state::surfaces::{PromptAs, overlays};
use merlin_theme::chrome::panel_theme;
use merlin_theme::motion::{asking as motion, duration, presence};
use merlin_theme::tokens::{asking as shape, geometry, space};
use merlin_theme::{Role, Theme};
use merlin_ui::asking::{Said, disc, flown, use_beat};
use merlin_ui::button::{Button, ButtonSize, ButtonVariant, frame_probe};
use merlin_ui::controls::Checkbox;
use merlin_ui::dismiss::CloseReason;
use merlin_ui::feedback::shake;
use merlin_ui::field::{Field, FieldEvent, TextField};
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::mistake::{Wrong, mistake};
use merlin_ui::motion::use_knock;
use merlin_ui::overlay::{Dialog, DialogPlace, dialog_theme};
use merlin_ui::popover::{Frame, Placement, Popover, PopoverLook};
use merlin_ui::rows::{POPOVER_INSET, PopoverRow, menu_separator};
use merlin_ui::rule::KeyCap;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, lead_text, pt, text, theme};

use crate::model::WindowModel;
use crate::page_controls::under_the_toolbar;

/// Most a page's typed answer, or a password, may hold.
const MAX_TEXT: usize = 8192;
const MAX_SECRET: usize = 4096;
/// The site panel's answer that starts hiding parts of the page.
const HIDE: &str = "hide";
/// The title of a question that is all in its sentence; others say more, such
/// as that the site was blocked before.
const PLAIN: &str = "Site permission";

/// What an answer to a permission tells the site, if anything.
fn said(action: &str) -> Option<Said> {
    match action {
        "allow" | "once" => Some(Said::Yes),
        "deny" => Some(Said::No),
        _ => None,
    }
}

/// What the question's buttons share with the view.
#[derive(Debug, Default)]
struct Answering {
    /// The question it is for.
    id: String,
    shown_at: Option<Instant>,
    pending: bool,
    error: Option<String>,
    suppress: bool,
    /// What the site was told, and when.
    said: Option<(Said, Instant)>,
    /// What was hidden and is back on the page, by its selector.
    back: Vec<String>,
}

impl Answering {
    fn armed(&self) -> bool {
        self.shown_at.is_some_and(|at| at.elapsed() >= duration::PROMPT_ARM)
    }
}

/// A question and how it shows.
type Shown = (Prompt, PromptAs, Option<Frame>);

/// The last question, once it has been answered or withdrawn.
#[derive(Debug)]
struct Leaving {
    question: Shown,
    said: Option<(Said, Instant)>,
    /// When it folds back.
    at: Instant,
    /// Where its disc flies from and to, once it folds.
    flight: Option<(Frame, Frame)>,
}

impl Leaving {
    /// How long ago it folded, once it has.
    fn folded(&self, now: Instant) -> Option<std::time::Duration> {
        now.checked_duration_since(self.at)
    }

    /// Nothing of it is left.
    fn gone(&self, now: Instant) -> bool {
        let fold = match &self.question {
            (_, PromptAs::Dialog, _) => presence::DIALOG.exit,
            (prompt, ..) if prompt.kind == PromptKind::Permission => motion::PANEL.exit,
            _ => presence::POPOVER.exit,
        };
        let over = if self.flight.is_some() { fold.max(motion::FLIGHT) } else { fold };
        now >= self.at + duration::FRAME + over
    }
}

pub struct PromptView {
    pub input: Entity<TextField>,
    pub secret: Entity<TextField>,
    answering: Rc<RefCell<Answering>>,
    /// Refusals shown: a refused sign-in shakes once it has appeared.
    refusals: usize,
    /// It was refused, and nothing has been typed since.
    refused: bool,
    drawn: bool,
    showing: Option<Shown>,
    leaving: Option<Leaving>,
    /// Where the question's disc is in the window.
    disc: Rc<Cell<Option<Frame>>>,
    /// Redraws once answers are taken.
    arm: Option<Task<()>>,
}

impl std::fmt::Debug for PromptView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PromptView").field("answering", &self.answering).finish_non_exhaustive()
    }
}

fn frame_of(place: &merlin_state::geometry::Rect) -> Frame {
    Frame::new(place.x as f32, place.y as f32, place.width as f32, place.height as f32)
}

/// The current question and how it shows. A site question asked before
/// the toolbar is measured (or in a window without one) stays answerable
/// as a dialog.
fn current(model: &WindowModel) -> Option<Shown> {
    let state = model.state();
    let snapshot = model.snapshot()?;
    let (prompt, shown) = overlays(snapshot, state.panel, state.popover, state.revealed_prompt_id.as_deref()).prompt?;
    let anchor = state.anchors.get(&AnchorName::Site).or_else(|| state.anchors.get(&AnchorName::Address)).map(frame_of);
    let anchor = anchor.filter(|a| a.width > 0.0 && a.height > 0.0);
    let shown = if shown == PromptAs::Popover && anchor.is_none() { PromptAs::Dialog } else { shown };
    Some((prompt.clone(), shown, anchor))
}

/// Answers the question, unless it is too soon or an answer is on its way.
/// The browser's next snapshot removes it; a refusal shows under it.
/// Says whether the answer was taken.
fn answer(
    answering: &Rc<RefCell<Answering>>,
    model: &Entity<WindowModel>,
    prompt: &Prompt,
    action: &str,
    text: Option<String>,
    secret: Option<String>,
    cx: &mut App,
) -> bool {
    let suppress = {
        let mut state = answering.borrow_mut();
        if state.id != prompt.id || !state.armed() || state.pending {
            return false;
        }
        state.pending = true;
        state.error = None;
        prompt.can_suppress.unwrap_or(false).then_some(state.suppress)
    };
    let call = Call::PermissionsAnswer {
        prompt_id: prompt.id.clone(),
        action_id: action.to_owned(),
        text: prompt.input.as_ref().and(text),
        secret: prompt.secret.as_ref().and(secret),
        suppress,
    };
    // It may be taken back before the call returns: say what for first.
    if prompt.kind == PromptKind::Permission {
        answering.borrow_mut().said = said(action).map(|said| (said, Instant::now()));
    }
    let result = model.read(cx).engine().call(&call);
    let taken = result.is_ok();
    if let Err(error) = result {
        let mut state = answering.borrow_mut();
        state.pending = false;
        state.said = None;
        state.error = Some(error.0);
    }
    model.update(cx, |_, cx| cx.notify());
    taken
}

/// Puts back something hidden; its row goes once it is.
fn put_back(answering: &Rc<RefCell<Answering>>, model: &Entity<WindowModel>, prompt_id: &str, block: HiddenBlock, cx: &mut App) {
    let request = Request::AdblockPutBack { site: block.site, selector: block.selector.clone() };
    let answer = model.read(cx).engine().clone().request(&request, cx);
    let (answering, model, prompt_id) = (answering.clone(), model.clone(), prompt_id.to_owned());
    cx.spawn(async move |cx| {
        let answer = answer.await;
        let mut state = answering.borrow_mut();
        if state.id != prompt_id {
            return;
        }
        match answer {
            Ok(_) => state.back.push(block.selector),
            Err(error) => state.error = Some(error.0),
        }
        drop(state);
        model.update(cx, |_, cx| cx.notify());
    })
    .detach();
}

impl PromptView {
    pub fn new(cx: &mut App) -> Self {
        Self {
            input: cx.new(|cx| TextField::new("", cx)),
            secret: cx.new(|cx| TextField::new("", cx).secure()),
            answering: Rc::default(),
            refusals: 0,
            refused: false,
            drawn: false,
            showing: None,
            leaving: None,
            disc: Rc::default(),
            arm: None,
        }
    }

    /// Starts afresh for `prompt`: its default text, no password, nothing
    /// pending, and answers taken only after a moment.
    fn reset<T: 'static>(&mut self, prompt: &Prompt, window: &mut Window, cx: &mut Context<T>) {
        *self.answering.borrow_mut() =
            Answering { id: prompt.id.clone(), shown_at: Some(Instant::now()), ..Answering::default() };
        self.refusals = 0;
        self.refused = prompt.failed.unwrap_or(false);
        self.drawn = false;
        let (default, label) =
            prompt.input.as_ref().map_or((String::new(), String::new()), |i| (i.default_value.clone(), i.label.clone()));
        let secret_label = prompt.secret.as_ref().map(|s| s.label.clone()).unwrap_or_default();
        self.input.update(cx, |field, cx| {
            field.set_hint("", label, cx);
            field.set_text(default, cx);
            field.set_editable(true, cx);
        });
        self.secret.update(cx, |field, cx| {
            field.set_hint("", secret_label, cx);
            field.set_text("", cx);
            field.reveal(false, cx);
            field.set_editable(true, cx);
        });
        if prompt.input.is_some() {
            window.focus(&self.input.focus_handle(cx), cx);
        } else if prompt.secret.is_some() {
            window.focus(&self.secret.focus_handle(cx), cx);
        }
        self.arm = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(duration::PROMPT_ARM).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
    }

    /// The question that has just gone, while it still draws. It takes no
    /// presses from the moment it is answered.
    fn left(&mut self, shown: Option<&Shown>, model: &Entity<WindowModel>, reduce: bool, window: &Window, cx: &mut App) {
        if shown.is_some() {
            self.showing = shown.cloned();
            self.leaving = None;
            return;
        }
        let now = Instant::now();
        if let Some(question) = self.showing.take().filter(|_| !reduce) {
            let said = self.answering.borrow().said.filter(|_| question.1 == PromptAs::Popover);
            let at = said.map_or(now, |(_, since)| (since + motion::SAID).max(now));
            // The button keeps what was answered, where it can be changed.
            let button = model.read(cx).state().anchors.get(&AnchorName::Site).map(frame_of).filter(|_| said.is_some());
            let flight = self.disc.take().zip(button);
            if flight.is_some() {
                model.update(cx, |model, _| model.site_nods.lands(at + motion::FLIGHT));
            }
            self.leaving = Some(Leaving { question, said, at, flight });
        }
        self.leaving.take_if(|leaving| leaving.gone(now));
        if self.leaving.is_some() {
            window.request_animation_frame();
        }
    }

    /// The disc on its way to the button that keeps the answer.
    fn flying(&self, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let leaving = self.leaving.as_ref()?;
        let ((from, to), since) = (leaving.flight?, leaving.folded(Instant::now())?);
        let theme = panel_theme(&theme(cx));
        let symbol = SharedString::from(asked_for(&leaving.question.0.message).symbol);
        let said = leaving.said.map(|(said, at)| (said, at.elapsed()));
        let ((x, y), size, shown) = flown(from, to, since.as_secs_f64() / motion::FLIGHT.as_secs_f64());
        let half = shape::DISC / 2.0;
        let flying = div()
            .absolute()
            .left(pt(x - half))
            .top(pt(y - half))
            .scale(size)
            .opacity(shown)
            .child(disc(&symbol, None, said, &theme, window, cx));
        (shown > 0.0).then(|| flying.into_any_element())
    }

    /// The question's popover or dialog while it is visible. `toolbar` is how
    /// tall the toolbar is when the page controls' button is in it.
    pub fn render<T: 'static>(
        &mut self,
        model: &Entity<WindowModel>,
        toolbar: Option<f32>,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Vec<AnyElement> {
        let shown = current(model.read(cx));
        self.left(shown.as_ref(), model, theme(cx).reduce_motion, window, cx);
        match &shown {
            Some((prompt, ..)) if self.answering.borrow().id != prompt.id => self.reset(prompt, window, cx),
            None if !self.answering.borrow().id.is_empty() => {
                // A field of the question had the keys: they go back to the page.
                let focused = self.input.focus_handle(cx).is_focused(window) || self.secret.focus_handle(cx).is_focused(window);
                *self.answering.borrow_mut() = Answering::default();
                self.arm = None;
                self.secret.update(cx, |field, cx| {
                    field.set_text("", cx);
                    field.reveal(false, cx);
                });
                if focused {
                    let _ = model.read(cx).engine().call(&Call::PageFocus {});
                }
            }
            _ => {}
        }
        let bounds = {
            let size = model.read(cx).state().window_size;
            (size.0 as f32, size.1 as f32)
        };
        // From here on, the question as it draws.
        let asking = shown.is_some();
        let open = self.leaving.as_ref().is_none_or(|leaving| Instant::now() < leaving.at);
        let shown = shown.or_else(|| self.leaving.as_ref().map(|leaving| leaving.question.clone()));
        let popover_open = open && matches!(shown, Some((_, PromptAs::Popover, _)));
        let mut out = Vec::new();
        let current_popover = shown.as_ref().filter(|(_, as_, _)| *as_ == PromptAs::Popover);
        let anchor = current_popover.and_then(|(_, _, anchor)| *anchor);
        let dismissing = (self.answering.clone(), model.clone(), shown.as_ref().map(|(p, ..)| p.clone()));
        // What a site wants is asked where the page controls open, which keep
        // the answer.
        let asks = current_popover.is_some_and(|(prompt, ..)| prompt.kind == PromptKind::Permission);
        let under = toolbar.filter(|_| asks && anchor.is_some());
        let anchor = under.and_then(|toolbar| under_the_toolbar(model.read(cx), toolbar)).or(anchor);
        let mut popover = Popover::new(
            "prompt-popover",
            shown.as_ref().map_or("Request".to_owned(), |(prompt, ..)| match prompt.kind {
                PromptKind::Permission => format!("{} {}", asker(&prompt.origin), asked_for(&prompt.message).wants),
                _ => prompt.title.clone(),
            }),
            popover_open,
            anchor,
            bounds,
            move |reason, _, cx| {
                // Switching to another app leaves the question waiting.
                let (answering, model, prompt) = &dismissing;
                let Some(prompt) = prompt else { return };
                if reason == CloseReason::Blur {
                    return;
                }
                if let Some(quiet) = light_dismiss_action(prompt.actions.iter().map(|a| a.id.as_str())) {
                    answer(answering, model, prompt, quiet, None, None, cx);
                }
            },
        )
        .leaving(!asking)
        .width(geometry::POPOVER_WIDE);
        if asks {
            popover = popover
                .look(PopoverLook::Plain)
                .placement(Placement::BelowEnd)
                .corner_radius(shape::ROUND)
                .presence(motion::PANEL)
                .width(shape::PANEL);
        }
        if let Some((prompt, ..)) = current_popover {
            let (across, down) =
                if asks { (shape::INSET, shape::INSET - geometry::PANEL_ROW_INSET) } else { (POPOVER_INSET, space::SM) };
            popover = popover.child(
                div()
                    .px(pt(across))
                    .py(pt(down))
                    .flex()
                    .flex_col()
                    .gap(pt(space::MD))
                    .child(self.body(model, prompt, true, window, cx)),
            );
        }
        out.push(popover.into_any_element());
        let mut dialog = Dialog::new("prompt-dialog", "", false);
        if let Some((prompt, PromptAs::Dialog, _)) = &shown {
            let buttons = self.buttons(model, prompt, cx);
            let body = self.body(model, prompt, false, window, cx);
            let place = if prompt.anchor == Some(PromptAnchor::Page) { DialogPlace::Top } else { DialogPlace::Center };
            dialog =
                Dialog::new("prompt-dialog", prompt.title.clone(), open).bare(true).place(place).leaving(!asking).child(body);
            for button in buttons {
                dialog = dialog.action(button);
            }
        }
        out.push(dialog.into_any_element());
        out.extend(self.flying(window, cx));
        if !self.drawn && asking {
            self.drawn = true;
            if shown.as_ref().is_some_and(|(p, ..)| p.failed.unwrap_or(false)) {
                window.request_animation_frame();
            }
        }
        out
    }

    /// One button per answer; none takes a press until the question is armed.
    fn buttons<T>(&self, model: &Entity<WindowModel>, prompt: &Prompt, cx: &mut Context<T>) -> Vec<AnyElement> {
        let (armed, pending) = {
            let state = self.answering.borrow();
            (state.armed() && state.id == prompt.id, state.pending)
        };
        let leaving = self.leaving.as_ref().filter(|leaving| leaving.question.0.id == prompt.id);
        let resting = leaving.is_none() && (!armed || pending);
        let _ = cx;
        prompt
            .actions
            .iter()
            .filter(|action| action.id != HIDE)
            .map(|action| {
                let variant = match action.emphasis {
                    Emphasis::Primary => ButtonVariant::Primary,
                    Emphasis::Danger => ButtonVariant::Danger,
                    Emphasis::Normal => ButtonVariant::Secondary,
                };
                let (answering, model, prompt, id) = (self.answering.clone(), model.clone(), prompt.clone(), action.id.clone());
                let (input, secret) = (self.input.clone(), self.secret.clone());
                Button::new(gpui::ElementId::Name(format!("prompt-{}-{}", prompt.id, action.id).into()), action.label.clone())
                    .variant(variant)
                    .disabled(resting)
                    .stretch(prompt.kind == PromptKind::Permission)
                    .on_click(move |_, _, cx| {
                        let text = input.read(cx).text().to_owned();
                        let secret = secret.read(cx).text().to_owned();
                        answer(&answering, &model, &prompt, &id, Some(text), Some(secret), cx);
                    })
                    .into_any_element()
            })
            .collect()
    }

    /// What the person hid on this site, each with its way back, and the
    /// way to hide more.
    fn hiding(&self, model: &Entity<WindowModel>, prompt: &Prompt, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let hide = prompt.actions.iter().find(|action| action.id == HIDE);
        let back = self.answering.borrow().back.clone();
        let hidden: Vec<HiddenBlock> =
            prompt.hidden.iter().flatten().filter(|block| !back.contains(&block.selector)).cloned().collect();
        if hide.is_none() && hidden.is_empty() {
            return None;
        }
        let theme = panel_theme(&theme(cx));
        let rows: Vec<AnyElement> = hidden
            .into_iter()
            .enumerate()
            .map(|(index, block)| {
                let (answering, model, prompt_id) = (self.answering.clone(), model.clone(), prompt.id.clone());
                let label = SharedString::from(block.label.clone());
                div()
                    .h(pt(geometry::CONTROL_LARGE))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(pt(space::SM))
                    .child(text(label.clone(), TextVariant::Body, None, &theme).flex_1().min_w_0().truncate())
                    .child(
                        Button::new(
                            gpui::ElementId::Name(format!("prompt-put-back-{index}-{}", block.selector).into()),
                            "Put Back",
                        )
                        .size(ButtonSize::Small)
                        .on_click(move |_, _, cx| put_back(&answering, &model, &prompt_id, block.clone(), cx)),
                    )
                    .into_any_element()
            })
            .collect();
        let list = (!rows.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .child(text("Hidden by you", TextVariant::Label, Some(Role::TextSecondary), &theme).pb(pt(space::HAIR)))
                .child(div().id("prompt-hidden").max_h(pt(geometry::POPOVER / 2.0)).overflow_y_scroll().children(rows))
        });
        // The parts hidden are the last of what Restyle has, on the same pages.
        let restyle = hide.map(|_| {
            let (answering, press, prompt) = (self.answering.clone(), model.clone(), prompt.clone());
            let brush = icon("paintbrush", Role::IconSecondary, IconSize::Small, IconWeight::Medium, &theme, window, cx);
            div().mx(pt(-POPOVER_INSET)).child(PopoverRow::new("prompt-restyle", "Restyle…").leading(brush).on_click(
                move |_, _, cx| {
                    let quiet = light_dismiss_action(prompt.actions.iter().map(|a| a.id.as_str()));
                    if quiet.is_some_and(|quiet| answer(&answering, &press, &prompt, quiet, None, None, cx)) {
                        press.update(cx, |model, cx| model.toggle_popover(PopoverName::Restyle, cx));
                    }
                },
            ))
        });
        let more = hide.map(|action| {
            let (answering, press, prompt, id) = (self.answering.clone(), model.clone(), prompt.clone(), action.id.clone());
            let modal = model.read(cx).snapshot().is_none_or(|s| s.modal.modal_browsing != Some(false));
            let eye = icon("eye.slash", Role::IconSecondary, IconSize::Small, IconWeight::Medium, &theme, window, cx);
            // As wide as the panel, like a menu's items.
            div().mx(pt(-POPOVER_INSET)).child(
                PopoverRow::new("prompt-hide", action.label.clone())
                    .leading(eye)
                    .when(modal, |row| row.trailing(KeyCap("gz".into())))
                    .on_click(move |_, _, cx| {
                        answer(&answering, &press, &prompt, &id, None, None, cx);
                    }),
            )
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(pt(space::XS))
                .child(div().mx(pt(-POPOVER_INSET)).child(menu_separator(&theme)))
                .children(list)
                .child(div().flex().flex_col().children(restyle).children(more))
                .into_any_element(),
        )
    }

    /// What a site wants, as one sentence beside the disc that acts it out.
    fn asked(&self, prompt: &Prompt, glass: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
        let asked = asked_for(&prompt.message);
        let leaving = self.leaving.as_ref().filter(|leaving| leaving.question.0.id == prompt.id);
        let now = Instant::now();
        let said = self.answering.borrow().said.or_else(|| leaving?.said).map(|(said, at)| (said, now.duration_since(at)));
        let id = gpui::ElementId::Name(format!("prompt-acts-{}", prompt.id).into());
        let beat = use_beat(id, said.is_none() && leaving.is_none(), glass.reduce_motion, window, cx);
        // On its way to the button it isn't here.
        let flies = leaving.is_some_and(|leaving| leaving.flight.is_some() && leaving.folded(now).is_some());
        let place = self.disc.clone();
        let asks = disc(&asked.symbol.into(), beat, said, glass, window, cx);
        let sentence = lead_text(&asker(&prompt.origin), &format!(" {}", asked.wants), TextVariant::Callout, glass);
        let small = |words: String| text(words, TextVariant::Label, Some(Role::TextSecondary), glass).weight(Weight::Regular);
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(space::MD))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .when(flies, |disc| disc.opacity(0.0))
                    .child(asks)
                    .when(leaving.is_none(), |disc| disc.child(frame_probe(Rc::new(move |frame, _, _| place.set(Some(frame)))))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(pt(space::HAIR))
                    .children(
                        (prompt.title != PLAIN).then(|| text(prompt.title.clone(), TextVariant::CalloutStrong, None, glass)),
                    )
                    .child(sentence)
                    .children(asked.note.map(small)),
            )
            .into_any_element()
    }

    fn body<T>(
        &mut self,
        model: &Entity<WindowModel>,
        prompt: &Prompt,
        compact: bool,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> AnyElement {
        // Its words go straight on the glass, a popover's or a dialog's.
        let theme = if compact { panel_theme(&theme(cx)) } else { dialog_theme(cx) };
        let (pending, error, suppress) = {
            let state = self.answering.borrow();
            (state.pending, state.error.clone(), state.suppress)
        };
        let failed = prompt.failed.unwrap_or(false);
        if failed && self.refusals == 0 && self.drawn {
            self.refusals = 1;
        }
        let tone = match prompt.security {
            Some(Security::Dangerous) => Role::Danger,
            Some(Security::Insecure) => Role::Warning,
            _ => Role::IconSecondary,
        };
        // Site questions lead with what is asked; a page's own dialogs say who is asking first.
        let asked =
            matches!(prompt.kind, PromptKind::Permission | PromptKind::SignIn) || prompt.anchor == Some(PromptAnchor::Site);
        let asks = prompt.kind == PromptKind::Permission;
        let heading = if asks {
            self.asked(prompt, &theme, window, cx)
        } else if asked {
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(pt(space::MD))
                .child(div().flex_none().pt(pt(space::HAIR)).child(icon(
                    prompt_icon(prompt.into()),
                    tone,
                    IconSize::Regular,
                    IconWeight::Regular,
                    &theme,
                    window,
                    cx,
                )))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(pt(space::HAIR))
                        .child(text(prompt.title.clone(), TextVariant::CalloutStrong, None, &theme))
                        .child(
                            text(prompt.origin.clone(), TextVariant::Label, Some(Role::TextSecondary), &theme)
                                .weight(Weight::Regular)
                                .truncate(),
                        ),
                )
                .into_any_element()
        } else {
            // Chromium's page dialogs name themselves ("example.com says"); others give only the origin.
            let says = (!prompt.origin.is_empty()).then(|| {
                let origin =
                    if prompt.origin.ends_with(" says") { prompt.origin.clone() } else { format!("{} says", prompt.origin) };
                text(origin, TextVariant::Label, Some(Role::TextSecondary), &theme).weight(Weight::Regular).truncate()
            });
            div()
                .flex()
                .flex_col()
                .gap(pt(space::XS))
                .children(says)
                .child(text(prompt.title.clone(), TextVariant::Title, None, &theme))
                .into_any_element()
        };
        let height = model.read(cx).state().window_size.1 as f32;
        let most = (if compact { geometry::POPOVER / 2.0 } else { geometry::SHEET_HEIGHT / 2.0 }).min(height / 3.0);
        let message = (!prompt.message.is_empty() && !asks).then(|| {
            div()
                .id(gpui::ElementId::Name(format!("prompt-message-{}", prompt.id).into()))
                .max_h(pt(most))
                .overflow_y_scroll()
                .child(text(prompt.message.clone(), TextVariant::Body, Some(Role::TextSecondary), &theme))
        });
        self.input.update(cx, |field, cx| field.set_editable(!pending, cx));
        self.secret.update(cx, |field, cx| {
            field.set_editable(!pending, cx);
            if pending {
                field.reveal(false, cx);
            }
        });
        let labelled = |label: &str, field: &Entity<TextField>| {
            div()
                .flex()
                .flex_col()
                .gap(pt(space::XS))
                .child(text(label.to_owned(), TextVariant::Label, Some(Role::TextSecondary), &theme))
                .child(Field::new(field.clone()))
        };
        let fields = (prompt.input.is_some() || prompt.secret.is_some()).then(|| {
            let column = div()
                .flex()
                .flex_col()
                .gap(pt(space::MD))
                .children(prompt.input.as_ref().map(|i| labelled(&i.label, &self.input)))
                .children(prompt.secret.as_ref().map(|s| labelled(&s.label, &self.secret)));
            shake(
                gpui::ElementId::Name(format!("prompt-shake-{}", prompt.id).into()),
                self.refusals,
                Radius::Field.value(),
                column,
                window,
                cx,
            )
        });
        // It unfolds once the question has come, and goes as soon as
        // something else is typed.
        let refused = (self.refused && self.drawn).then(|| Wrong::new("That user name and password weren't accepted."));
        let refused = mistake("prompt-refused", refused, 0.0, &theme, window, cx);
        let checkbox = prompt.can_suppress.unwrap_or(false).then(|| {
            let label = if prompt.origin == "Merlin" { "Don't ask again" } else { "Don't let this page show more dialogs" };
            let (answering, model) = (self.answering.clone(), model.clone());
            Checkbox::new(gpui::ElementId::Name(format!("prompt-suppress-{}", prompt.id).into()), label, suppress)
                .disabled(pending)
                .on_change(move |value, _, cx| {
                    answering.borrow_mut().suppress = value;
                    model.update(cx, |_, cx| cx.notify());
                })
        });
        let error = error.map(|e| text(e, TextVariant::Body, Some(Role::TextDanger), &theme));
        let hiding = self.hiding(model, prompt, window, cx);
        let buttons = compact.then(|| {
            let row = div().flex().flex_row().flex_wrap().justify_end().pt(pt(space::HAIR));
            let buttons = self.buttons(model, prompt, cx);
            if !asks {
                return row.gap(pt(space::SM)).children(buttons);
            }
            // Two to a row, and each as wide as it can be.
            let half =
                |button| div().flex().flex_col().flex_grow(1.0).flex_shrink(1.0).flex_basis(gpui::relative(0.4)).child(button);
            row.gap(pt(shape::BUTTONS_GAP)).children(buttons.into_iter().map(half))
        });
        div()
            .flex_none()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(pt(Space::Md.value()))
            .child(heading)
            .children(message)
            .children(fields.map(|fields| div().child(fields).children(refused)))
            .children(checkbox)
            .children(hiding)
            .children(error)
            .children(buttons)
            .into_any_element()
    }

    /// What the typed answer's field says: each change goes to the browser,
    /// and Return moves on to the password or answers.
    pub fn on_input_event(&mut self, model: &Entity<WindowModel>, event: &FieldEvent, window: &mut Window, cx: &mut App) {
        let Some((prompt, shown, _)) = current(model.read(cx)) else { return };
        self.refused &= *event != FieldEvent::Changed;
        match event {
            FieldEvent::Changed => {
                let mut text = self.input.read(cx).text().to_owned();
                if text.len() > MAX_TEXT {
                    let mut end = MAX_TEXT;
                    while !text.is_char_boundary(end) {
                        end -= 1;
                    }
                    text.truncate(end);
                    let kept = text.clone();
                    self.input.update(cx, |field, cx| field.set_text_at_end(kept, cx));
                }
                let call = Call::PromptsUpdate { prompt_id: prompt.id.clone(), text };
                if let Err(error) = model.read(cx).engine().call(&call) {
                    self.answering.borrow_mut().error = Some(error.0);
                    model.update(cx, |_, cx| cx.notify());
                }
            }
            FieldEvent::Submit if prompt.secret.is_some() => window.focus(&self.secret.focus_handle(cx), cx),
            FieldEvent::Submit => self.submit(model, &prompt, cx),
            FieldEvent::Cancel => self.cancel(model, &prompt, shown, cx),
            _ => {}
        }
    }

    pub fn on_secret_event(&mut self, model: &Entity<WindowModel>, event: &FieldEvent, cx: &mut App) {
        let Some((prompt, shown, _)) = current(model.read(cx)) else { return };
        self.refused &= *event != FieldEvent::Changed;
        match event {
            FieldEvent::Changed if self.secret.read(cx).text().len() > MAX_SECRET => {
                let mut kept = self.secret.read(cx).text().to_owned();
                let mut end = MAX_SECRET;
                while !kept.is_char_boundary(end) {
                    end -= 1;
                }
                kept.truncate(end);
                self.secret.update(cx, |field, cx| field.set_text_at_end(kept, cx));
            }
            FieldEvent::Submit => self.submit(model, &prompt, cx),
            FieldEvent::Cancel => self.cancel(model, &prompt, shown, cx),
            _ => {}
        }
    }

    /// Return gives the question's primary answer.
    fn submit(&self, model: &Entity<WindowModel>, prompt: &Prompt, cx: &mut App) {
        let Some(primary) = prompt.actions.iter().find(|a| a.emphasis == Emphasis::Primary) else { return };
        let text = self.input.read(cx).text().to_owned();
        let secret = self.secret.read(cx).text().to_owned();
        answer(&self.answering, model, prompt, &primary.id, Some(text), Some(secret), cx);
    }

    /// Escape in a site question's field puts it away with its quiet answer.
    fn cancel(&self, model: &Entity<WindowModel>, prompt: &Prompt, shown: PromptAs, cx: &mut App) {
        if shown == PromptAs::Popover
            && let Some(quiet) = light_dismiss_action(prompt.actions.iter().map(|a| a.id.as_str()))
        {
            answer(&self.answering, model, prompt, quiet, None, None, cx);
        }
    }
}

/// How far down the button that keeps a site's answers is, as one lands in it.
pub(crate) fn nod(id: impl Into<gpui::ElementId>, model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> f32 {
    let (count, reduce) = (model.update(cx, |model, _| model.site_nods.count(Instant::now())), theme(cx).reduce_motion);
    use_knock(id, count, motion::NOD, motion::nods(), reduce, window, cx) as f32
}

/// How often an answer has landed in the button that keeps it, which nods.
#[derive(Debug, Default)]
pub(crate) struct Nods {
    count: u64,
    lands: Option<Instant>,
}

impl Nods {
    fn lands(&mut self, at: Instant) {
        self.count(Instant::now());
        self.lands = Some(at);
    }

    pub(crate) fn count(&mut self, now: Instant) -> u64 {
        if self.lands.take_if(|at| now >= *at).is_some() {
            self.count += 1;
        }
        self.count
    }
}

impl WindowModel {
    /// Shows a quiet question its chip has kept waiting, closing any popover.
    pub fn reveal_prompt(&mut self, prompt_id: String, cx: &mut Context<Self>) {
        self.update_state(cx, |state| {
            state.revealed_prompt_id = Some(prompt_id);
            state.popover = None;
        });
    }
}

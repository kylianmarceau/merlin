//! Over the middle of the page's foot: notes of things done, the newest in
//! front, each with the button that undoes or changes it; or the bar for
//! hiding parts of the page.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{AnyElement, App, Context, Entity, IntoElement, ParentElement, SharedString, Styled, Window, div, prelude::*};
use merlin_protocol::Request;
use merlin_state::note::{Note, NoteAct, SEAL};
use merlin_state::store::AnchorName;
use merlin_theme::chrome::GlassRole;
use merlin_theme::motion::{curve, duration, marks::seal as motion, spring, telling};
use merlin_theme::tokens::{geometry, telling as shape};
use merlin_theme::{Role, Theme};
use merlin_ui::button::{Button, ButtonSize, IconButton, IconButtonSize, frame_probe};
use merlin_ui::glide::natural_width;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::leaving::Ghost;
use merlin_ui::motion::{use_shown, use_since, use_spring, use_wake};
use merlin_ui::pile::{Lay, countdown, use_pile};
use merlin_ui::seal::seal;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, pt, text, theme};
use merlin_ui::surface::{Elevation, Level, Panel, layer};

use crate::model::WindowModel;

/// How far below its place the bar starts.
const RISE: f64 = 12.0;
/// The page's width under which the bar keeps only its buttons.
const WORDS_ROOM: f64 = 560.0;

/// How long a note stays, in milliseconds.
fn stay() -> u64 {
    duration::NOTE.as_millis() as u64
}

/// The notes' time.
#[derive(Debug)]
pub(crate) struct NoteClock {
    began: Instant,
    /// Wakes when the next one's time is up, and when that is.
    timer: Option<(u64, gpui::Task<()>)>,
    /// The one that was taken back last: it goes where it stands.
    undone: Option<u64>,
}

impl Default for NoteClock {
    fn default() -> Self {
        Self { began: Instant::now(), timer: None, undone: None }
    }
}

impl NoteClock {
    fn now(&self) -> u64 {
        self.began.elapsed().as_millis() as u64
    }
}

impl WindowModel {
    /// Starts the clocks of notes that just came, and lets those go whose
    /// time is up.
    pub(crate) fn heed_notes(&mut self, cx: &mut Context<Self>) {
        let now = self.note_clock.now();
        let next = self.store_mut().state.notes.tick(now, stay()).map(|wait| now + wait);
        if next == self.note_clock.timer.as_ref().map(|(at, _)| *at) {
            return;
        }
        self.note_clock.timer = next.map(|at| {
            let wait = Duration::from_millis(at - now);
            let wake = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |this, cx| {
                    this.heed_notes(cx);
                    cx.notify();
                });
            });
            (at, wake)
        });
    }

    /// They stay while the pointer is on them.
    fn hold_notes(&mut self, held: bool, cx: &mut Context<Self>) {
        let now = self.note_clock.now();
        self.update_state(cx, |state| state.notes.hold(held, now));
        self.heed_notes(cx);
    }

    fn let_note_go(&mut self, serial: u64, cx: &mut Context<Self>) {
        self.update_state(cx, |state| {
            state.notes.take(serial);
        });
        self.heed_notes(cx);
    }

    fn act_on_note(&mut self, serial: u64, act: &NoteAct, cx: &mut Context<Self>) {
        if !matches!(act, NoteAct::EditRules | NoteAct::Open(_)) {
            self.note_clock.undone = Some(serial);
        }
        self.let_note_go(serial, cx);
        match act {
            NoteAct::PutBack(Some(block)) => {
                let request = Request::AdblockPutBack { site: block.site.clone(), selector: block.selector.clone() };
                let answer = self.engine().clone().request(&request, cx);
                cx.spawn(async move |this, cx| {
                    if let Err(error) = answer.await {
                        let _ = this.update(cx, |this, cx| this.fail(error.0, cx));
                    }
                })
                .detach();
            }
            NoteAct::PutBack(None) => {
                self.command("hide undo", cx);
            }
            NoteAct::EditRules => crate::link_rules::show_rules(self, cx),
            NoteAct::Restyle(was) => self.restyle(was, cx),
            NoteAct::Open(url) => {
                self.new_tab(Some(url.clone()), cx);
            }
        }
    }
}

/// The bar while parts of the page are being hidden.
#[derive(Clone, Debug, PartialEq)]
struct HideBar {
    hidden: Option<String>,
}

/// What is over the foot of the page, or `None` when nothing is.
pub fn note(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let theme = theme(cx);
    let state = model.read(cx).state();
    let page = state.anchors.get(&AnchorName::Page).copied()?;
    let hide = state.snapshot.as_ref().and_then(|s| s.modal.hide.as_ref()).filter(|hide| hide.on);
    let bar = hide.map(|hide| HideBar { hidden: state.hiding.just_hidden(hide).map(str::to_owned) });
    // The bar takes the notes' place.
    let (coming, notes) = match bar {
        Some(_) => (true, Vec::new()),
        None => (false, state.notes.iter().map(|note| (note.serial, note.clone())).collect()),
    };
    let lengths = (duration::DROP_IN, duration::FAST);
    let bar = use_shown("hide-bar-shown", bar, lengths, curve::GLIDE, theme.reduce_motion, window, cx).map(|(bar, there)| {
        // It rises into place, but only fades as it goes.
        let rise = if coming { RISE * (1.0 - there) } else { 0.0 };
        let bar = hide_bar(model, bar, page.width < WORDS_ROOM, &theme);
        div().relative().top(pt(rise as f32)).max_w_full().child(bar).opacity(there as f32)
    });
    let room = (page.width as f32 - 2.0 * Space::Md.value()).max(0.0);
    let pile = pile(model, &notes, room, &theme, window, cx);
    if bar.is_none() && pile.is_none() {
        return None;
    }
    let foot = window.viewport_size().height - pt((page.y + page.height) as f32);
    let place = div()
        .absolute()
        .left(pt(page.x as f32 + Space::Md.value()))
        .bottom(foot.max(gpui::px(0.0)) + pt(Space::Lg.value()))
        .w(pt(room))
        .flex()
        .flex_row()
        .justify_center()
        .items_end()
        .children(pile)
        .children(bar);
    Some(layer(Level::Activity, place).into_any_element())
}

/// The notes, each as wide as the widest of them.
fn pile(
    model: &Entity<WindowModel>,
    notes: &[(u64, Note)],
    room: f32,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let clock = &model.read(cx).note_clock;
    let (now, undone) = (clock.now(), clock.undone);
    let held = model.read(cx).state().notes.held();
    let reduce = theme.reduce_motion;
    let lies = use_pile("notes", notes, undone, held, reduce, window, cx);
    if lies.is_empty() {
        return None;
    }
    let owns: Vec<f32> = lies
        .iter()
        .map(|(_, note, _)| {
            let words = window.with_element_namespace("measure", |window| {
                natural_width(div().flex().child(note_plate(model, note, 1.0, 1.0, theme, window, cx)), window, cx)
            });
            words.min(room)
        })
        .collect();
    let stay_or_last = |lay: &Lay| !lay.leaving || notes.is_empty();
    let widest = lies.iter().zip(&owns).filter(|((_, _, lay), _)| stay_or_last(lay)).fold(0.0_f32, |w, (_, own)| w.max(*own));
    let width = use_spring("notes-width", spring::slide(), f64::from(widest), reduce, window, cx) as f32;
    // The rings empty in steps, not with every frame.
    let step = duration::NOTE / telling::notes::STEPS;
    let wake = (!notes.is_empty() && !held).then(|| Instant::now() + step);
    use_wake("notes-ring", wake, window, cx);
    let seen = notes.len().clamp(1, if held { shape::NOTES_FANNED } else { shape::NOTES_SEEN });
    let apart = if held { geometry::NOTE + shape::NOTE_GAP } else { shape::NOTE_BEHIND };
    let hold = model.clone();
    let drawn: Vec<AnyElement> = lies
        .into_iter()
        .zip(owns)
        .filter(|((_, _, lay), _)| lay.shown > 0.0)
        .map(|((serial, note, lay), own)| {
            let left = model.read(cx).state().notes.left(serial, now, stay());
            // While the pile's width is on its way, none has its words cut.
            let wide = width.max(own);
            div()
                .absolute()
                .left(pt((width - wide) / 2.0))
                .w(pt(wide))
                .bottom(pt(lay.up))
                .scale(lay.scale)
                .opacity(lay.shown)
                // A second click on its button must not act once more.
                .child(Ghost::new(lay.leaving, note_plate(model, &note, left, lay.words, theme, window, cx).w_full()))
                .into_any_element()
        })
        .collect();
    Some(
        div()
            .id("notes")
            .relative()
            .flex_none()
            .w(pt(width))
            .h(pt(geometry::NOTE + apart * (seen - 1) as f32))
            // It alone keeps the pointer from the page: a note that did too
            // would keep it from the pile.
            .when(!notes.is_empty(), |pile| {
                pile.occlude().on_hover(move |over, _, cx| hold.update(cx, |model, cx| model.hold_notes(*over, cx)))
            })
            .children(drawn)
            .into_any_element(),
    )
}

fn plate(id: impl Into<gpui::ElementId>, spoken: SharedString, content: impl IntoElement) -> gpui::Stateful<gpui::Div> {
    div().id(id).role(gpui::Role::Status).aria_label(spoken).max_w_full().child(
        Panel::new()
            .glass(GlassRole::Popover)
            .fill(Role::SurfacePopoverSolid)
            .radius(Radius::Pill)
            .elevation(Elevation::Menu)
            .max_w_full()
            .h(pt(geometry::NOTE))
            .pl(pt(Space::Lg.value()))
            .pr(pt(Space::Sm.value()))
            .flex()
            .flex_row()
            .items_center()
            .child(content),
    )
}

fn in_a_row() -> gpui::Div {
    div().w_full().min_w_0().flex().flex_row().items_center().gap_t(Space::Sm)
}

fn said(words: String, theme: &Theme) -> gpui::Div {
    div().min_w_0().flex_shrink_1().child(text(words, TextVariant::Body, None, theme).weight(Weight::Medium).truncate())
}

/// A note with `left` of its time still to go. One behind another shows only
/// its edge, and `words` of what it says.
fn note_plate(
    model: &Entity<WindowModel>,
    note: &Note,
    left: f64,
    words: f32,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<gpui::Div> {
    let serial = note.serial;
    let content = (words > 0.0).then(|| {
        let mark = if note.symbol == SEAL {
            big_moment(model, serial, theme, window, cx)
        } else {
            icon(note.symbol, Role::TextAccent, IconSize::Regular, IconWeight::Medium, theme, window, cx).into_any_element()
        };
        let button = note.act.clone().map(|(label, act)| {
            let model = model.clone();
            Button::new(("note-act", serial), label).size(ButtonSize::Small).on_click(move |_, _, cx| {
                model.update(cx, |model, cx| model.act_on_note(serial, &act, cx));
            })
        });
        let away = model.clone();
        let close = IconButton::new(("note-close", serial), "Dismiss", "xmark")
            .size(IconButtonSize::Small)
            .radius(Radius::Pill)
            .art(countdown(left, Role::IconSecondary, theme).into_any_element())
            .on_click(move |_, _, cx| away.update(cx, |model, cx| model.let_note_go(serial, cx)));
        in_a_row().opacity(words).child(mark).child(said(note.text.clone(), theme).flex_grow_1()).children(button).child(close)
    });
    plate(("note", serial), note.text.clone().into(), div().w_full().min_w_0().children(content))
}

/// The seal of a big moment's note. Petals leave it once the note is in place.
fn big_moment(model: &Entity<WindowModel>, serial: u64, theme: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let since = use_since(("note-seal", serial), (), false, window, cx).filter(|_| !theme.reduce_motion);
    let threw = window.use_keyed_state(("note-petals", serial), cx, |_, _| false);
    let due = since.is_some_and(|since| since >= motion::PETALS_AFTER) && !*threw.read(cx);
    let model = model.clone();
    let throws = due.then(|| {
        frame_probe(Rc::new(move |place, _, cx| {
            threw.update(cx, |threw, _| *threw = true);
            model.update(cx, |model, cx| model.throw_petals(place, cx));
        }))
    });
    let seal = seal(since, IconSize::Medium.points(), theme, window);
    div().flex_none().relative().child(seal).children(throws).into_any_element()
}

fn hide_bar(model: &Entity<WindowModel>, bar: HideBar, narrow: bool, theme: &Theme) -> gpui::Stateful<gpui::Div> {
    let words = match &bar.hidden {
        Some(label) => format!("{label} is hidden"),
        None => "Click what you want gone, or type its letter".to_owned(),
    };
    let say = |verb: &'static str| {
        let model = model.clone();
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            model.update(cx, |model, cx| {
                model.command(verb, cx);
            });
        }
    };
    let button = |id: &'static str, label: &'static str, verb: &'static str| {
        Button::new(id, label).size(ButtonSize::Small).on_click(say(verb))
    };
    let mut content: Vec<AnyElement> = Vec::new();
    if !narrow || bar.hidden.is_some() {
        content.push(said(words.clone(), theme).into_any_element());
    }
    if bar.hidden.is_some() {
        content.push(button("hide-undo", "Undo", "hide undo").into_any_element());
    }
    content.push(button("hide-bigger", "Bigger", "hide bigger").key("↑").into_any_element());
    content.push(button("hide-smaller", "Smaller", "hide smaller").key("↓").into_any_element());
    content.push(button("hide-done", "Done", "hide done").into_any_element());
    plate("hide-bar", words.into(), in_a_row().children(content)).occlude()
}

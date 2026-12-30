//! Over the middle of the page's foot: a note of something done, with the
//! button that undoes or changes it, or the bar for hiding parts of the page.

use gpui::{AnyElement, App, Context, Entity, IntoElement, ParentElement, SharedString, Styled, Window, div, prelude::*};
use merlin_state::note::{Note, NoteAct};
use merlin_state::store::AnchorName;
use merlin_theme::chrome::GlassRole;
use merlin_theme::motion::{curve, duration};
use merlin_theme::tokens::geometry;
use merlin_theme::{Role, Theme};
use merlin_ui::button::{Button, ButtonSize};
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::motion::use_shown;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, pt, text, theme};
use merlin_ui::surface::{Elevation, Level, Panel, layer};

use crate::model::WindowModel;

/// How far below its place it starts.
const RISE: f64 = 12.0;
/// The page's width under which the bar keeps only its buttons.
const WORDS_ROOM: f64 = 560.0;

impl WindowModel {
    /// Starts the clock of a note that just came.
    pub(crate) fn heed_note(&mut self, cx: &mut Context<Self>) {
        let serial = self.state().note.as_ref().map(|note| note.serial);
        if serial != self.note_timer.as_ref().map(|(serial, _)| *serial) {
            self.note_timer = None;
            self.release_note(cx);
        }
    }

    /// The note goes after a while.
    fn release_note(&mut self, cx: &mut Context<Self>) {
        let Some(serial) = self.state().note.as_ref().map(|note| note.serial) else { return };
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(duration::NOTE).await;
            let _ = this.update(cx, |this, cx| {
                if this.state().note.as_ref().is_some_and(|note| note.serial == serial) {
                    this.update_state(cx, |state| state.note = None);
                }
            });
        });
        self.note_timer = Some((serial, task));
    }

    /// It stays while the pointer is on it.
    fn hold_note(&mut self, held: bool, cx: &mut Context<Self>) {
        if !held {
            self.release_note(cx);
        } else if let Some((_, task)) = &mut self.note_timer {
            *task = gpui::Task::ready(());
        }
    }

    fn act_on_note(&mut self, act: &NoteAct, cx: &mut Context<Self>) {
        self.update_state(cx, |state| state.note = None);
        match act {
            NoteAct::PutBack => {
                self.command("hide undo", cx);
            }
            NoteAct::EditRules => crate::link_rules::show_rules(self, cx),
            NoteAct::Restyle(was) => self.restyle(was, cx),
        }
    }
}

/// The bar while parts of the page are being hidden.
#[derive(Clone, Debug, PartialEq)]
struct HideBar {
    hidden: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
enum Plate {
    Note(Note),
    Bar(HideBar),
}

/// What is over the foot of the page, or `None` when nothing is.
pub fn note(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let theme = theme(cx);
    let state = model.read(cx).state();
    let hide = state.snapshot.as_ref().and_then(|s| s.modal.hide.as_ref()).filter(|hide| hide.on);
    let plate = match hide {
        Some(hide) => Some(Plate::Bar(HideBar { hidden: state.hiding.just_hidden(hide).map(str::to_owned) })),
        None => state.note.clone().map(Plate::Note),
    };
    let coming = plate.is_some();
    let page = state.anchors.get(&AnchorName::Page).copied()?;
    let lengths = (duration::DROP_IN, duration::FAST);
    let (plate, there) = use_shown("note", plate, lengths, curve::GLIDE, theme.reduce_motion, window, cx)?;
    // It rises into place, but only fades as it goes.
    let rise = if coming { RISE * (1.0 - there) } else { 0.0 };
    let shown = match plate {
        Plate::Note(note) => note_plate(model, note, &theme, window, cx),
        Plate::Bar(bar) => hide_bar(model, bar, page.width < WORDS_ROOM, &theme),
    };
    let foot = window.viewport_size().height - pt((page.y + page.height) as f32);
    let place = div()
        .absolute()
        .left(pt(page.x as f32 + Space::Md.value()))
        .bottom(foot.max(gpui::px(0.0)) + pt(Space::Lg.value() - rise as f32))
        .w(pt((page.width as f32 - 2.0 * Space::Md.value()).max(0.0)))
        .flex()
        .flex_row()
        .justify_center()
        .child(shown.opacity(there as f32));
    Some(layer(Level::Activity, place).into_any_element())
}

fn plate(id: &'static str, spoken: SharedString, content: Vec<AnyElement>) -> gpui::Stateful<gpui::Div> {
    div().id(id).role(gpui::Role::Status).aria_label(spoken).max_w_full().occlude().child(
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
            .gap_t(Space::Sm)
            .children(content),
    )
}

fn said(words: String, theme: &Theme) -> gpui::Div {
    div().min_w_0().flex_shrink_1().child(text(words, TextVariant::Body, None, theme).weight(Weight::Medium).truncate())
}

fn note_plate(
    model: &Entity<WindowModel>,
    note: Note,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<gpui::Div> {
    let mark = icon(note.symbol, Role::TextAccent, IconSize::Regular, IconWeight::Medium, theme, window, cx);
    let button = note.act.map(|(label, act)| {
        let model = model.clone();
        Button::new("note-act", label).size(ButtonSize::Small).on_click(move |_, _, cx| {
            model.update(cx, |model, cx| model.act_on_note(&act, cx));
        })
    });
    let hold = model.clone();
    let words = note.text.clone();
    let content =
        [Some(mark.into_any_element()), Some(said(words, theme).into_any_element()), button.map(|b| b.into_any_element())];
    plate("note", note.text.into(), content.into_iter().flatten().collect())
        .on_hover(move |over, _, cx| hold.update(cx, |model, cx| model.hold_note(*over, cx)))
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
    plate("hide-bar", words.into(), content)
}

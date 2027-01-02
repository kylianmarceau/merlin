//! Petals in the Space's colours: the burst as a bookmark is made, and the
//! handful thrown up for the few big moments (Merlin made the default
//! browser, an import done, the first start after an update). Never for
//! everyday things, and never with Reduce Motion.

use std::time::SystemTime;

use gpui::{AnyElement, App, Context, Entity, Window};
use merlin_state::note::{NoteAct, SEAL};
use merlin_state::updates::{arrived_text, release_page};
use merlin_state::workspace_theme::space_theme;
use merlin_theme::motion::marks::seal as motion;
use merlin_theme::{Rgba, Role, Theme};
use merlin_ui::petals::{Inks, Petals};
use merlin_ui::popover::Frame;
use merlin_ui::style::theme;

use crate::model::WindowModel;

/// The colours petals take turns in: the Space's first two, and the accent
/// beside them.
pub(crate) fn space_inks(model: &WindowModel, theme: &Theme, cx: &App) -> Inks {
    let accent = theme.colors.get(Role::Accent);
    let prefs = crate::prefs::get(cx);
    let space = space_theme(&prefs.spaces, model.state().active_space.as_deref(), prefs.workspace_theme.as_ref());
    let mut stops = space.iter().flat_map(|space| &space.stops).filter_map(|stop| Rgba::parse(stop));
    let first = stops.next().unwrap_or(accent);
    [first, stops.next().unwrap_or(first), accent]
}

impl WindowModel {
    /// One of the big moments, in a note of its own: petals leave its seal.
    pub(crate) fn cheer(&mut self, text: String, act: Option<(&'static str, NoteAct)>, cx: &mut Context<Self>) {
        self.say_with(SEAL, text, act, cx);
    }

    /// Says that Merlin is a newer one now, when it is and somebody looks.
    pub(crate) fn tell_news(&mut self, cx: &mut Context<Self>) {
        if !self.state().window_key {
            return;
        }
        let Some(version) = self.news.take() else { return };
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(motion::NEWS_AFTER).await;
            let act = ("What’s New", NoteAct::Open(release_page(&version)));
            let _ = this.update(cx, |this, cx| this.cheer(arrived_text(&version), Some(act), cx));
        })
        .detach();
    }

    /// Throws petals up from the middle of `place`.
    pub(crate) fn throw_petals(&mut self, place: Frame, cx: &mut Context<Self>) {
        let theme = theme(cx);
        if theme.reduce_motion {
            return;
        }
        let inks = space_inks(self, &theme, cx);
        let seed = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |now| now.as_nanos() as u64);
        let from = (place.x + place.width / 2.0, place.y + place.height / 2.0);
        self.petals = Some(Petals::thrown(from, inks, seed));
        cx.notify();
    }
}

/// The petals in the air, over everything in the window.
pub(crate) fn petals(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let drawn = model.read(cx).petals.as_ref()?.draw(window);
    if drawn.is_none() {
        model.update(cx, |model, _| model.petals = None);
    }
    drawn
}

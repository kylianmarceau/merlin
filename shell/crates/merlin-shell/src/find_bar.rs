//! Find in page (`find/FindBar.tsx`): a glass capsule at the top right of
//! the page. A search that finds nothing shakes it once and turns the text
//! red; pressing Return on it again shakes it again.

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, Focusable, SharedString, StatefulInteractiveElement, Window, div,
    prelude::*,
};
use merlin_protocol::Call;
use merlin_state::store::AnchorName;
use merlin_theme::Role;
use merlin_theme::chrome::{GlassRole, panel_theme};
use merlin_theme::motion::{duration, presence};
use merlin_theme::tokens::geometry;
use merlin_ui::button::RoundButton;
use merlin_ui::feedback::{Refusals, shake};
use merlin_ui::field::{FieldEvent, TextField};
use merlin_ui::hop::{Hop, Match};
use merlin_ui::leaving::{Ghost, use_held};
use merlin_ui::motion::{use_deadline, use_presence};
use merlin_ui::popover::Frame;
use merlin_ui::roll::{Face, rolling};
use merlin_ui::style::{Radius, Space, TextVariant, ThemeScope, Tokens, Weight, pt, spoken, theme};
use merlin_ui::surface::{Elevation, Panel};

use crate::model::WindowModel;
use crate::webkit::FindAsk;

/// The bar's field, and which search it was last filled for.
pub struct FindBar {
    pub field: Entity<TextField>,
    /// The tab and Command-F count the field was last focused for.
    seen: Option<(String, u64)>,
    refusals: Refusals,
    /// The ring over the page, and the tab it is for.
    ring: (Option<String>, Hop),
}

impl std::fmt::Debug for FindBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FindBar").field("seen", &self.seen).finish_non_exhaustive()
    }
}

/// Whether Chromium has answered "nothing" for this very text.
fn found_nothing(model: &WindowModel, text: &str) -> bool {
    model.snapshot().and_then(|s| s.find.clone()).is_some_and(|find| !text.is_empty() && find.text == text && find.matches == 0.0)
}

impl FindBar {
    pub fn new(cx: &mut App) -> Self {
        let field = cx.new(|cx| TextField::new("Find in page", cx).with_label("Find in page").on_glass());
        Self { field, seen: None, refusals: Refusals::default(), ring: (None, Hop::default()) }
    }

    /// The ring that goes from match to match over the active page. WebKit
    /// doesn't say where its matches are, so there is none there.
    pub fn ring(&mut self, model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let (tab, found) = {
            let model = model.read(cx);
            let find = model.snapshot().and_then(|s| s.find.as_ref()).filter(|find| find.visible);
            let found = find.map(|find| Match {
                hops: find.hops as u64,
                words: find.text.clone().into(),
                place: find.place.map(|at| Frame {
                    x: at.x as f32,
                    y: at.y as f32,
                    width: at.width as f32,
                    height: at.height as f32,
                }),
            });
            (model.active_tab().map(|tab| tab.id.clone()), found)
        };
        if self.ring.0 != tab {
            self.ring = (tab, Hop::default());
        }
        self.ring.1.draw(found, window, cx)
    }

    /// The bar over the page, while the active tab is finding.
    pub fn render<T>(&mut self, model: &Entity<WindowModel>, window: &mut Window, cx: &mut Context<T>) -> Option<AnyElement> {
        let (find, tab_id) = {
            let model = model.read(cx);
            let find = model.snapshot().and_then(|s| s.find.clone()).filter(|f| f.visible);
            (find, model.active_tab().map(|t| t.id.clone()))
        };
        // It drops in from the toolbar, and goes back with what it last found.
        let reduce = theme(cx).reduce_motion;
        let there = use_presence("find-there", find.is_some() && tab_id.is_some(), presence::FIND, reduce, window, cx);
        let held = use_held("find-held", find.zip(tab_id), presence::FIND.exit, reduce, window, cx);
        let leaving = held.as_ref().is_none_or(|held| held.leaving);
        if leaving {
            self.seen = None;
        }
        let ((find, tab_id), there) = (held?.value, there?);
        // Each Command-F focuses the field with the last search selected, so typing replaces it.
        let seen = Some((tab_id.clone(), find.focus as u64));
        if !leaving && self.seen != seen {
            self.seen = seen;
            self.refusals = Refusals::default();
            let last = find.text.clone();
            self.field.update(cx, |field, cx| field.set_text(last, cx));
            let focus = self.field.focus_handle(cx);
            window.focus(&focus, cx);
        }
        let typed = self.field.read(cx).text().to_owned();
        // The page counts none for a moment before it has looked: nothing is
        // only nothing once it has stood.
        let empty = found_nothing(model.read(cx), &typed);
        let looked = SharedString::from(format!("find-none-{typed}"));
        let none = use_deadline(looked, empty && !leaving, true, duration::FAST, window, cx);
        self.refusals.see(none.then_some("none"));
        self.field.update(cx, |field, cx| field.set_refused(none, cx));
        let theme = panel_theme(&theme(cx));
        let query = |forward: bool| {
            let (model, tab_id, typed) = (model.clone(), tab_id.clone(), typed.clone());
            move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                model.update(cx, |model, cx| {
                    model.find_run(Call::FindQuery { tab_id: tab_id.clone(), text: typed.clone(), forward }, cx);
                });
            }
        };
        let closer = model.clone();
        let width = model
            .read(cx)
            .state()
            .anchors
            .get(&AnchorName::Page)
            .map_or(geometry::FIND_BAR, |area| (area.width as f32 - 2.0 * Space::Lg.value()).clamp(0.0, geometry::FIND_BAR));
        let compact = width < geometry::FIND_BAR;
        // Don't show the last query's result count while the page answers.
        let current = !typed.is_empty() && find.text == typed && (find.matches > 0.0 || none);
        let nothing = !current || none;
        let count = current.then(|| {
            let words = if compact {
                format!("{}/{}", find.ordinal, find.matches)
            } else if none {
                "No matches".to_owned()
            } else {
                format!("{} of {}", find.ordinal, find.matches)
            };
            let tone = if none { Role::TextDanger } else { Role::TextSecondary };
            let face = Face { variant: TextVariant::Label, tone, weight: Weight::Regular, size: None };
            let count = rolling("find-count", words.clone(), face, &theme, window, cx);
            spoken(div().flex_none().max_w(gpui::relative(0.35)).overflow_x_hidden().child(count), "find-said", words)
        });
        let focus = self.field.focus_handle(cx);
        let capsule =
            Panel::new().glass(GlassRole::Command).radius(Radius::Pill).elevation(Elevation::Popover).child(ThemeScope::new(
                theme.clone(),
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(pt(Space::Xs.value() + Space::Hair.value()))
                    .min_h(pt(geometry::CONTROL_LARGE + Space::Sm.value()))
                    .pl(pt(Space::Lg.value()))
                    .pr(pt(Space::Sm.value()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .self_stretch()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .overflow_hidden()
                            .type_style(TextVariant::Body)
                            .cursor(gpui::CursorStyle::IBeam)
                            .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| window.focus(&focus, cx))
                            .child(self.field.clone()),
                    )
                    .children(count)
                    .child(
                        RoundButton::new("find-previous", "Previous match", "chevron.up")
                            .soft(true)
                            .disabled(nothing)
                            .on_click(query(false)),
                    )
                    .child(
                        RoundButton::new("find-next", "Next match", "chevron.down")
                            .soft(true)
                            .disabled(nothing)
                            .on_click(query(true)),
                    )
                    .child(RoundButton::new("find-close", "Close find", "xmark").on_click(move |_, _, cx| {
                        closer.update(cx, |model, cx| {
                            model.find_run(Call::FindClose {}, cx);
                        });
                    })),
            ));
        let shaken = shake("find-shake", self.refusals.count, Radius::Pill.value(), capsule, window, cx);
        let (seen, shift, scale) = presence::FIND.style(there, false);
        let bar = div().opacity(seen as f32).scale(scale as f32).child(shaken);
        Some(
            div()
                .id("find-bar")
                .role(gpui::Role::Group)
                .aria_label("Find in page")
                .absolute()
                .top(pt(Space::Md.value() + shift as f32))
                .right(pt(Space::Lg.value()))
                .w(pt(width))
                .max_w(gpui::relative(0.95))
                .when(!leaving, |bar| bar.occlude())
                .child(Ghost::new(leaving, bar))
                .into_any_element(),
        )
    }

    /// Typing searches as it goes; Return finds the next match (shaking
    /// again when there is none); Escape closes a popover first, then the bar.
    pub fn on_event(&mut self, model: &Entity<WindowModel>, event: &FieldEvent, cx: &mut App) {
        let Some(tab_id) = model.read(cx).active_tab().map(|t| t.id.clone()) else { return };
        let typed = self.field.read(cx).text().to_owned();
        let call = match event {
            FieldEvent::Changed => Call::FindQuery { tab_id, text: typed, forward: true },
            FieldEvent::Submit => {
                if found_nothing(model.read(cx), &typed) {
                    self.refusals.again();
                }
                Call::FindQuery { tab_id, text: typed, forward: true }
            }
            FieldEvent::Cancel => {
                if model.update(cx, |model, cx| model.escape_popover(cx)) {
                    return;
                }
                Call::FindClose {}
            }
            FieldEvent::Focused => Call::FindFocus { tab_id, focused: true },
            FieldEvent::Blurred => Call::FindFocus { tab_id, focused: false },
            FieldEvent::Key(_) => return,
        };
        model.update(cx, |model, cx| {
            model.find_run(call, cx);
            cx.notify();
        });
    }
}

impl WindowModel {
    /// Asks the engine that has the page.
    fn find_run(&mut self, call: Call, cx: &mut Context<Self>) {
        let Some(tab_id) = self.active_tab().map(|tab| tab.id.clone()) else { return };
        let asked = match &call {
            Call::FindQuery { text, forward, .. } => FindAsk::Look { text, forward: *forward },
            Call::FindClose {} => FindAsk::Close,
            // Chromium only follows the focus for its own page.
            _ if crate::webkit::tab(&tab_id, cx).is_some() => return,
            _ => {
                self.run(call, cx);
                return;
            }
        };
        if !crate::webkit::find(&tab_id, asked, cx) {
            self.run(call, cx);
        }
    }
}

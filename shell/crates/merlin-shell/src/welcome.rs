//! The first-run welcome (`onboarding/Welcome.tsx`): setup while the window
//! is in its intro or setup stages, then the keyboard practice and a last
//! "Welcome aboard". It takes the place of the browser in its window.

use std::rc::Rc;

use gpui::{AnyElement, App, Context, Entity, FontWeight, SharedString, Window, div, prelude::*};
use merlin_protocol::calls::WelcomeNext;
use merlin_protocol::{Call, Welcome};
use merlin_theme::tokens::setup_ink::{self, SetupInk};
use merlin_theme::tokens::{font, geometry, radius, setup_layout as l, space};
use merlin_ui::style::{TextVariant, color, pt, theme};

use crate::browser_window::BrowserWindow;
use crate::model::WindowModel;
use crate::setup_parts::{ink_text, on_press, primary, secondary};
use crate::setup_wizard::SetupWizard;

const SNOWFIELD: &[u8] = include_bytes!("../../../../apps/browser/src/components/onboarding/silver-mist.jpg");

/// A window's welcome: its setup, kept while setup's stages last, and the
/// last failure to move on.
#[derive(Default)]
pub struct WelcomeState {
    pub(crate) error: Option<String>,
    wizard: Option<Entity<SetupWizard>>,
    /// The stage a one-off move was already asked from.
    asked: Option<Welcome>,
}

fn setup_stage(stage: Welcome) -> bool {
    matches!(stage, Welcome::Intro | Welcome::Setup | Welcome::Appearance | Welcome::Workspace)
}

/// Moves the welcome on; false when the browser refused.
fn advance(model: &Entity<WindowModel>, next: WelcomeNext, cx: &App) -> bool {
    model.read(cx).engine().call(&Call::WelcomeAdvance { next, progress: None }).is_ok()
}

impl WelcomeState {
    /// The stage a window shows instead of the browser, if any.
    pub fn stage(model: &Entity<WindowModel>, cx: &App) -> Option<Welcome> {
        let snapshot = model.read(cx).snapshot()?;
        if snapshot.kind == Some(merlin_protocol::WindowKind::Popup) {
            return None;
        }
        snapshot.welcome.filter(|w| *w != Welcome::None)
    }

    /// Lets go of setup once the welcome is over.
    pub fn clear(&mut self) {
        self.wizard = None;
        self.error = None;
        self.asked = None;
    }

    /// The welcome for `stage`; `page` draws the practice lesson's page.
    pub fn element(
        &mut self,
        stage: Welcome,
        model: &Entity<WindowModel>,
        page: impl FnOnce(&mut Window, &mut Context<BrowserWindow>) -> AnyElement,
        window: &mut Window,
        cx: &mut Context<BrowserWindow>,
    ) -> AnyElement {
        let ink = setup_ink::LIGHT;
        let reduce = theme(cx).reduce_motion;
        let me = cx.entity().downgrade();
        let fail = {
            let me = me.clone();
            Rc::new(move |cx: &mut App| {
                let _ = me.update(cx, |window, cx| {
                    window.welcome.error = Some("Merlin couldn’t move to the next screen. Please try again.".to_owned());
                    cx.notify();
                });
            })
        };
        // A move the stage asks for by itself, once.
        if self.asked != Some(stage) {
            let snapshot = model.read(cx).snapshot().cloned();
            let wanted = match stage {
                Welcome::Intro if reduce => Some(WelcomeNext::Setup),
                Welcome::Practice if snapshot.as_ref().is_some_and(|s| s.welcome_tab_id.is_none()) => Some(WelcomeNext::Tutorial),
                _ => None,
            };
            if let Some(next) = wanted {
                self.asked = Some(stage);
                let model = model.clone();
                cx.defer(move |cx| {
                    advance(&model, next, cx);
                });
            }
        }
        let body = if setup_stage(stage) {
            self.error = None;
            let wizard = match &self.wizard {
                Some(wizard) => wizard.clone(),
                None => {
                    let enter_model = model.clone();
                    let on_enter: Rc<dyn Fn(&mut App)> = Rc::new(move |cx| {
                        if WelcomeState::stage(&enter_model, cx) == Some(Welcome::Intro) {
                            advance(&enter_model, WelcomeNext::Setup, cx);
                        }
                    });
                    let first_run = stage == Welcome::Intro;
                    let model = model.clone();
                    let wizard = cx.new(|cx| SetupWizard::new(model, first_run, on_enter, window, cx));
                    self.wizard = Some(wizard.clone());
                    wizard
                }
            };
            wizard.into_any_element()
        } else {
            self.wizard = None;
            let go = |next: WelcomeNext| {
                let (model, fail) = (model.clone(), fail.clone());
                on_press(move |_, cx| {
                    if !advance(&model, next, cx) {
                        fail(cx);
                    }
                })
            };
            let snowfield = merlin_ui::artwork::picture("setup-snowfield", SNOWFIELD, None, cx).map(|image| {
                gpui::img(gpui::ImageSource::Render(image)).size_full().object_fit(gpui::ObjectFit::Fill).into_any_element()
            });
            let content = if stage == Welcome::Practice {
                let snapshot = model.read(cx).snapshot().cloned();
                let lesson = snapshot.as_ref().is_some_and(|s| s.welcome_tab_id.is_some() && s.welcome_tab_id == s.active_tab_id);
                let inside = if lesson {
                    page(window, cx)
                } else {
                    secondary("Return to the lesson", None, false, &ink, go(WelcomeNext::Tutorial), window, cx)
                };
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .pt(pt(geometry::PALETTE_ROW))
                    .px(pt(space::XL))
                    .pb(pt(space::LG))
                    .gap(pt(space::MD))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                ink_text("Merlin keyboard guide", TextVariant::Title, ink.title)
                                    .id("welcome-practice-title")
                                    .role(gpui::Role::Heading)
                                    .aria_label("Merlin keyboard guide"),
                            )
                            .child(secondary("Skip practice", None, false, &ink, go(WelcomeNext::Ready), window, cx)),
                    )
                    .child(div().flex_1().flex().flex_col().relative().overflow_hidden().rounded(pt(radius::PANEL)).child(inside))
                    .into_any_element()
            } else {
                ready(&ink, go(WelcomeNext::Browse), go(WelcomeNext::Import), window, cx)
            };
            div()
                .size_full()
                .relative()
                .bg(color(ink.canvas))
                .children(snowfield.map(|s| div().absolute().inset_0().child(s)))
                .child(div().absolute().inset_0().child(content))
                .child(
                    merlin_ui::gesture::drag_region("welcome-drag")
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(pt(geometry::TITLEBAR)),
                )
                .into_any_element()
        };
        div()
            .size_full()
            .relative()
            .font_family(merlin_theme::tokens::setup_typeface::FONT_FAMILY)
            .bg(color(ink.canvas))
            .child(body)
            .when_some(self.error.clone(), |d, error| {
                d.child(div().absolute().bottom(pt(space::LG)).left_0().right_0().flex().justify_center().child(
                    div().p(pt(space::SM)).bg(color(ink.card)).child(merlin_ui::style::spoken(
                        ink_text(SharedString::from(error.clone()), TextVariant::Body, ink.danger),
                        "welcome-error",
                        SharedString::from(error),
                    )),
                ))
            })
            .into_any_element()
    }
}

fn ready(
    ink: &SetupInk,
    browse: crate::setup_parts::OnPress,
    import: crate::setup_parts::OnPress,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(
            div()
                .w(gpui::relative(0.84))
                .max_w(pt(l::FRAME))
                .flex()
                .flex_col()
                .gap(pt(space::XL))
                .child(
                    div()
                        .id("welcome-ready-title")
                        .role(gpui::Role::Heading)
                        .aria_label("Welcome aboard")
                        .text_size(pt(l::TITLE))
                        .line_height(pt(l::TITLE_LINE))
                        .font_weight(FontWeight(font::weight::SEMIBOLD))
                        .text_color(color(ink.title))
                        .child("Welcome aboard"),
                )
                .child(
                    div()
                        .mt(pt(l::TITLE_GAP - space::XL))
                        .text_size(pt(l::BODY))
                        .line_height(pt(l::BODY_LINE))
                        .text_color(color(ink.subtitle))
                        .child("The keyboard guide is always available in Help › Keyboard Tutorial."),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(pt(space::SM))
                        .child(primary("Start browsing", false, ink, browse, window, cx))
                        .child(secondary("Import bookmarks…", None, false, ink, import, window, cx)),
                ),
        )
        .into_any_element()
}

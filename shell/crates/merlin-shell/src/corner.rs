//! What the Space and Downloads pill tells, at the end of the tabs along the
//! top: it widens beside its buttons for a file on its way or just here, and
//! for a page that sees or hears, and folds back once it has been read.

use std::time::{Duration, Instant};

use gpui::{AnyElement, App, Context, Div, ElementId, Entity, SharedString, Window, div, prelude::*};
use merlin_protocol::vocabulary::{DownloadAction, TabCapture};
use merlin_protocol::{Call, Download};
use merlin_state::corner::{Corner, Told, capture_off, capture_says};
use merlin_state::format::{display_host, percent};
use merlin_theme::motion::press_scale;
use merlin_theme::motion::telling::aside;
use merlin_theme::tokens::{geometry, telling as shape};
use merlin_theme::{Role, Theme};
use merlin_ui::aside::{Aside, use_aside};
use merlin_ui::button::{Button, ButtonSize, ButtonVariant, warmed};
use merlin_ui::glyph::{tick, tick_at};
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::motion::{flight_length, use_since};
use merlin_ui::press::Interaction;
use merlin_ui::roll::{Face, rolling};
use merlin_ui::style::{Radius, TextVariant, Tokens, Weight, color, pt, text, theme};

use crate::model::WindowModel;

/// The corner's time.
pub(crate) struct CornerClock {
    corner: Corner,
    began: Instant,
    /// Wakes when something lands or has been told long enough, and when.
    timer: Option<(u64, gpui::Task<()>)>,
    /// The pointer is on the small sign of a page that sees: it opens soon.
    opens: Option<gpui::Task<()>>,
}

impl Default for CornerClock {
    fn default() -> Self {
        Self { corner: Corner::default(), began: Instant::now(), timer: None, opens: None }
    }
}

impl CornerClock {
    fn now(&self) -> u64 {
        self.began.elapsed().as_millis() as u64
    }

    /// The files told of so far: each knocks the arrow as it lands.
    pub(crate) fn came(&self) -> u64 {
        self.corner.came()
    }
}

/// What the pill says, with what it needs of the window.
#[derive(Clone, Debug, PartialEq)]
enum Says {
    Arriving {
        name: String,
        percent: Option<u32>,
    },
    Arrived {
        id: String,
        name: String,
    },
    Using {
        tab: String,
        site: String,
        what: TabCapture,
    },
    /// What is left of that while it goes on.
    Sign(TabCapture),
    Off(TabCapture),
}

/// The small sign is no telling of its own.
const SIGN: u64 = 0;

impl WindowModel {
    /// Takes in what the window's downloads and every Space's tabs do now.
    pub(crate) fn heed_corner(&mut self, cx: &mut Context<Self>) {
        let now = self.corner.now();
        let flight = flight_length(theme(cx).reduce_motion).as_millis() as u64;
        let Some(snapshot) = self.snapshot().cloned() else { return };
        let (told, using) = (self.corner.corner.told().cloned(), self.corner.corner.using().cloned());
        let tabs = self.state().all_tabs().to_vec();
        self.corner.corner.follow(&snapshot.downloads, &tabs, flight, now);
        let next = self.corner.corner.tick(&snapshot.downloads, now).map(|wait| now + wait);
        if told.as_ref() != self.corner.corner.told() || using.as_ref() != self.corner.corner.using() {
            cx.notify();
        }
        if next == self.corner.timer.as_ref().map(|(at, _)| *at) {
            return;
        }
        self.corner.timer = next.map(|at| {
            let wait = Duration::from_millis(at - now);
            let wake = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |this, cx| this.heed_corner(cx));
            });
            (at, wake)
        });
    }

    /// It stays open while the pointer is on the pill.
    pub(crate) fn hold_corner(&mut self, over: bool, cx: &mut Context<Self>) {
        let now = self.corner.now();
        self.corner.corner.hold(over, now);
        self.heed_corner(cx);
    }

    /// Says again which page sees or hears.
    fn open_corner(&mut self, cx: &mut Context<Self>) {
        let now = self.corner.now();
        self.corner.corner.say_using(now);
        self.heed_corner(cx);
        cx.notify();
    }

    /// The pointer rests on the small sign of it, or has left.
    fn rest_on_sign(&mut self, over: bool, cx: &mut Context<Self>) {
        self.corner.opens = over.then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(aside::OPENS_AFTER).await;
                let _ = this.update(cx, |this, cx| this.open_corner(cx));
            })
        });
    }

    fn end_capture(&mut self, tab: &str, cx: &mut Context<Self>) {
        let ended =
            crate::webkit::run_tool(tab, "endCapture", cx) || self.run(Call::TabsEndCapture { tab_id: tab.to_owned() }, cx);
        if ended {
            let now = self.corner.now();
            self.corner.corner.turned_off(tab, now);
            self.heed_corner(cx);
            cx.notify();
        }
    }

    fn open_arrived(&mut self, id: &str, cx: &mut Context<Self>) {
        self.download_action(id, DownloadAction::Open, None, cx);
        self.corner.corner.done();
        self.heed_corner(cx);
        cx.notify();
    }

    fn corner_says(&self) -> Option<(u64, Says)> {
        let corner = &self.corner.corner;
        let file = |id: &str| -> Option<&Download> { Some(self.snapshot()?.downloads.iter().find(|d| d.id == id)?.as_ref()) };
        let Some((count, told)) = corner.told() else {
            return corner.using().map(|(_, what)| (SIGN, Says::Sign(*what)));
        };
        let says = match told {
            Told::Arriving(id) => {
                let file = file(id)?;
                Says::Arriving { name: file.name.clone(), percent: percent(file.received, file.total) }
            }
            Told::Arrived(id) => Says::Arrived { id: id.clone(), name: file(id)?.name.clone() },
            Told::Using { tab, what } => {
                let page = self.state().all_tabs().iter().find(|t| t.id == *tab)?;
                let site = page.display_host.clone().unwrap_or_else(|| display_host(&page.url));
                Says::Using { tab: tab.clone(), site, what: *what }
            }
            Told::Off(what) => Says::Off(*what),
        };
        Some((*count, says))
    }
}

impl Says {
    fn spoken(&self) -> String {
        match self {
            Self::Arriving { name, .. } => format!("Downloading {name}"),
            Self::Arrived { name, .. } => format!("{name} has arrived"),
            Self::Using { site, what, .. } => format!("{site} {}", capture_says(*what)),
            Self::Sign(what) => in_use(*what).to_owned(),
            Self::Off(what) => capture_off(*what).to_owned(),
        }
    }
}

fn in_use(what: TabCapture) -> &'static str {
    match what {
        TabCapture::Camera => "Camera in use",
        TabCapture::Microphone => "Microphone in use",
        TabCapture::Both => "Camera and microphone in use",
    }
}

fn capture_symbol(what: TabCapture, off: bool) -> &'static str {
    match (what, off) {
        (TabCapture::Microphone, false) => "mic.fill",
        (TabCapture::Microphone, true) => "mic.slash.fill",
        (_, false) => "video.fill",
        (_, true) => "video.slash.fill",
    }
}

fn words(said: impl Into<SharedString>, theme: &Theme) -> Div {
    text(said, TextVariant::Label, Some(Role::TextPrimary), theme).weight(Weight::Medium).whitespace_nowrap()
}

/// What the pill says in this frame, `roomy` when the tabs can spare it.
pub(crate) fn corner(model: &Entity<WindowModel>, roomy: bool, window: &mut Window, cx: &mut App) -> Aside {
    let theme = theme(cx);
    let says = model.read(cx).corner_says().filter(|_| roomy);
    let reduce = theme.reduce_motion;
    let tall = geometry::CONTROL;
    use_aside("corner", says, tall, reduce, window, cx, |says, count, window, cx| {
        let row = div()
            .id(("corner-says", count))
            .role(gpui::Role::Status)
            .aria_label(SharedString::from(says.spoken()))
            .flex()
            .flex_row()
            .items_center()
            .flex_none()
            .gap(pt(shape::ASIDE_GAP))
            .pl(pt(shape::ASIDE_LEFT))
            .pr(pt(shape::ASIDE_RIGHT));
        let name = |name: &str| words(name.to_owned(), &theme).max_w(pt(shape::ASIDE_NAME)).truncate();
        let button =
            |label: &'static str| Button::new(("corner-act", count), label).size(ButtonSize::Tiny).variant(ButtonVariant::Accent);
        match says {
            Says::Arriving { name: file, percent } => {
                let said = if file.is_empty() { "Preparing…" } else { file };
                row.child(crate::downloads::file_icon(file, shape::ASIDE_FILE, false, window, cx))
                    .child(name(said))
                    .children(percent.map(|percent| {
                        let face =
                            Face { variant: TextVariant::Label, tone: Role::TextSecondary, weight: Weight::Medium, size: None };
                        let number = rolling(("corner-number", count), format!("{percent}%"), face, &theme, window, cx);
                        div().flex_none().min_w(pt(shape::ASIDE_NUMBER)).flex().justify_end().child(number)
                    }))
                    .into_any_element()
            }
            Says::Arrived { id, name: file } => {
                let since = use_since(("corner-here", count), (), false, window, cx).unwrap_or_default();
                let (drawn, drawing) = tick_at(since, reduce);
                if drawing {
                    window.request_animation_frame();
                }
                let (model, id) = (model.clone(), id.clone());
                row.child(tick(drawn, IconSize::Regular, Role::TextSuccess, &theme))
                    .child(name(file))
                    .child(button("Open").on_click(move |_, _, cx| model.update(cx, |model, cx| model.open_arrived(&id, cx))))
                    .into_any_element()
            }
            Says::Using { tab, site, what } => {
                let (model, tab) = (model.clone(), tab.clone());
                let who =
                    div().flex().flex_row().child(name(site)).child(words(format!("\u{a0}{}", capture_says(*what)), &theme));
                row.child(icon(
                    capture_symbol(*what, false),
                    Role::TextSuccess,
                    IconSize::Medium,
                    IconWeight::Medium,
                    &theme,
                    window,
                    cx,
                ))
                .child(who)
                .child(button("Turn off").on_click(move |_, _, cx| model.update(cx, |model, cx| model.end_capture(&tab, cx))))
                .into_any_element()
            }
            Says::Sign(what) => sign(model, *what, &theme, window, cx),
            Says::Off(what) => row
                .child(icon(
                    capture_symbol(*what, true),
                    Role::TextSuccess,
                    IconSize::Medium,
                    IconWeight::Medium,
                    &theme,
                    window,
                    cx,
                ))
                .child(words(capture_off(*what), &theme))
                .into_any_element(),
        }
    })
}

/// A small green sign for as long as a page sees or hears. Pointed at or
/// pressed, it says which.
fn sign(model: &Entity<WindowModel>, what: TabCapture, theme: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let id = ElementId::from("corner-sign");
    let interaction = Interaction::of(&id, window, cx);
    let pressed = interaction.pressed(cx);
    let scale = interaction.scale(press_scale::ICON, window, cx);
    let focused = window.last_input_was_keyboard() && interaction.focus.is_focused(window);
    let warm = warmed(&id, Role::FillTransparent, Role::FillHover, interaction.hovered(cx) && !pressed, theme, window, cx);
    let mark = icon(capture_symbol(what, false), Role::TextSuccess, IconSize::Medium, IconWeight::Medium, theme, window, cx);
    let button = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(in_use(what))
        .flex_none()
        .w(pt(geometry::PILL_BUTTON))
        .h(pt(geometry::CONTROL_COMPACT))
        .radius(Radius::Pill)
        .flex()
        .items_center()
        .justify_center()
        .bg(if pressed { color(theme.colors.get(Role::FillPressed)) } else { warm })
        .border(pt(geometry::FOCUS_RING))
        .border_color(color(theme.colors.get(if focused { Role::FocusRing } else { Role::FillTransparent })))
        .child(div().scale(scale).child(mark));
    let (press, rest) = (model.clone(), model.clone());
    let button = interaction.wire(button, true).on_click(move |_, _, cx| press.update(cx, |model, cx| model.open_corner(cx)));
    div()
        .id("corner-sign-rest")
        .child(button)
        .on_hover(move |over, _, cx| rest.update(cx, |model, cx| model.rest_on_sign(*over, cx)))
        .into_any_element()
}

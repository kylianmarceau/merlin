//! What Merlin says over everything else, in a pill that drops from the
//! window's top edge: that a page has the whole screen, and how to quit.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{AnyElement, App, Context, Entity, Task, Window, div, prelude::*};
use merlin_macos::root::HostWindow;
use merlin_macos::window_state::PointerWatch;
use merlin_protocol::vocabulary::AccessKind;
use merlin_protocol::{Access, Call};
use merlin_state::access::{self, Telling, Words, is_page};
use merlin_state::prefs::SimpleKey;
use merlin_state::quitting::{self, Look, Quitting};
use merlin_theme::Role;
use merlin_theme::motion::{duration, spring, telling::dropped as motion};
use merlin_theme::tokens::telling as shape;
use merlin_ui::dropped::{dropping, either, inks, key, name, pill, words};
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::motion::{use_spring, use_wake};
use merlin_ui::style::theme;
use merlin_ui::surface::{Level, layer};

use crate::browser_window::BrowserWindow;
use crate::gpui_app::later;
use crate::model::WindowModel;

const TELLS: access::Times =
    access::Times { comes: motion::COMES, waits: motion::WAITS, stays: motion::STAYS, lingers: motion::LINGERS };
const HOLDS: quitting::Times = quitting::Times { fills: motion::FILLS, drains: motion::DRAINS, says: motion::SAYS };

/// The app menu's "Warn Before Quitting" says and switches the same as the
/// one in Settings. It was Chromium's own, with a panel of Chromium's; who
/// had that on is asked by Merlin now.
pub fn install(cx: &mut App) {
    let set = |on: bool, cx: &mut App| {
        crate::prefs::set(cx, SimpleKey::warn_before_quitting, |prefs| prefs.warn_before_quitting = on);
    };
    let is_on = || merlin_macos::defaults::read("warnBeforeQuitting").as_deref() == Some("on");
    let flip = move || later(move |cx| set(!crate::prefs::get(cx).warn_before_quitting, cx));
    if merlin_macos::quit::adopt_switch(is_on, flip) {
        set(true, cx);
    }
}

/// A window's two pills.
#[derive(Default)]
pub struct Notices {
    telling: Telling,
    /// The last time the browser knows it was said.
    seen: Option<f64>,
    /// Follows the pointer while a page has the screen. It tells of every
    /// move while the pill is there, and otherwise only near the edge.
    pointer: Option<(PointerWatch, Rc<Cell<bool>>)>,
    /// The Mac's menus are down over the top of the page.
    menus: bool,
    quitting: Quitting,
    quits: Option<Task<()>>,
}

impl Notices {
    /// ⌘Q went down in this window. False when it is the browser's to act
    /// on, which quits at once.
    pub fn press_quit(&mut self, cx: &mut Context<BrowserWindow>) -> bool {
        if !crate::prefs::get(cx).warn_before_quitting {
            return false;
        }
        self.quitting.press(HOLDS, Instant::now());
        self.quits = Some(cx.spawn(async move |view, cx| {
            loop {
                let left = view.update(cx, |this, cx| {
                    let (quitting, now) = (&mut this.notices.quitting, Instant::now());
                    if quitting.quits(HOLDS, now) {
                        merlin_macos::quit::quit();
                        cx.notify();
                    }
                    quitting.left(HOLDS, now)
                });
                let Ok(Some(left)) = left else { return };
                cx.background_executor().timer(left.max(duration::FRAME)).await;
            }
        }));
        cx.notify();
        true
    }

    /// Either key came up, or the window isn't in front any more.
    pub fn let_go(&mut self, cx: &mut Context<BrowserWindow>) {
        self.quits = None;
        if self.quitting.let_go(HOLDS, Instant::now()) {
            cx.notify();
        }
    }

    fn pointer_moved(&mut self, y: f64, cx: &mut Context<BrowserWindow>) {
        let now = Instant::now();
        let shown = self.telling.shows(now);
        // They come when the pointer touches the edge, and stay until it has
        // left them.
        let menus = y < if self.menus { f64::from(shape::DROPPED_MENUS) } else { 1.0 };
        self.telling.moved(y < f64::from(shape::DROPPED_NEAR), TELLS, now);
        if menus != self.menus || shown != self.telling.shows(now) {
            self.menus = menus;
            cx.notify();
        }
    }

    /// Hears the pointer while a page has the screen, and no longer.
    fn follow_pointer(&mut self, on: bool, host: HostWindow, width: f64, cx: &mut Context<BrowserWindow>) {
        if !on {
            (self.pointer, self.menus) = (None, false);
        } else if self.pointer.is_none() {
            let (view, all) = (cx.weak_entity(), Rc::new(Cell::new(true)));
            let heeds = all.clone();
            let watch = PointerWatch::new(host, move |(x, y)| {
                // Another window on another screen has moves of its own.
                if (0.0..=width).contains(&x) && (heeds.get() || y < f64::from(shape::DROPPED_MENUS)) {
                    let view = view.clone();
                    later(move |cx| {
                        let _ = view.update(cx, |this, cx| this.notices.pointer_moved(y, cx));
                    });
                }
            });
            self.pointer = watch.map(|watch| (watch, all));
        }
    }

    /// Both pills, over everything else in the window.
    pub fn render(
        &mut self,
        model: &Entity<WindowModel>,
        host: HostWindow,
        mac_full_screen: bool,
        window: &mut Window,
        cx: &mut Context<BrowserWindow>,
    ) -> Option<AnyElement> {
        let now = Instant::now();
        let (access, width) = {
            let state = model.read(cx).state();
            (state.snapshot.as_ref().and_then(|snapshot| snapshot.access.clone()), state.window_size.0)
        };
        // Only the pointer can be a page's without the screen.
        let whole = access.as_ref().is_some_and(|access| access.kind != AccessKind::Pointer);
        self.telling.follow(access.as_ref(), mac_full_screen || !whole, TELLS, now);
        self.follow_pointer(whole, host, width, cx);
        let tells = access.filter(|_| self.telling.shows(now));
        if let Some((_, all)) = &self.pointer {
            all.set(tells.is_some() || self.menus);
        }
        use_wake("notice-page-next", self.telling.next(TELLS, now), window, cx);

        let look = self.quitting.look(HOLDS, now);
        use_wake("notice-quit-goes", self.quitting.until(HOLDS), window, cx);
        if self.quitting.moving(HOLDS, now) {
            window.request_animation_frame();
        }

        // While the keys are held, that is what it says.
        let shown = tells.filter(|_| look.is_none());
        if let Some(access) = &shown
            && self.seen != Some(access.times)
        {
            self.seen = Some(access.times);
            let (model, times) = (model.clone(), access.times);
            window.defer(cx, move |_, cx| {
                model.update(cx, |model, cx| {
                    model.run(Call::AccessSeen { times }, cx);
                });
            });
        }
        let reduce = theme(cx).reduce_motion;
        let under = if self.menus { f64::from(shape::DROPPED_MENUS) } else { 0.0 };
        let under = use_spring("notice-under-menus", spring::slide(), under, reduce, window, cx) as f32;
        let page = dropping(
            "notice-page",
            shown,
            under,
            |access, since, window, cx| page_has(model, access, since, window, cx),
            window,
            cx,
        );
        let quit = dropping("notice-quit", look, under, |look, _, window, cx| hold_to_quit(*look, window, cx), window, cx);
        if page.is_none() && quit.is_none() {
            return None;
        }
        Some(layer(Level::Activity, div().absolute().inset_0().children(page).children(quit)).into_any_element())
    }
}

/// "tidewater.film is full screen", and the key that ends it.
fn page_has(model: &Entity<WindowModel>, access: &Access, since: Instant, window: &mut Window, cx: &mut App) -> AnyElement {
    let (said, theme) = (Words::of(access), inks(cx));
    let tab = model.read(cx).active_tab().filter(|tab| is_page(&tab.url, &access.site)).cloned();
    let site = tab.map(|tab| crate::actions::tab_icon(model, &tab, cx).into_any_element());
    let leaves = model.clone();
    let leave = move |_: &mut Window, cx: &mut App| {
        leaves.update(cx, |model, cx| {
            model.run(Call::AccessLeave {}, cx);
        });
    };
    let does = if access.kind == AccessKind::Pointer { "Take the pointer back" } else { "Leave full screen" };
    let key = key("notice-leave", (said.key, does), since, leave, &theme, window, cx);
    let mut content = Vec::new();
    if access.download {
        let arrow = icon("arrow.down.circle", Role::TextSecondary, IconSize::Medium, IconWeight::Medium, &theme, window, cx);
        content.push(div().flex_none().child(arrow).into_any_element());
        content.push(words("Download started ·", &theme));
    }
    content.extend(site);
    content.push(name(said.site.clone(), &theme));
    content.push(words(said.has, &theme));
    if said.hold {
        content.push(words("· hold", &theme));
    }
    content.push(key);
    pill("notice-page-pill", said.spoken(access.download), 0.0, content, shape::DROPPED_AFTER.1, theme)
}

/// "Keep holding to quit", filling up; let go, how it is done.
fn hold_to_quit(look: Look, window: &mut Window, cx: &mut App) -> AnyElement {
    const SAYS: [&str; 2] = ["Keep holding to quit", "Hold ⌘Q to quit"];
    let theme = inks(cx);
    let said = either("notice-quit-words", SAYS, !look.held, &theme, window, cx);
    pill("notice-quit-pill", SAYS[usize::from(!look.held)], look.full, vec![said], shape::DROPPED_AFTER.0, theme)
}

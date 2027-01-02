//! Copying a link says so: the two sheets of the button that did it close up
//! into a tick for a moment, and in the address field a light runs along what
//! was copied. Made from the keyboard or a menu, with no button in view to say
//! it, a copy drops a short message in at the top of the page.

use std::time::{Duration, Instant};

use gpui::{AnyElement, App, Context, ElementId, Entity, IntoElement, ParentElement, Styled, Task, Window, div};
use merlin_state::store::AnchorName;
use merlin_theme::chrome::GlassRole;
use merlin_theme::motion::{DROP_REACH, curve, duration};
use merlin_theme::tokens::geometry;
use merlin_theme::{Role, Theme};
use merlin_ui::glyph::{sheets, tick, tick_at, use_sheets};
use merlin_ui::icon::IconSize;
use merlin_ui::motion::use_shown;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, pt, text, theme};
use merlin_ui::surface::{Elevation, Level, Panel, layer};

use crate::model::WindowModel;

/// The last copy, while its message shows.
#[derive(Default)]
pub(crate) struct Copied {
    at: Option<Instant>,
    /// The button it came from, which wears the tick.
    from: Option<&'static str>,
    showing: bool,
    /// The message says it too.
    told: bool,
    _timer: Option<Task<()>>,
}

impl WindowModel {
    /// Puts a link on the clipboard and says so: on the button that did it,
    /// named `from`, or in a message.
    pub fn copy_link(&mut self, url: String, from: Option<&'static str>, cx: &mut Context<Self>) {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(url));
        self.say_copied(from, from.is_none(), cx);
    }

    pub(crate) fn say_copied(&mut self, from: Option<&'static str>, told: bool, cx: &mut Context<Self>) {
        let timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(duration::COPIED).await;
            let _ = this.update(cx, |this, cx| {
                this.copied.showing = false;
                cx.notify();
            });
        });
        self.copied = Copied { at: Some(Instant::now()), from, showing: true, told, _timer: Some(timer) };
        cx.notify();
    }

    /// Copying the page's address from the keyboard is Chromium's to do. It
    /// reports it as a command's result, which this shows the same way.
    pub(crate) fn heed_copied(&mut self, cx: &mut Context<Self>) {
        let copied = self.state().status_message.as_ref().filter(|m| !m.is_error && m.text.starts_with("Copied URL: "));
        if let Some(serial) = copied.map(|message| message.serial) {
            self.store_mut().dismiss_status_message(serial);
            self.say_copied(Some("address"), true, cx);
        }
    }

    /// Whether `button` still wears the tick of what it copied.
    pub(crate) fn copied_from(&self, button: &str) -> bool {
        self.copied.showing && self.copied.from == Some(button)
    }
}

/// How much of the last copy's tick is drawn.
fn tick_drawn(model: &Entity<WindowModel>, reduce: bool, window: &mut Window, cx: &App) -> f64 {
    let Some(at) = model.read(cx).copied.at else { return 0.0 };
    let (drawn, moving) = tick_at(at.elapsed(), reduce);
    if moving {
        window.request_animation_frame();
    }
    drawn
}

/// The two sheets of the copy button `button`, and whether they have begun to
/// close: it stays in view until they are apart again.
pub(crate) fn copy_sheets(
    model: &Entity<WindowModel>,
    button: &'static str,
    (size, tone): (IconSize, Role),
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> (AnyElement, bool) {
    let on = model.read(cx).copied_from(button);
    let shut = use_sheets((ElementId::from(button), "sheets"), on, theme.reduce_motion, window, cx);
    let drawn = if shut > 0.0 { tick_drawn(model, theme.reduce_motion, window, cx) } else { 0.0 };
    (sheets(shut, drawn, size, tone, theme), on || shut > 0.0)
}

/// How long ago the button `button` copied, for the light along what it did.
pub(crate) fn copied_since(model: &Entity<WindowModel>, button: &str, cx: &App) -> Option<Duration> {
    let model = model.read(cx);
    model.copied.at.filter(|_| model.copied_from(button)).map(|at| at.elapsed())
}

/// "Link copied", over the top middle of the page.
pub fn copied_message(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let theme = theme(cx);
    let on = model.read(cx).copied.showing && model.read(cx).copied.told;
    let ((), there) = use_shown(
        "copied-message",
        on.then_some(()),
        (duration::DROP_IN, duration::FAST),
        curve::GLIDE,
        theme.reduce_motion,
        window,
        cx,
    )?;
    let drawn = tick_drawn(model, theme.reduce_motion, window, cx);
    let page = model.read(cx).state().anchors.get(&AnchorName::Page).copied()?;
    // It drops in, but only fades as it goes.
    let drop = if on { DROP_REACH * (1.0 - there) } else { 0.0 };
    let pill = pill(drawn, &theme).mt(pt(drop as f32)).opacity(there as f32);
    let place = div()
        .absolute()
        .left(pt(page.x as f32))
        .top(pt(page.y as f32 + Space::Md.value()))
        .w(pt(page.width as f32))
        .flex()
        .flex_row()
        .justify_center()
        .child(pill);
    Some(layer(Level::Activity, place).into_any_element())
}

fn pill(drawn: f64, theme: &Theme) -> gpui::Stateful<gpui::Div> {
    use gpui::prelude::*;
    div().id("copied").role(gpui::Role::Status).aria_label("Link copied").child(
        Panel::new()
            .glass(GlassRole::Popover)
            .fill(Role::SurfacePopoverSolid)
            .radius(Radius::Pill)
            .elevation(Elevation::Menu)
            .h(pt(geometry::MESSAGE))
            .pl(pt(Space::Md.value()))
            .pr(pt(Space::Lg.value()))
            .flex()
            .flex_row()
            .items_center()
            .gap_t(Space::Sm)
            .child(tick(drawn, IconSize::Regular, Role::TextAccent, theme))
            .child(text("Link copied", TextVariant::Body, None, theme).weight(Weight::Medium).whitespace_nowrap()),
    )
}

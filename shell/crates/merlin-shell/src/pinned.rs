//! Pinned extensions: their own buttons, in the toolbar's address field
//! before its page controls, or beside the Extensions button in the
//! sidebar's bottom row when the address is in the sidebar. A click opens the extension, a drag puts them in
//! order.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use gpui::{AnyElement, App, Context, ElementId, Entity, SharedString, Window, div, prelude::*};
use merlin_protocol::types::PinnedExtension;
use merlin_protocol::{Answer, Request};
use merlin_state::favicon::CachedIcon;
use merlin_state::store::PopoverName;
use merlin_theme::tokens::{geometry, space};
use merlin_theme::{Rgba, Role, Theme};
use merlin_ui::button::{IconButton, IconButtonSize};
use merlin_ui::favicon::{PageIcon, PreparedIcon};
use merlin_ui::menu::{MenuItem, context_menu, show_menu};
use merlin_ui::pins::{Shown, in_order};
use merlin_ui::popover::Frame;
use merlin_ui::reorder::{Along, moved, use_reorder};
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, color, pt, text, theme};
use merlin_ui::tooltip::TooltipSpec;

use crate::model::WindowModel;

/// The least the address keeps beside them.
pub(crate) const ADDRESS_ROOM: f32 = 240.0;
/// One without anything to do on this page.
const RESTING: f32 = 0.45;
/// Pictures kept for each: one per look it has lately had.
const LOOKS: usize = 8;

/// Extensions' pictures and where their buttons are.
#[derive(Default)]
pub struct Pins {
    /// By extension, the newest look first.
    icons: HashMap<String, Vec<(String, CachedIcon)>>,
    loading: std::collections::HashSet<String>,
    /// The order just dragged to, until Chromium has it too.
    order: Option<Vec<String>>,
    frames: Rc<RefCell<HashMap<String, Frame>>>,
}

impl Pins {
    /// Where an extension's own button is, if it has one here.
    pub fn frame(&self, id: &str) -> Option<Frame> {
        self.frames.borrow().get(id).copied()
    }
}

/// Whether the Extensions button is the one in use: for the list, or for the
/// page of an extension with no button of its own here.
pub(crate) fn list_is_open(model: &WindowModel) -> bool {
    model.state().popover == Some(PopoverName::Extensions)
        || model
            .snapshot()
            .and_then(|s| s.extension_popup.as_ref())
            .is_some_and(|popup| model.pins.frame(&popup.extension_id).is_none())
}

/// The pinned extensions that fit in `room` points, `gap` apart, or `None`
/// without any. `Radius::Pill` is for the toolbar's field, which is round.
pub(crate) fn pinned_extensions(
    model: &Entity<WindowModel>,
    (size, radius): (IconButtonSize, Radius),
    room: f32,
    gap: f32,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let theme = theme(cx);
    let step = size.side() + gap;
    let fits = (room.max(0.0) / step) as usize;
    let (pins, open) = {
        let model = model.read(cx);
        let snapshot = model.snapshot();
        let pins = snapshot.and_then(|s| s.extensions.clone()).unwrap_or_default();
        (
            in_order(pins, model.pins.order.as_deref()),
            snapshot.and_then(|s| s.extension_popup.as_ref()).map(|p| p.extension_id.clone()),
        )
    };
    let pins: Vec<PinnedExtension> = pins.into_iter().take(fits).collect();
    let shown = window.use_keyed_state("pinned-extensions", cx, |_, _| Shown::default());
    let (drawn, moving) = shown.update(cx, |shown, _| {
        shown.follow(&pins, theme.reduce_motion);
        let moving = shown.tick(Instant::now());
        (shown.pins.iter().map(|(pin, tween)| (pin.clone(), tween.value() as f32)).collect::<Vec<_>>(), moving)
    });
    if moving {
        window.request_animation_frame();
    }
    let frames = model.read(cx).pins.frames.clone();
    frames.borrow_mut().retain(|id, _| pins.iter().any(|pin| pin.id == *id));
    if drawn.is_empty() {
        return None;
    }
    let dropped = model.clone();
    let order = use_reorder(
        "pinned-extensions-order",
        pins.len(),
        step,
        Along::Across,
        theme.reduce_motion,
        move |from, to, cx| dropped.update(cx, |model, cx| model.move_pin(from, to, cx)),
        window,
        cx,
    );
    let mut row = div().flex().flex_row().items_center().flex_none();
    for (pin, amount) in drawn {
        let place = pins.iter().position(|other| other.id == pin.id);
        let slot = div().flex_none().w(pt(step * amount)).h(pt(size.side())).opacity(amount);
        let Some(index) = place else {
            // On its way out.
            row = row.child(
                slot.flex().items_center().justify_center().overflow_hidden().child(picture(model, &pin, cx).scale(amount)),
            );
            continue;
        };
        let id = ElementId::Name(format!("pinned-{}", pin.id).into());
        let (offset, lifted) = order.offset(index, window, cx);
        let selected = open.as_deref() == Some(pin.id.as_str());
        let (press, dragged, pressed_id) = (model.clone(), order.clone(), pin.id.clone());
        let (report, reported) = (frames.clone(), pin.id.clone());
        let badge = pin.badge.as_deref().map(|label| pin_badge(label, pin.badge_color.as_deref(), &theme));
        let art = div()
            .relative()
            .opacity(if pin.active || selected { 1.0 } else { RESTING })
            .child(picture(model, &pin, cx).scale(amount));
        // Chromium's title often says more than the name; without one, the name.
        let title = if pin.title.is_empty() { pin.name.clone() } else { pin.title.clone() };
        let mut label = SharedString::from(pin.name.clone());
        if let Some(badge) = &pin.badge {
            label = format!("{label}, {badge}").into();
        }
        let button = IconButton::new(id.clone(), label, "puzzlepiece")
            .art(art)
            .tip((!lifted).then(|| TooltipSpec::new(SharedString::from(title))))
            .size(size)
            .radius(radius)
            .selected(selected)
            .selected_fill(if radius == Radius::Pill { Role::FillSelected } else { Role::FillShellControl })
            .on_frame(move |frame, _, _| {
                report.borrow_mut().insert(reported.clone(), frame);
            })
            .on_click(move |_, _, cx| {
                if !dragged.was_drag(cx) {
                    press.update(cx, |model, cx| model.press_pin(&pressed_id, cx));
                }
            });
        let (menu, count, menu_id) = (model.clone(), pins.len(), pin.id.clone());
        let cell = div()
            .id((id, "cell"))
            .relative()
            .left(pt(offset))
            .size(pt(size.side()))
            .child(button)
            .children(badge)
            .child(order.grip(index));
        let cell = context_menu(cell, move |_, cx| pin_menu(&menu, &menu_id, index, count, cx));
        row = row.child(if lifted {
            slot.child(merlin_ui::surface::layer(merlin_ui::surface::Level::Chrome, cell))
        } else {
            slot.child(cell)
        });
    }
    Some(row.into_any_element())
}

fn pin_menu(model: &Entity<WindowModel>, id: &str, index: usize, count: usize, cx: &mut App) {
    let items = vec![
        MenuItem::action("left", "Move Left").enabled(index > 0),
        MenuItem::action("right", "Move Right").enabled(index + 1 < count),
        MenuItem::Separator,
        MenuItem::action("unpin", "Unpin").symbol("pin.slash"),
        MenuItem::action("manage", "Manage Extension"),
    ];
    let (model, id) = (model.clone(), id.to_owned());
    show_menu(
        items,
        move |chosen, cx| {
            model.update(cx, |model, cx| match chosen.as_deref() {
                Some("left") => model.move_pin(index, index - 1, cx),
                Some("right") => model.move_pin(index, index + 1, cx),
                Some("unpin") => model.pin_extension(id, false, cx),
                Some("manage") => model.tell(Request::ExtensionsManage { id: Some(id) }, cx),
                _ => {}
            });
        },
        cx,
    );
}

/// What an extension counts, over its corner.
fn pin_badge(label: &str, fill: Option<&str>, theme: &Theme) -> impl IntoElement {
    let fill = fill.and_then(Rgba::parse_opaque_hex).unwrap_or_else(|| theme.colors.get(Role::Accent));
    let (white, black) = (Rgba::WHITE, Rgba::BLACK);
    // White as Chromium draws it, unless it can't be read.
    let ink = if merlin_theme::color::contrast_ratio(white, fill) >= 2.5 { white } else { black };
    let label: String = label.chars().take(4).collect();
    div()
        .absolute()
        .right(pt(-space::HAIR))
        .bottom(pt(-space::HAIR))
        .min_w(pt(geometry::KEYCAP - space::SM))
        .h(pt(geometry::KEYCAP - space::SM))
        .pad_x(Space::Hair)
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(color(fill))
        .child(text(label, TextVariant::Micro, None, theme).text_color(color(ink)))
}

/// An extension's picture, asked for once it is needed.
fn picture(model: &Entity<WindowModel>, pin: &PinnedExtension, cx: &mut App) -> gpui::Div {
    div().child(extension_icon(model, &pin.id, &pin.icon, cx))
}

/// The picture of the extension `id` whose look now is `key`. While that
/// loads it keeps the last one.
pub(crate) fn extension_icon(model: &Entity<WindowModel>, id: &str, key: &str, cx: &mut App) -> impl IntoElement + use<> {
    let looks = model.read(cx).pins.icons.get(id);
    let cached = looks.and_then(|looks| looks.iter().find(|(known, _)| known == key).or(looks.first())).map(|(_, icon)| icon);
    let icon = PageIcon::new(cached).otherwise("puzzlepiece");
    if !looks.is_some_and(|looks| looks.iter().any(|(known, _)| known == key)) && !model.read(cx).pins.loading.contains(id) {
        let (model, id, key) = (model.downgrade(), id.to_owned(), key.to_owned());
        cx.defer(move |cx| {
            let _ = model.update(cx, |model, cx| model.load_extension_icon(id, key, cx));
        });
    }
    icon
}

impl WindowModel {
    fn load_extension_icon(&mut self, id: String, key: String, cx: &mut Context<Self>) {
        if !self.pins.loading.insert(id.clone()) {
            return;
        }
        let answer = self.engine().clone().request(&Request::ExtensionsIcon { id: id.clone() }, cx);
        cx.spawn(async move |this, cx| {
            let (key, url) = match answer.await {
                // It may have changed again since it was asked for.
                Ok(Answer::Favicon(Some(icon))) => (icon.key, icon.url),
                // None to draw: not asked for again.
                _ => (key, String::new()),
            };
            let prepared = cx.background_spawn(async move { PreparedIcon::from_url(&url) }).await;
            let _ = this.update(cx, |model, cx| {
                let icon = prepared.install(cx);
                model.pins.loading.remove(&id);
                let looks = model.pins.icons.entry(id).or_default();
                looks.retain(|(known, _)| *known != key);
                looks.insert(0, (key, icon));
                looks.truncate(LOOKS);
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens a pinned extension, or closes its page if that is open.
    fn press_pin(&mut self, id: &str, cx: &mut Context<Self>) {
        let open = self.snapshot().and_then(|s| s.extension_popup.as_ref()).is_some_and(|popup| popup.extension_id == id);
        if open { self.close_popover(cx) } else { self.run_extension(id.to_owned(), cx) }
    }

    /// Sends a request whose answer shows in the next snapshot.
    pub(crate) fn tell(&mut self, request: Request, cx: &mut Context<Self>) {
        let answer = self.engine().clone().request(&request, cx);
        cx.spawn(async move |this, cx| {
            if let Err(error) = answer.await {
                let _ = this.update(cx, |model, cx| {
                    model.pins.order = None;
                    model.fail(error.0, cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn pin_extension(&mut self, id: String, pinned: bool, cx: &mut Context<Self>) {
        self.tell(Request::ExtensionsPin { id, pinned }, cx);
    }

    fn move_pin(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        let pins = self.snapshot().and_then(|s| s.extensions.clone()).unwrap_or_default();
        let ids: Vec<String> = in_order(pins, self.pins.order.as_deref()).into_iter().map(|pin| pin.id).collect();
        let Some(id) = ids.get(from).cloned() else { return };
        self.pins.order = Some(moved(&ids, from, to));
        self.tell(Request::ExtensionsMove { id, index: to }, cx);
        cx.notify();
    }

    /// Forgets the order dragged to once Chromium has it, or has others.
    pub(crate) fn settle_pins(&mut self) {
        let Some(order) = &self.pins.order else { return };
        let now: Vec<&String> =
            self.snapshot().and_then(|s| s.extensions.as_ref()).into_iter().flatten().map(|pin| &pin.id).collect();
        let same = now.len() == order.len() && now.iter().all(|id| order.contains(id));
        if !same || now.iter().copied().eq(order.iter()) {
            self.pins.order = None;
        }
    }
}

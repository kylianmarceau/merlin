//! Tooltips (`Tooltip.tsx`): what a control does, its shortcut as keys and
//! an optional second line, as in Dia. A window has one tooltip. It waits
//! half a second under a still pointer; while one shows, or just after, the
//! next appears at once as the pointer moves along the controls. It opens
//! only for the control the pointer is on when it was measured
//! (`merlin_state::hover`), and goes when the window resizes or goes to the
//! back. Controls under a sheet or dialog get no hover, since the scrim
//! occludes them, so none shows there.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, ElementId, FontWeight, Global, Pixels, SharedString, Stateful, TextRun, Window, WindowId, canvas, div,
    prelude::*, px,
};
use merlin_state::hover::{HoverGate, HoverTiming};
use merlin_theme::Role;
use merlin_theme::motion::{duration, presence};
use merlin_theme::tokens::{font, geometry, space};

use crate::motion::{use_latest, use_presence};
use crate::popover::Frame;
use crate::rule::KeyCap;
use crate::style::{Radius, Space, TextVariant, Tokens, pt, spoken, text, theme};
use crate::surface::{Elevation, Panel};

/// What a control's tooltip says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TooltipSpec {
    pub text: SharedString,
    /// The shortcut as keys ("⌘", "[").
    pub keys: Vec<SharedString>,
    /// A second line ("Hold to see history").
    pub detail: Option<SharedString>,
}

impl TooltipSpec {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into(), keys: Vec::new(), detail: None }
    }

    pub fn keys(mut self, keys: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.keys = keys.into_iter().map(Into::into).collect();
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Shown {
    spec: TooltipSpec,
    frame: Frame,
}

struct WindowTips {
    gate: HoverGate<ElementId, Shown>,
    size: (f32, f32),
    active: bool,
}

/// Every window's tooltip gate.
struct Tips {
    epoch: Instant,
    windows: HashMap<WindowId, WindowTips>,
}

impl Default for Tips {
    fn default() -> Self {
        Self { epoch: Instant::now(), windows: HashMap::new() }
    }
}

impl Global for Tips {}

fn now(cx: &App) -> u64 {
    cx.try_global::<Tips>().map_or(0, |tips| tips.epoch.elapsed().as_millis() as u64)
}

fn with_gate<R>(window: &Window, cx: &mut App, change: impl FnOnce(&mut HoverGate<ElementId, Shown>, u64) -> R) -> R {
    let id = window.window_handle().window_id();
    let at = now(cx);
    let tips = cx.default_global::<Tips>();
    let entry = tips.windows.entry(id).or_insert_with(|| WindowTips {
        gate: HoverGate::new(HoverTiming {
            open: duration::HOVER_CARD.as_millis() as u64,
            warm: duration::HOVER_WARM.as_millis() as u64,
            close: 0,
        }),
        size: (0.0, 0.0),
        active: true,
    });
    change(&mut entry.gate, at)
}

/// Runs the gate's timer: once its deadline passes, the window redraws.
fn wake_at_deadline(window: &mut Window, cx: &mut App) {
    let deadline = with_gate(window, cx, |gate, _| gate.deadline());
    let Some(deadline) = deadline else { return };
    let wait = Duration::from_millis(deadline.saturating_sub(now(cx)));
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(wait).await;
            let _ = cx.update(|window, cx| {
                with_gate(window, cx, |gate, at| gate.tick(at));
                window.refresh();
            });
        })
        .detach();
}

/// Gives `element` a tooltip: hovering it opens `spec` under it, a press
/// puts it away until the pointer leaves, and a control that goes away (or
/// loses its tooltip) takes its tooltip along. `None` shows none.
pub fn with_tooltip(
    element: Stateful<Div>,
    id: impl Into<ElementId>,
    spec: Option<TooltipSpec>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let id: ElementId = id.into();
    let bounds = window.use_keyed_state((id.clone(), "tooltip-bounds"), cx, |_, _| Rc::new(Cell::new(None::<Bounds<Pixels>>)));
    let bounds = bounds.read(cx).clone();
    let Some(spec) = spec else {
        with_gate(window, cx, |gate, at| gate.forget(&id, at));
        return element;
    };
    let record = bounds.clone();
    let enter_id = id.clone();
    let press_id = id.clone();
    // The pointer is watched by a layer over the element, not the element
    // itself: an element has one hover listener, and the control's own
    // (its press interaction's) must keep working. The layer doesn't take
    // the pointer from the element beneath.
    let watch = div()
        .id((id.clone(), "tooltip-hover"))
        .absolute()
        .inset_0()
        .child(canvas(move |b, _, _| record.set(Some(b)), |_, (), _, _| {}).absolute().inset_0())
        .on_hover(move |over, window, cx| {
            if *over {
                with_gate(window, cx, |gate, at| {
                    gate.enter(enter_id.clone());
                    if let Some(b) = bounds.get() {
                        gate.place(enter_id.clone(), Shown { spec: spec.clone(), frame: Frame::of(b) }, at);
                    }
                });
                wake_at_deadline(window, cx);
            } else {
                with_gate(window, cx, |gate, at| gate.leave(&enter_id, at));
            }
            window.refresh();
        });
    element.child(watch).on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
        with_gate(window, cx, |gate, at| gate.press(press_id.clone(), at));
        window.refresh();
    })
}

use gpui::Div;

/// The control behind `id` is no longer drawn: its tooltip goes with it,
/// though the pointer never left it.
pub fn forget_tooltip(id: impl Into<ElementId>, window: &Window, cx: &mut App) {
    let id = id.into();
    with_gate(window, cx, |gate, at| gate.forget(&id, at));
}

/// Puts the window's tooltip away (a press elsewhere, a scroll, a drag).
pub fn dismiss_tooltip(window: &mut Window, cx: &mut App) {
    with_gate(window, cx, |gate, at| gate.dismiss(at));
    window.refresh();
}

/// Where a tooltip `size` big goes under its control (above it when
/// there's no room below), centred on it and kept inside the window.
pub fn place_tooltip(frame: Frame, size: (f32, f32), bounds: (f32, f32)) -> (f32, f32) {
    let gap = space::XS + space::HAIR;
    let below = frame.y + frame.height + gap;
    let top = if below + size.1 > bounds.1 - space::SM { frame.y - gap - size.1 } else { below };
    let left = (frame.x + frame.width / 2.0 - size.0 / 2.0).min(bounds.0 - size.0 - space::SM).max(space::SM);
    (left, top.max(space::SM))
}

fn line_width(content: &SharedString, size: f32, weight: FontWeight, window: &Window) -> f32 {
    let mut style = window.text_style();
    style.font_weight = weight;
    let run = TextRun {
        len: content.len(),
        font: style.font(),
        // Measuring only: the colour is never drawn.
        color: gpui::Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(window.text_system().shape_line(content.clone(), px(size), &[run], None).width)
}

/// The window's tooltip, drawn above everything: put it last in the
/// window's root. `suppress` while a tab's hover card shows; `active` is
/// whether the window is in front.
pub fn tooltip_layer(bounds: (f32, f32), suppress: bool, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let theme = theme(cx);
    let active = window.is_window_active();
    let id = window.window_handle().window_id();
    // A resize moves the controls out from under the tooltip; so does the
    // window going to the back.
    let changed = {
        let tips = cx.default_global::<Tips>();
        let entry = tips.windows.get_mut(&id);
        entry.is_some_and(|tips| {
            let changed = tips.size != bounds || (tips.active && !active);
            tips.size = bounds;
            tips.active = active;
            changed
        })
    };
    if changed || suppress {
        with_gate(window, cx, |gate, at| gate.dismiss(at));
    }
    let shown = with_gate(window, cx, |gate, _| gate.shown().map(|(_, shown)| shown.clone()));
    let progress = use_presence("tooltip", shown.is_some(), presence::FADE, theme.reduce_motion, window, cx);
    let kept = use_latest("tooltip-latest", shown, window, cx);
    let (Some(progress), Some(Shown { spec, frame })) = (progress, kept) else {
        return div().into_any_element();
    };

    // Measure it as it will draw, to place it.
    let pad_x = space::SM;
    let pad_y = space::XS + space::HAIR;
    let cap = geometry::KEYCAP;
    let label = font::size::LABEL;
    let mut width = line_width(&spec.text, label, FontWeight(font::weight::REGULAR), window);
    if !spec.keys.is_empty() {
        width += space::SM + (spec.keys.len() - 1) as f32 * space::HAIR;
        for key in &spec.keys {
            let text = line_width(key, font::size::CAPTION, FontWeight(font::weight::SEMIBOLD), window);
            width += cap.max(text + 2. * (space::XS + geometry::HAIRLINE));
        }
    }
    if let Some(detail) = &spec.detail {
        width = width.max(line_width(detail, font::size::CAPTION, FontWeight(font::weight::REGULAR), window));
    }
    let limit = geometry::TOOLTIP.min((bounds.0 - 2. * space::SM).max(0.));
    let width = (width + 2. * (pad_x + geometry::HAIRLINE)).ceil().min(limit);
    let height = (pad_y + geometry::HAIRLINE) * 2.0
        + font::line::LABEL.max(if spec.keys.is_empty() { 0.0 } else { cap })
        + spec.detail.as_ref().map_or(0.0, |_| font::line::CAPTION);
    let (left, top) = place_tooltip(frame, (width, height), bounds);
    let (opacity, _, _) = presence::FADE.style(progress, false);

    let line = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_t(Space::Sm)
        .child(spoken(
            text(spec.text.clone(), TextVariant::Label, None, &theme).font_weight(FontWeight(font::weight::REGULAR)),
            "tooltip-text",
            spec.text.clone(),
        ))
        .when(!spec.keys.is_empty(), |line| {
            line.child(div().flex_none().flex().flex_row().gap_t(Space::Hair).children(spec.keys.iter().cloned().map(KeyCap)))
        });
    let bubble = Panel::new()
        .fill(Role::SurfacePopoverSolid)
        .radius(Radius::Sm)
        .elevation(Elevation::Menu)
        .px(pt(pad_x))
        .py(pt(pad_y))
        .child(line)
        .children(spec.detail.map(|detail| {
            spoken(text(detail.clone(), TextVariant::Caption, Some(Role::TextSecondary), &theme), "tooltip-detail", detail)
        }));
    gpui::deferred(div().absolute().left(pt(left)).top(pt(top)).max_w(pt(limit)).opacity(opacity as f32).child(bubble))
        .with_priority(crate::surface::Level::Activity.order() as usize + 1)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tooltip_sits_under_its_control_or_above_when_there_is_no_room() {
        let window = (800.0, 600.0);
        let control = Frame::new(100.0, 10.0, 20.0, 20.0);
        let (left, top) = place_tooltip(control, (80.0, 26.0), window);
        assert_eq!(left, 110.0 - 40.0);
        assert_eq!(top, 30.0 + space::XS + space::HAIR);
        let low = Frame::new(780.0, 570.0, 20.0, 20.0);
        let (left, top) = place_tooltip(low, (80.0, 26.0), window);
        assert_eq!(left, 800.0 - 80.0 - space::SM);
        assert_eq!(top, 570.0 - space::XS - space::HAIR - 26.0);
        let tiny = (100., 50.);
        assert_eq!(place_tooltip(control, (80., 36.), tiny).1, space::SM);
    }
}

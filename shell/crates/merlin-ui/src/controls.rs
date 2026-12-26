//! Choice controls: `Toggle.tsx`, `Checkbox.tsx`, `Segmented.tsx`, and the
//! slider and picture choice of `Choice.tsx`.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, ElementId, Entity, FontWeight, KeyDownEvent, MouseButton, MouseMoveEvent,
    MouseUpEvent, Pixels, Role as AxRole, SharedString, Toggled, Window, canvas, div, fill, prelude::*,
};
use merlin_theme::Role;
use merlin_theme::motion::{Curve, duration, press_scale, spring};
use merlin_theme::tokens::{font, geometry, opacity, settings_geometry, space};

use crate::button::warmed;
use crate::glyph::{tick, tick_at};
use crate::icon::{IconSize, IconWeight, icon};
use crate::menu::{MenuItem, show_menu};
use crate::motion::{use_spring, use_tween};
use crate::press::Interaction;
use crate::style::{Radius, Space, TextVariant, Tokens, color, pt, text, theme};
use crate::surface::{Elevation, drop_shadow};

type OnChange<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;
type OnPress = Rc<dyn Fn(&mut Window, &mut App)>;

/// An on/off switch; its label is read as part of the control.
#[derive(IntoElement)]
pub struct Toggle {
    id: ElementId,
    label: SharedString,
    value: bool,
    disabled: bool,
    /// The Settings window's wider capsule.
    capsule: bool,
    on_change: Option<OnChange<bool>>,
}

debug_fields!(Toggle { id, label, value, disabled, capsule });

impl Toggle {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, value: bool) -> Self {
        Self { id: id.into(), label: label.into(), value, disabled: false, capsule: false, on_change: None }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn capsule(mut self, capsule: bool) -> Self {
        self.capsule = capsule;
        self
    }
    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Toggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let position = use_spring(
            (self.id.clone(), "thumb"),
            spring::SNAPPY,
            if self.value { 1.0 } else { 0.0 },
            theme.reduce_motion,
            window,
            cx,
        );
        let (width, height) = if self.capsule {
            (settings_geometry::SWITCH_WIDTH, settings_geometry::SWITCH_HEIGHT)
        } else {
            (geometry::TOGGLE_WIDTH, geometry::TOGGLE_HEIGHT)
        };
        // Held down, the thumb reaches towards the other end.
        let down = if self.disabled { 0.0 } else { 1.0 - interaction.scale(0.0, window, cx) };
        let (thumb, long, offset) = switch_thumb(width, height, position as f32, down);
        let value = self.value;
        // The track fills as the thumb crosses it.
        let track = theme.colors.get(Role::FillTrack).towards(theme.colors.get(Role::Accent), position.clamp(0.0, 1.0) as f32);
        let toggle = div()
            .id(self.id.clone())
            .role(AxRole::Switch)
            .aria_label(self.label.clone())
            .aria_toggled(if value { Toggled::True } else { Toggled::False })
            .aria_disabled(self.disabled)
            .flex_none()
            .w(pt(width))
            .h(pt(height))
            .radius(Radius::Pill)
            .pad(Space::Hair)
            .flex()
            .items_center()
            .bg(color(track))
            .when(self.disabled, |t| t.opacity(opacity::DISABLED))
            .when(!self.disabled, |t| t.cursor_pointer())
            .child(
                div()
                    .flex_none()
                    .w(pt(long))
                    .h(pt(thumb))
                    .radius(Radius::Pill)
                    .fill(Role::FillThumb, &theme)
                    .shadow(drop_shadow(Elevation::Tab, &theme))
                    .ml(pt(offset)),
            );
        let toggle = interaction.wire(toggle, !self.disabled);
        match (self.on_change, self.disabled) {
            (Some(change), false) => toggle.on_click(move |_, window, cx| change(!value, window, cx)),
            _ => toggle,
        }
    }
}

/// How much longer a switch's thumb is while it is held down.
const THUMB_REACH: f32 = 0.27;

/// The thumb's height, its length and where it starts, `down` of the way
/// into a press: equal insets at both ends, including the overshoot of the
/// springs.
fn switch_thumb(width: f32, height: f32, position: f32, down: f32) -> (f32, f32, f32) {
    let thumb = height - space::HAIR * 2.0;
    let reach = thumb * THUMB_REACH * down.clamp(0.0, 1.0);
    (thumb, thumb + reach, (width - height - reach) * position.clamp(0.0, 1.0))
}

/// How large a checkbox's fill is as it starts to spread.
const CHECK_FROM: f32 = 0.4;

/// A checkbox with its label; the whole row toggles it.
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    label: SharedString,
    value: bool,
    disabled: bool,
    on_change: Option<OnChange<bool>>,
}

debug_fields!(Checkbox { id, label, value, disabled });

impl Checkbox {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, value: bool) -> Self {
        Self { id: id.into(), label: label.into(), value, disabled: false, on_change: None }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let value = self.value;
        let side = pt(geometry::ICON_SMALL + space::XS);
        let reduce = theme.reduce_motion;
        // The box fills from its middle, then the tick draws itself.
        let filled = use_spring((self.id.clone(), "fill"), spring::pop(), if value { 1.0 } else { 0.0 }, reduce, window, cx);
        let length = if value { duration::TICK_DELAY + duration::TICK } else { duration::FAST };
        let drawn =
            use_tween((self.id.clone(), "tick"), if value { 1.0 } else { 0.0 }, length, Curve::Linear, reduce, window, cx);
        let drawn = if value { tick_at(length.mul_f64(drawn), reduce).0 } else { drawn };
        let shown = filled.clamp(0.0, 1.0) as f32;
        let edge = theme.colors.get(Role::BorderStrong).towards(theme.colors.get(Role::Accent), shown);
        let press = if self.disabled { 1.0 } else { interaction.scale(press_scale::ICON, window, cx) };
        let row = div()
            .id(self.id.clone())
            .role(AxRole::CheckBox)
            .aria_label(self.label.clone())
            .aria_toggled(if value { Toggled::True } else { Toggled::False })
            .aria_disabled(self.disabled)
            .flex()
            .flex_row()
            .items_center()
            .gap_t(Space::Sm)
            .when(self.disabled, |r| r.opacity(opacity::DISABLED))
            .when(!self.disabled, |r| r.cursor_pointer())
            .child(
                div()
                    .flex_none()
                    .size(side)
                    .relative()
                    .radius(Radius::Xs)
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border(pt(geometry::HAIRLINE))
                    .border_color(color(edge))
                    .scale(press)
                    .when(shown > 0.0, |square| {
                        square.child(
                            div()
                                .absolute()
                                .inset_0()
                                .radius(Radius::Xs)
                                .fill(Role::Accent, &theme)
                                .opacity((shown * 2.0).min(1.0))
                                .scale(CHECK_FROM + (1.0 - CHECK_FROM) * filled as f32),
                        )
                    })
                    .child(div().relative().child(tick(drawn, IconSize::Small, Role::TextOnAccent, &theme))),
            )
            .child(text(self.label.clone(), TextVariant::Body, None, &theme).min_w_0());
        let row = interaction.wire(row, !self.disabled);
        match (self.on_change, self.disabled) {
            (Some(change), false) => row.on_click(move |_, window, cx| change(!value, window, cx)),
            _ => row,
        }
    }
}

/// One option of a [`Segmented`] control.
#[derive(Clone, Debug, PartialEq)]
pub struct Segment<T> {
    pub value: T,
    pub label: SharedString,
    pub icon: Option<SharedString>,
}

impl<T> Segment<T> {
    pub fn new(value: T, label: impl Into<SharedString>) -> Self {
        Self { value, label: label.into(), icon: None }
    }
    pub fn icon(mut self, symbol: impl Into<SharedString>) -> Self {
        self.icon = Some(symbol.into());
        self
    }
}

/// Interpolate between this frame's segment bounds. A reflow must never
/// slide the thumb across a row break or outside the padded track.
fn segment_thumb(segments: &[Bounds<Pixels>], selected: usize, position: f32) -> Option<Bounds<Pixels>> {
    let target = *segments.get(selected)?;
    let position = position.clamp(0.0, (segments.len() - 1) as f32);
    let from = segments[position.floor() as usize];
    let to = segments[position.ceil() as usize];
    if from.origin.y != target.origin.y || to.origin.y != target.origin.y {
        return Some(target);
    }
    let mut thumb = target;
    let t = position.fract();
    thumb.origin.x = from.origin.x + (to.origin.x - from.origin.x) * t;
    thumb.size.width = from.size.width + (to.size.width - from.size.width) * t;
    Some(thumb)
}

/// One choice from a short list, shown inline. The chosen segment's thumb
/// slides to a new choice on the snappy spring, as Ardia's and AppKit's do;
/// with reduced motion it moves at once.
#[derive(IntoElement)]
pub struct Segmented<T: Clone + PartialEq + 'static> {
    id: ElementId,
    label: SharedString,
    value: T,
    options: Vec<Segment<T>>,
    disabled: bool,
    on_change: Option<OnChange<T>>,
}

impl<T: Clone + PartialEq + std::fmt::Debug + 'static> std::fmt::Debug for Segmented<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Segmented")
            .field("id", &self.id)
            .field("value", &self.value)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl<T: Clone + PartialEq + 'static> Segmented<T> {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, value: T, options: Vec<Segment<T>>) -> Self {
        Self { id: id.into(), label: label.into(), value, options, disabled: false, on_change: None }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_change(mut self, handler: impl Fn(T, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl<T: Clone + PartialEq + 'static> RenderOnce for Segmented<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let chosen_index = self.options.iter().position(|o| o.value == self.value);
        let position = use_spring(
            (self.id.clone(), "selection"),
            spring::SNAPPY,
            chosen_index.unwrap_or_default() as f64,
            theme.reduce_motion,
            window,
            cx,
        ) as f32;
        // Prepaint supplies the actual, pixel-snapped frames, including
        // padding and scrolling. Draw behind the labels in the same frame.
        let thumb = Rc::new(Cell::new(None::<Bounds<Pixels>>));
        let paint = thumb.clone();
        let ink = color(theme.colors.get(Role::FillSelectedStrong));
        let background = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                if let Some(bounds) = paint.get() {
                    window.paint_quad(fill(bounds, ink).corner_radii(bounds.size.height / 2.0));
                }
            },
        )
        .absolute()
        .inset_0();
        let mut segments: Vec<AnyElement> = Vec::with_capacity(self.options.len());
        for (index, option) in self.options.iter().enumerate() {
            let selected = Some(index) == chosen_index;
            let segment_id = ElementId::from(index);
            let warm_id = ElementId::from((self.id.clone(), SharedString::from(format!("segment-{index}"))));
            let interaction = Interaction::of(&warm_id, window, cx);
            let over = !self.disabled && !selected && interaction.hovered(cx);
            let warm = warmed(&warm_id, Role::FillTransparent, Role::FillHover, over, &theme, window, cx);
            let mut segment = div()
                .id(segment_id)
                .role(AxRole::RadioButton)
                .aria_label(option.label.clone())
                .aria_selected(selected)
                .aria_disabled(self.disabled)
                .flex_none()
                .max_w_full()
                .px(pt(space::MD))
                .min_h(pt(geometry::CONTROL - space::XS))
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_t(Space::Xs)
                .radius(Radius::Pill)
                .bg(warm)
                .when(!self.disabled && !selected, Styled::cursor_pointer);
            segment = interaction.watch_hover(segment);
            if let Some(symbol) = &option.icon {
                segment = segment.child(icon(
                    symbol.clone(),
                    Role::TextPrimary,
                    IconSize::Small,
                    IconWeight::Regular,
                    &theme,
                    window,
                    cx,
                ));
            }
            // Keep each hit target the same width when selection changes.
            segment = segment.child(
                text(option.label.clone(), TextVariant::Body, None, &theme)
                    .font_weight(FontWeight(font::weight::MEDIUM))
                    .min_w_0(),
            );
            if let (Some(change), false) = (&self.on_change, self.disabled) {
                let change = change.clone();
                let value = option.value.clone();
                segment = segment.on_click(move |_, window, cx| change(value.clone(), window, cx));
            }
            segments.push(segment.into_any_element());
        }
        div()
            .on_children_prepainted(move |bounds, _, _| {
                // The first child is the background, the rest are the buttons.
                thumb.set(chosen_index.and_then(|index| segment_thumb(&bounds[1..], index, position)));
            })
            .id(self.id)
            .role(AxRole::RadioGroup)
            .aria_label(self.label)
            .relative()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_t(Space::Hair)
            .pad(Space::Hair)
            .rounded(pt(geometry::CONTROL / 2.0))
            .fill(Role::FillControl, &theme)
            .max_w_full()
            .min_w_0()
            .self_center()
            .when(self.disabled, |s| s.opacity(opacity::DISABLED))
            .child(background)
            .children(segments)
    }
}

/// A pop-up button: the chosen value with ⌃⌄, opening a native menu of
/// the choices with the current one ticked, as Ardia's settings rows have.
#[derive(IntoElement)]
pub struct PopUp {
    id: ElementId,
    label: SharedString,
    value: SharedString,
    options: Vec<(SharedString, SharedString)>,
    disabled: bool,
    on_change: Option<OnChange<SharedString>>,
}

debug_fields!(PopUp { id, label, value, options, disabled });

impl PopUp {
    /// `options` are (value, title) pairs.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
        options: Vec<(SharedString, SharedString)>,
    ) -> Self {
        Self { id: id.into(), label: label.into(), value: value.into(), options, disabled: false, on_change: None }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_change(mut self, handler: impl Fn(SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for PopUp {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let focused = interaction.focus.is_focused(window);
        let current = self
            .options
            .iter()
            .find(|(value, _)| *value == self.value)
            .map(|(_, title)| title.clone())
            .unwrap_or_else(|| self.value.clone());
        let over = !self.disabled && interaction.hovered(cx);
        let plate = warmed(&self.id, Role::FillControl, Role::FillControlHover, over, &theme, window, cx);
        let button = div()
            .id(self.id.clone())
            .role(AxRole::ComboBox)
            .aria_label(SharedString::from(format!("{}: {current}", self.label)))
            .aria_disabled(self.disabled)
            .flex()
            .flex_row()
            .items_center()
            .gap_t(Space::Sm)
            .max_w_full()
            .min_h(pt(geometry::CONTROL))
            .pad_left(Space::Xs)
            .radius(Radius::Pill)
            .border(pt(geometry::HAIRLINE))
            .border_color(color(theme.colors.get(if focused { Role::FocusRing } else { Role::FillTransparent })))
            .when(self.disabled, |b| b.opacity(opacity::DISABLED))
            .when(!self.disabled, |b| b.cursor_pointer())
            .child(
                text(current, TextVariant::Body, None, &theme)
                    .font_weight(FontWeight(font::weight::MEDIUM))
                    .truncate()
                    .flex_shrink_1(),
            )
            .child(
                div()
                    .flex_none()
                    .size(pt(geometry::ICON_LARGE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .radius(Radius::Pill)
                    .bg(plate)
                    .child(icon(
                        "chevron.up.chevron.down",
                        Role::IconPrimary,
                        IconSize::Chevron,
                        IconWeight::Semibold,
                        &theme,
                        window,
                        cx,
                    )),
            );
        let button = interaction.wire(button, !self.disabled);
        let (Some(change), false) = (self.on_change, self.disabled) else {
            return button;
        };
        let value = self.value.clone();
        let options = self.options.clone();
        let handle = window.window_handle();
        button.on_click(move |_, _, cx| {
            let items =
                options.iter().map(|(id, title)| MenuItem::action(id.clone(), title.clone()).checked(*id == value)).collect();
            let change = change.clone();
            let value = value.clone();
            show_menu(
                items,
                move |chosen, cx| {
                    if let Some(chosen) = chosen.filter(|chosen| *chosen != value) {
                        let _ = handle.update(cx, |_, window, cx| change(chosen, window, cx));
                    }
                },
                cx,
            );
        })
    }
}

/// How far one arrow key or VoiceOver step moves a 0 to 1 slider.
pub const SLIDER_STEP: f64 = 0.1;

/// The value one step up or down from `value`, on the tenths (`slider.ts`);
/// `None` when nothing should change.
pub fn stepped_value(value: f64, up: bool, disabled: bool) -> Option<f64> {
    if disabled {
        return None;
    }
    let delta = if up { SLIDER_STEP } else { -SLIDER_STEP };
    let next = (((value + delta) * 10.0).round() / 10.0).clamp(0.0, 1.0);
    (next != value).then_some(next)
}

/// Where along a slider of `width` a point `x` from its left edge puts it.
pub fn slider_value_at(x: f32, width: f32) -> f64 {
    let thumb = geometry::SLIDER_THUMB;
    f64::from((x - thumb / 2.0) / (width - thumb).max(1.0)).clamp(0.0, 1.0)
}

/// Where a slider's thumb is at `value`, from its left edge.
pub fn slider_place(value: f32, width: f32) -> f32 {
    geometry::SLIDER_THUMB / 2.0 + (width - geometry::SLIDER_THUMB) * value
}

/// A 0 to 1 slider. It reports while dragged; `label` and `value_text` are
/// read by VoiceOver, and the arrow keys move it by a tenth.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    label: SharedString,
    value: f64,
    value_text: SharedString,
    disabled: bool,
    face: Option<(f32, f32, SliderFace)>,
    on_change: Option<OnChange<f64>>,
}

/// Draws a slider at its value over its bounds, in place of track and thumb.
type SliderFace = Rc<dyn Fn(Bounds<Pixels>, &mut Window)>;

debug_fields!(Slider { id, label, value, value_text, disabled });

impl Slider {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: f64,
        value_text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value,
            value_text: value_text.into(),
            disabled: false,
            face: None,
            on_change: None,
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Draws itself, `width` by `height`. The value runs between half a
    /// thumb from either end, as a plain one's does (`slider_place`).
    pub fn face(mut self, width: f32, height: f32, paint: impl Fn(Bounds<Pixels>, &mut Window) + 'static) -> Self {
        self.face = Some((width, height, Rc::new(paint)));
        self
    }
    pub fn on_change(mut self, handler: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let thumb = geometry::SLIDER_THUMB;
        let (width, height) = self.face.as_ref().map_or((geometry::SLIDER, thumb), |(width, height, _)| (*width, *height));
        let travel = (width - thumb).max(1.0);
        let value = self.value.clamp(0.0, 1.0) as f32;
        let slider = div()
            .id(self.id.clone())
            .role(AxRole::Slider)
            .aria_label(self.label.clone())
            .aria_value(self.value_text.clone())
            .aria_numeric_value(self.value)
            .aria_numeric_value_step(SLIDER_STEP)
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(1.0)
            .aria_disabled(self.disabled)
            .relative()
            .flex_none()
            .w(pt(width))
            .h(pt(height))
            .flex()
            .flex_col()
            .justify_center()
            .when(self.disabled, |s| s.opacity(opacity::DISABLED));
        let slider = match self.face {
            Some((_, _, paint)) => {
                slider.child(canvas(|_, _, _| {}, move |bounds, (), window, _| paint(bounds, window)).absolute().inset_0())
            }
            None => slider
                .child(
                    div().h(pt(geometry::SLIDER_TRACK)).radius(Radius::Pill).fill(Role::FillTrack, &theme).child(
                        div()
                            .w(pt(thumb / 2.0 + travel * value))
                            .h(pt(geometry::SLIDER_TRACK))
                            .radius(Radius::Pill)
                            .fill(Role::Accent, &theme),
                    ),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left(pt(travel * value))
                        .size(pt(thumb))
                        .radius(Radius::Pill)
                        .fill(Role::FillThumb, &theme)
                        .border(pt(geometry::HAIRLINE))
                        .border_color(color(theme.colors.get(Role::BorderStrong))),
                ),
        };
        let slider = slider.track_focus(&interaction.focus);
        let (Some(change), false) = (self.on_change, self.disabled) else {
            return slider;
        };
        let current = self.value;
        let on_key = change.clone();
        let (on_increment, on_decrement) = (change.clone(), change.clone());
        // A slider follows the pointer from the first movement, including
        // outside its bounds. Keep the track from mouse-down across redraws
        // so a changing percentage label cannot move the thumb under it.
        let frame = Rc::new(Cell::new(None::<Bounds<Pixels>>));
        let record = frame.clone();
        let drag: Entity<Option<(Bounds<Pixels>, Pixels)>> = window.use_keyed_state((self.id, "drag"), cx, |_, _| None);
        let active = drag.clone();
        let update = change.clone();
        let follow = move |x: Pixels, release: bool, window: &mut Window, cx: &mut App| {
            let Some((track, last)) = *active.read(cx) else { return };
            active.update(cx, |drag, _| *drag = (!release).then_some((track, x)));
            if x != last {
                update(slider_value_at((x - track.origin.x).into(), track.size.width.into()), window, cx);
            }
        };
        let tracking = canvas(
            move |bounds, _, _| record.set(Some(bounds)),
            move |_, _, window, _| {
                let moving = follow.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && event.dragging() {
                        moving(event.position.x, false, window, cx);
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        follow(event.position.x, true, window, cx);
                    }
                });
            },
        )
        .absolute()
        .inset_0();
        slider
            .child(tracking)
            // VoiceOver's increment and decrement step it as the arrow keys do.
            .on_a11y_action(gpui::accesskit::Action::Increment, move |_, window, cx| {
                if let Some(next) = stepped_value(current, true, false) {
                    on_increment(next, window, cx);
                }
            })
            .on_a11y_action(gpui::accesskit::Action::Decrement, move |_, window, cx| {
                if let Some(next) = stepped_value(current, false, false) {
                    on_decrement(next, window, cx);
                }
            })
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                let Some(bounds) = frame.get() else { return };
                cx.stop_propagation();
                window.focus(&interaction.focus, cx);
                drag.update(cx, |drag, _| *drag = Some((bounds, event.position.x)));
                let x = f32::from(event.position.x - bounds.origin.x);
                change(slider_value_at(x, bounds.size.width.into()), window, cx);
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let up = match event.keystroke.key.as_str() {
                    "right" => true,
                    "left" => false,
                    _ => return,
                };
                if let Some(next) = stepped_value(current, up, false) {
                    on_key(next, window, cx);
                    cx.stop_propagation();
                }
            })
    }
}

/// A choice shown as a picture with its name under it (a window style, an
/// address bar placement, an app icon). The chosen one has an accent ring.
#[derive(IntoElement)]
pub struct PictureChoice {
    id: ElementId,
    title: SharedString,
    selected: bool,
    icon_size: bool,
    picture: Option<AnyElement>,
    on_click: Option<OnPress>,
}

debug_fields!(PictureChoice { id, title, selected, icon_size });

impl PictureChoice {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, selected: bool) -> Self {
        Self { id: id.into(), title: title.into(), selected, icon_size: false, picture: None, on_click: None }
    }
    /// An app icon's square rather than a card.
    pub fn icon_size(mut self) -> Self {
        self.icon_size = true;
        self
    }
    pub fn picture(mut self, picture: impl IntoElement) -> Self {
        self.picture = Some(picture.into_any_element());
        self
    }
    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for PictureChoice {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let (outer, frame_w, frame_h, corner) = if self.icon_size {
            (
                geometry::APP_ICON + space::LG,
                geometry::APP_ICON + space::SM,
                geometry::APP_ICON + space::SM,
                merlin_theme::tokens::radius::CARD + space::HAIR,
            )
        } else {
            (
                geometry::PICTURE_CHOICE,
                geometry::PICTURE_CHOICE,
                geometry::PICTURE_CHOICE_HEIGHT,
                merlin_theme::tokens::radius::CARD,
            )
        };
        let selected = self.selected;
        let rest_border = color(theme.colors.get(if selected { Role::Accent } else { Role::BorderDefault }));
        let hover_border = color(theme.colors.get(Role::BorderStrong));
        let choice = div()
            .id(self.id.clone())
            .role(AxRole::RadioButton)
            .aria_label(self.title.clone())
            .aria_selected(selected)
            .flex()
            .flex_col()
            .items_center()
            .gap_t(Space::Sm)
            .w(pt(outer))
            .child(
                div()
                    .id((self.id.clone(), "picture"))
                    .w(pt(frame_w))
                    .h(pt(frame_h))
                    .rounded(pt(corner))
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .border(pt(if selected { geometry::FOCUS_RING } else { geometry::HAIRLINE }))
                    .border_color(rest_border)
                    .when(!selected, |p| p.hover(move |s| s.border_color(hover_border)))
                    .children(self.picture),
            )
            .child(
                text(
                    self.title.clone(),
                    TextVariant::Label,
                    Some(if selected { Role::TextPrimary } else { Role::TextSecondary }),
                    &theme,
                )
                .text_center()
                .truncate(),
            );
        match self.on_click {
            Some(click) => choice.on_click(move |_, window, cx| click(window, cx)),
            None => choice,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_knobs_are_round_and_stop_at_symmetric_insets() {
        for (width, height) in [
            (settings_geometry::SWITCH_WIDTH, settings_geometry::SWITCH_HEIGHT),
            (geometry::TOGGLE_WIDTH, geometry::TOGGLE_HEIGHT),
        ] {
            for down in [0.0, 0.5, 1.1] {
                let (thumb, long, start) = switch_thumb(width, height, -0.02, down);
                let (_, _, end) = switch_thumb(width, height, 1.02, down);
                assert_eq!(start, 0.0);
                assert_eq!(thumb + 2.0 * space::HAIR, height);
                assert!((end + long + 2.0 * space::HAIR - width).abs() < 1e-3);
                assert_eq!(long == thumb, down == 0.0, "only a press reaches");
            }
        }
    }

    #[test]
    fn segment_highlight_uses_the_current_padded_bounds_even_after_a_wrap() {
        let frame = |x, y, w| Bounds::new(gpui::point(pt(x), pt(y)), gpui::size(pt(w), pt(24.0)));
        let frames = [frame(102.0, 52.0, 88.0), frame(192.0, 52.0, 64.0), frame(102.0, 78.0, 80.0)];
        assert_eq!(segment_thumb(&frames, 0, -0.01), Some(frames[0]));
        assert_eq!(segment_thumb(&frames, 1, 0.5), Some(frame(147.0, 52.0, 76.0)));
        assert_eq!(segment_thumb(&frames, 1, 1.0), Some(frames[1]));
        assert_eq!(segment_thumb(&frames, 2, 1.5), Some(frames[2]));
        assert_eq!(segment_thumb(&[], 0, 0.0), None);
    }

    #[test]
    fn steps_on_the_tenths_within_the_range() {
        assert_eq!(stepped_value(0.5, true, false), Some(0.6));
        assert_eq!(stepped_value(0.55, false, false), Some(0.5));
        assert_eq!(stepped_value(1.0, true, false), None);
        assert_eq!(stepped_value(0.0, false, false), None);
        assert_eq!(stepped_value(0.5, true, true), None);
    }

    #[test]
    fn a_press_on_the_track_lands_under_the_thumbs_centre() {
        let thumb = geometry::SLIDER_THUMB;
        assert_eq!(slider_value_at(thumb / 2.0, geometry::SLIDER), 0.0);
        assert_eq!(slider_value_at(geometry::SLIDER - thumb / 2.0, geometry::SLIDER), 1.0);
        assert_eq!(slider_value_at(-40.0, geometry::SLIDER), 0.0);
    }
}

//! Choice controls: `Toggle.tsx`, `Checkbox.tsx`, `Segmented.tsx`, and the
//! picture choice of `Choice.tsx`. The slider has a file of its own.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, ElementId, Entity, FontWeight, KeyDownEvent, MouseButton, MouseMoveEvent,
    MouseUpEvent, Pixels, Role as AxRole, SharedString, Toggled, Window, canvas, div, fill, point, prelude::*, size,
};
use merlin_theme::Role;
use merlin_theme::motion::controls::{self as motion, Gait};
use merlin_theme::motion::{Curve, duration, press_scale, spring};
use merlin_theme::tokens::{font, geometry, opacity, settings_geometry, space};

use crate::button::warmed;
use crate::feel::Pace;
use crate::glyph::{tick, tick_at};
use crate::icon::{IconSize, IconWeight, icon};
use crate::motion::{use_spring, use_tween};
use crate::press::Interaction;
use crate::reach::{Reach, thinned};
use crate::style::{Radius, Space, TextVariant, Tokens, color, pt, text, theme};
use crate::surface::{Elevation, drop_shadow};

pub use crate::pop_up::PopUp;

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

/// A switch's thumb between frames: where it is, and the hand on it.
#[derive(Debug)]
struct Throw {
    thumb: Reach,
    /// Where the pointer went down on it, until it is let go.
    grip: Option<Pixels>,
    pace: Pace,
    /// The pointer has moved far enough to have taken the thumb along.
    dragged: bool,
    /// The click that ends a drag is none.
    swallow: bool,
}

impl Throw {
    fn at(start: f32, long: f32) -> Self {
        let thumb = Reach::at(f64::from(start), f64::from(start + long));
        Self { thumb, grip: None, pace: Pace::default(), dragged: false, swallow: false }
    }
}

/// Sends a thumb `long` points long to `start` and lets it draw together.
fn aim_thumb(thumb: &mut Reach, start: f32, long: f32, gait: Gait) {
    thumb.aim(f64::from(start), f64::from(start + long), gait);
}

/// Listens for a hand that drags the thumb of `throw`, in a track it fills.
/// `travel` is how far the thumb goes, `long` how long it is at rest.
fn thrown(throw: Entity<Throw>, value: bool, travel: f32, long: f32, change: OnChange<bool>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let moving = throw.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture || !event.dragging() || moving.read(cx).grip.is_none() {
                    return;
                }
                moving.update(cx, |throw, cx| {
                    let x = event.position.x;
                    throw.pace.feed(x.into(), Instant::now());
                    let far = throw.grip.map_or(0.0, |from| f32::from(x - from).abs());
                    if !throw.dragged && far < motion::switch::DRAG {
                        return;
                    }
                    throw.dragged = true;
                    let start = f32::from(x - bounds.left()) - space::HAIR - long / 2.0;
                    aim_thumb(&mut throw.thumb, start.clamp(0.0, travel), long, Gait::whole(spring::keep_up()));
                    cx.notify();
                });
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || event.button != MouseButton::Left || throw.read(cx).grip.is_none() {
                    return;
                }
                let on = throw.update(cx, |throw, cx| {
                    throw.grip = None;
                    if !std::mem::take(&mut throw.dragged) {
                        return None;
                    }
                    throw.swallow = bounds.contains(&event.position);
                    let speed = throw.pace.speed(Instant::now());
                    let (start, end) = throw.thumb.edges();
                    let on = side_thrown_to(speed, (start + end) as f32 / 2.0, (travel + long) / 2.0);
                    let to = if on { travel } else { 0.0 };
                    throw.thumb.throw(f64::from(to), f64::from(to + long), f64::from(speed), motion::switch::gait());
                    cx.notify();
                    Some(on)
                });
                if let Some(on) = on.filter(|on| *on != value) {
                    change(on, window, cx);
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

/// Which side a thumb let go at `speed` with its middle at `at` ends on: the
/// one it was flicked to, else the nearer one. True for on.
fn side_thrown_to(speed: f32, at: f32, middle: f32) -> bool {
    if speed.abs() > motion::switch::FLICK { speed > 0.0 } else { at > middle }
}

impl RenderOnce for Toggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let (width, height) = if self.capsule {
            (settings_geometry::SWITCH_WIDTH, settings_geometry::SWITCH_HEIGHT)
        } else {
            (geometry::TOGGLE_WIDTH, geometry::TOGGLE_HEIGHT)
        };
        let (thumb, travel) = (height - space::HAIR * 2.0, width - height);
        let value = self.value;
        let rest = if value { travel } else { 0.0 };
        let throw = window.use_keyed_state((self.id.clone(), "thumb"), cx, |_, _| Throw::at(rest, thumb));
        let (edges, moving) = throw.update(cx, |throw, _| {
            if !throw.dragged {
                if theme.reduce_motion {
                    throw.thumb.jump(f64::from(rest), f64::from(rest + thumb));
                } else {
                    aim_thumb(&mut throw.thumb, rest, thumb, motion::switch::gait());
                }
            }
            (throw.thumb.tick(Instant::now()), throw.thumb.moving())
        });
        if moving {
            window.request_animation_frame();
        }
        // Held down, the thumb reaches towards the other end.
        let down = if self.disabled { 0.0 } else { 1.0 - interaction.scale(0.0, window, cx) };
        let look = switch_thumb(thumb, travel, (edges.0 as f32, edges.1 as f32), down);
        // The track fills as the thumb crosses it.
        let track = theme.colors.get(Role::FillTrack).towards(theme.colors.get(Role::Accent), look.crossed);
        let toggle = div()
            .id(self.id.clone())
            .role(AxRole::Switch)
            .aria_label(self.label.clone())
            .aria_toggled(if value { Toggled::True } else { Toggled::False })
            .aria_disabled(self.disabled)
            .relative()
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
                    .w(pt(look.long))
                    .h(pt(thumb))
                    .radius(Radius::Pill)
                    .fill(Role::FillThumb, &theme)
                    .shadow(drop_shadow(Elevation::Tab, &theme))
                    .when(look.thin < 1.0, |thumb| thumb.scale_xy(1.0, look.thin))
                    .ml(pt(look.start)),
            );
        let toggle = interaction.wire(toggle, !self.disabled);
        match (self.on_change, self.disabled) {
            (Some(change), false) => {
                let (grip, click) = (throw.clone(), throw.clone());
                toggle
                    .child(thrown(throw, value, travel, thumb, change.clone()))
                    .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                        grip.update(cx, |throw, _| {
                            throw.grip = Some(event.position.x);
                            throw.pace = Pace::start(event.position.x.into(), Instant::now());
                            (throw.dragged, throw.swallow) = (false, false);
                        });
                    })
                    .on_click(move |_, window, cx| {
                        if !click.update(cx, |throw, _| std::mem::take(&mut throw.swallow)) {
                            change(!value, window, cx);
                        }
                    })
            }
            _ => toggle,
        }
    }
}

/// How much longer a switch's thumb is while it is held down.
const THUMB_REACH: f32 = 0.27;

/// How a switch's thumb is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ThumbLook {
    start: f32,
    long: f32,
    /// Its height as a share of its own.
    thin: f32,
    /// How far across the track its middle is, 0 to 1.
    crossed: f32,
}

/// A thumb `thumb` across whose edges are at `edges`, `down` of the way into
/// a press: it keeps inside equal insets at both ends, whatever its springs
/// do, and thins while it is stretched.
fn switch_thumb(thumb: f32, travel: f32, edges: (f32, f32), down: f32) -> ThumbLook {
    let start = edges.0.clamp(0.0, travel);
    let end = edges.1.clamp(thumb, travel + thumb).max(start + thumb * LEAST_THUMB);
    let crossed = ((start + end - thumb) / 2.0 / travel.max(1.0)).clamp(0.0, 1.0);
    let thin = thinned(end - start, thumb, motion::switch::THIN);
    let reach = thumb * THUMB_REACH * down.clamp(0.0, 1.0);
    // It reaches from the side it is on.
    let (start, end) = (start - reach * crossed, end + reach * (1.0 - crossed));
    ThumbLook { start: start.max(0.0), long: end.min(travel + thumb) - start.max(0.0), thin, crossed }
}

/// The shortest a thumb gets as it is squeezed against an end.
const LEAST_THUMB: f32 = 0.75;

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

/// The plate behind the chosen segment: its edges along the row, from the
/// control's own left edge, so that nothing around it moves it.
#[derive(Debug)]
struct Plate {
    edges: Reach,
    chosen: Option<usize>,
    top: Pixels,
}

impl Plate {
    /// Sends it to segment `chosen`, which is at `target` from the control's
    /// corner. A new choice reaches over; one that only moved as the row was
    /// laid out again, or wrapped, is simply there.
    fn follow(&mut self, chosen: usize, target: Bounds<Pixels>, reduce: bool, now: Instant) -> (Bounds<Pixels>, bool) {
        let (start, end) = (f64::from(f32::from(target.left())), f64::from(f32::from(target.right())));
        if self.chosen.is_none() || reduce || self.top != target.top() {
            self.edges.jump(start, end);
        } else if self.chosen != Some(chosen) {
            self.edges.aim(start, end, motion::segments::gait());
        } else if self.edges.target() != (start, end) {
            self.edges.jump(start, end);
        }
        (self.chosen, self.top) = (Some(chosen), target.top());
        let (start, end) = self.edges.tick(now);
        let (start, end) = (start as f32, end as f32);
        let tall = f32::from(target.size.height);
        let thin = tall * thinned(end - start, target.size.width.into(), motion::segments::THIN);
        let drawn =
            Bounds::new(point(pt(start), target.top() + pt((tall - thin) / 2.0)), size(pt((end - start).max(0.0)), pt(thin)));
        (drawn, self.edges.moving())
    }
}

/// One choice from a short list, shown inline. The plate behind the chosen
/// one reaches over to a new choice and draws itself together there; with
/// reduced motion it is simply there. The arrow keys move the choice.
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
        let interaction = Interaction::of(&self.id, window, cx);
        let focused = !self.disabled && window.last_input_was_keyboard() && interaction.focus.is_focused(window);
        let state = window.use_keyed_state((self.id.clone(), "plate"), cx, |_, _| Plate {
            edges: Reach::at(0.0, 0.0),
            chosen: None,
            top: pt(0.0),
        });
        let reduce = theme.reduce_motion;
        // Prepaint supplies the actual, pixel-snapped frames, including
        // padding and scrolling. Draw behind the labels in the same frame.
        let plate = Rc::new(Cell::new(None::<Bounds<Pixels>>));
        let paint = plate.clone();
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
        let on_key = self.on_change.clone().filter(|_| !self.disabled);
        let values: Vec<T> = self.options.iter().map(|option| option.value.clone()).collect();
        let group = div()
            .on_children_prepainted(move |bounds, window, cx| {
                // The first child is the background, the rest are the buttons.
                let (Some(index), Some(own)) = (chosen_index, bounds.first()) else { return plate.set(None) };
                let Some(target) = bounds.get(index + 1) else { return plate.set(None) };
                let corner = own.origin;
                let target = Bounds::new(target.origin - corner, target.size);
                let (drawn, moving) = state.update(cx, |state, _| state.follow(index, target, reduce, Instant::now()));
                plate.set(Some(Bounds::new(drawn.origin + corner, drawn.size)));
                if moving {
                    window.request_animation_frame();
                }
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
            .when(focused, |s| s.border(pt(geometry::HAIRLINE)).border_color(color(theme.colors.get(Role::FocusRing))))
            .child(background)
            .children(segments);
        let Some(change) = on_key else { return group };
        group.track_focus(&interaction.focus).on_key_down(move |event: &KeyDownEvent, window, cx| {
            if event.keystroke.modifiers.modified() {
                return;
            }
            let onward = match event.keystroke.key.as_str() {
                "right" | "down" => true,
                "left" | "up" => false,
                _ => return,
            };
            if let Some(value) = neighbour(chosen_index, values.len(), onward).map(|index| values[index].clone()) {
                change(value, window, cx);
            }
            cx.stop_propagation();
        })
    }
}

/// The choice an arrow key goes to from `chosen` of `count`; none past an end.
pub(crate) fn neighbour(chosen: Option<usize>, count: usize, onward: bool) -> Option<usize> {
    match (chosen, onward) {
        (None, _) => (count > 0).then_some(0),
        (Some(index), true) => Some(index + 1).filter(|next| *next < count),
        (Some(index), false) => index.checked_sub(1),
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
    fn a_switchs_thumb_keeps_inside_equal_insets_at_both_ends() {
        for (width, height) in [
            (settings_geometry::SWITCH_WIDTH, settings_geometry::SWITCH_HEIGHT),
            (geometry::TOGGLE_WIDTH, geometry::TOGGLE_HEIGHT),
        ] {
            let (thumb, travel) = (height - 2.0 * space::HAIR, width - height);
            for down in [0.0, 0.5, 1.1] {
                let off = switch_thumb(thumb, travel, (-0.4, thumb - 0.4), down);
                let on = switch_thumb(thumb, travel, (travel + 0.4, travel + thumb + 0.4), down);
                assert_eq!((off.start, off.crossed), (0.0, 0.0));
                assert!((on.start + on.long - travel - thumb).abs() < 1e-3);
                assert_eq!(on.crossed, 1.0);
                assert_eq!(off.long > thumb, down > 0.0, "only a press reaches");
                assert!((on.long - off.long).abs() < 1e-3, "alike at both ends");
            }
        }
    }

    #[test]
    fn a_switchs_thumb_thins_while_it_is_stretched_and_is_never_squeezed_flat() {
        let stretched = switch_thumb(16.0, 16.0, (2.0, 30.0), 0.0);
        assert!(stretched.long == 28.0 && stretched.thin < 0.9 && stretched.thin >= 0.8);
        assert_eq!(switch_thumb(16.0, 16.0, (16.0, 32.0), 0.0).thin, 1.0);
        assert!(switch_thumb(16.0, 16.0, (15.0, 16.0), 0.0).long >= 16.0 * LEAST_THUMB);
    }

    #[test]
    fn a_flick_decides_the_side_and_a_slow_hand_takes_the_nearer_one() {
        assert!(side_thrown_to(400.0, 2.0, 16.0), "thrown to on from the off side");
        assert!(!side_thrown_to(-400.0, 30.0, 16.0));
        assert!(side_thrown_to(-20.0, 17.0, 16.0));
        assert!(!side_thrown_to(20.0, 15.0, 16.0));
    }

    fn frame(x: f32, y: f32, w: f32) -> Bounds<Pixels> {
        Bounds::new(point(pt(x), pt(y)), size(pt(w), pt(24.0)))
    }

    #[test]
    fn the_plate_reaches_over_to_a_new_choice_and_is_simply_there_after_a_wrap() {
        let now = Instant::now();
        let mut plate = Plate { edges: Reach::at(0.0, 0.0), chosen: None, top: pt(0.0) };
        let (first, second, wrapped) = (frame(2.0, 2.0, 88.0), frame(92.0, 2.0, 64.0), frame(2.0, 28.0, 80.0));
        assert_eq!(plate.follow(0, first, false, now), (first, false), "nothing moves as it first shows");
        let (drawn, moving) = plate.follow(1, second, false, now);
        assert!(moving && drawn.right() > first.right() && drawn.left() < second.left());
        assert_eq!(plate.follow(2, wrapped, false, now), (wrapped, false), "never across a row break");
        plate.follow(0, first, false, now);
        // The row is laid out again with the same choice.
        assert_eq!(plate.follow(0, frame(2.0, 2.0, 100.0), false, now), (frame(2.0, 2.0, 100.0), false));
        assert_eq!(plate.follow(1, second, true, now), (second, false), "with Reduce Motion it is there at once");
    }

    #[test]
    fn arrow_keys_stop_at_either_end() {
        assert_eq!(neighbour(Some(1), 3, true), Some(2));
        assert_eq!(neighbour(Some(2), 3, true), None);
        assert_eq!(neighbour(Some(0), 3, false), None);
        assert_eq!(neighbour(None, 3, false), Some(0));
        assert_eq!(neighbour(None, 0, true), None);
    }
}

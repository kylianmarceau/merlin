//! Popovers (`Popover.tsx`): a non-blocking surface attached to a control.
//! An arrow points at the control; it is Liquid Glass or solid as Settings
//! says. It grows out of its arrow, closes on Escape, on a press anywhere
//! outside it (the page included) and when the window loses focus, and
//! never dims or blocks the page. Closing, it folds back into its arrow. One
//! without an arrow may pour out of its button instead ([`crate::pour`]).
//!
//! Where the bubble goes and its outline are adapted from Ardia's
//! PopoverBubble. Copyright 2026 Mantra Patel. Licensed under Apache-2.0 (see NOTICE).

use std::rc::Rc;

use gpui::{AnyElement, App, ElementId, Role as AxRole, ScrollHandle, SharedString, Window, div, prelude::*, px};
use merlin_theme::Role;
use merlin_theme::chrome::panel_theme;
use merlin_theme::motion::{Presence, presence};
use merlin_theme::tokens::{geometry, space};
use smallvec::SmallVec;

use crate::dismiss::{self, CloseReason, OnClose};
use crate::give::{stretchy, use_give};
use crate::leaving::Ghost;
use crate::motion::use_presence;
use crate::pour::{Pour, Poured};
use crate::style::{Radius, ThemeScope, pt, theme};
use crate::surface::{Arrow, Elevation, Panel, PopoverSurface};

/// A rectangle in window points, top-left origin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Frame {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    /// A GPUI element's bounds as a frame.
    pub fn of(bounds: gpui::Bounds<gpui::Pixels>) -> Self {
        Self::new(bounds.origin.x.into(), bounds.origin.y.into(), bounds.size.width.into(), bounds.size.height.into())
    }
}

/// Where a popover opens from its control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Placement {
    #[default]
    BelowStart,
    BelowEnd,
    BelowCenter,
    AboveStart,
    AboveEnd,
    RightStart,
}

impl Placement {
    /// The corner a panel shares with its button, from the left and from the
    /// top: 0 is the one side and 1 the other.
    fn shares(self, upward: bool) -> (f32, f32) {
        let across = match self {
            Self::BelowEnd | Self::AboveEnd => 1.0,
            Self::BelowCenter => 0.5,
            Self::BelowStart | Self::AboveStart | Self::RightStart => 0.0,
        };
        (across, if upward { 1.0 } else { 0.0 })
    }
}

/// Where an arrowless popover goes: from its left, from the top or (when
/// it grows upwards) from the bottom, and how tall it may be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub left: f32,
    pub top: Option<f32>,
    pub bottom: Option<f32>,
    pub max_height: f32,
}

/// The gap between a control and its arrowless popover.
pub const POPOVER_GAP: f32 = space::XS + space::HAIR;

/// Where a popover `width` wide goes next to `anchor`, kept inside `bounds`
/// (width, height) (`placePopover`).
pub fn place_popover(anchor: Frame, width: f32, bounds: (f32, f32), placement: Placement, gap: f32) -> Place {
    use Placement::*;
    let (bw, bh) = bounds;
    let end = matches!(placement, BelowEnd | AboveEnd);
    let left = if end {
        anchor.x + anchor.width - width
    } else if placement == BelowCenter {
        anchor.x + anchor.width / 2.0 - width / 2.0
    } else if placement == RightStart {
        anchor.x + anchor.width + gap
    } else {
        anchor.x
    };
    let left = left.min(bw - width - space::SM).max(space::SM);
    if matches!(placement, AboveStart | AboveEnd) {
        // Grows upwards from just above the anchor.
        let bottom = bh - anchor.y + gap;
        return Place { left, top: None, bottom: Some(bottom), max_height: (anchor.y - gap - space::MD).max(0.0) };
    }
    let top = if placement == RightStart { anchor.y } else { anchor.y + anchor.height + gap };
    Place { left, top: Some(top), bottom: None, max_height: (bh - top - space::MD).max(0.0) }
}

/// Where a popover with an arrow goes (`placeBubble`, after Ardia).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubblePlace {
    pub width: f32,
    pub left: f32,
    pub top: Option<f32>,
    pub bottom: Option<f32>,
    pub arrow: Arrow,
    /// The arrow's tip from the popover's left.
    pub arrow_x: f32,
    /// How tall its content may be.
    pub room: f32,
}

/// Centred under (or over) its control and kept `POPOVER_MARGIN` inside the
/// window. Keep the arrow's base on the straight edge of the panel even
/// when its control sits right against a window corner.
pub fn place_bubble(anchor: Frame, width: f32, bounds: (f32, f32)) -> BubblePlace {
    let (bw, bh) = bounds;
    let margin = geometry::POPOVER_MARGIN;
    let w = width.min(bw - margin * 2.0).max(0.0);
    let centre = anchor.x + anchor.width / 2.0;
    let left = (centre - w / 2.0).min(bw - margin - w).max(margin);
    let shoulder = (Radius::Bubble.value() + geometry::ARROW_WIDTH / 2.0).min(w / 2.0);
    let arrow_x = (centre - left).clamp(shoulder, w - shoulder);
    if anchor.y + anchor.height / 2.0 > bh / 2.0 {
        let bottom = bh - anchor.y + geometry::ARROW_GAP;
        return BubblePlace {
            width: w,
            left,
            top: None,
            bottom: Some(bottom),
            arrow: Arrow::Bottom,
            arrow_x,
            room: anchor.y - geometry::ARROW_GAP - geometry::ARROW_HEIGHT - margin,
        };
    }
    let top = anchor.y + anchor.height + geometry::ARROW_GAP;
    BubblePlace {
        width: w,
        left,
        top: Some(top),
        bottom: None,
        arrow: Arrow::Top,
        arrow_x,
        room: bh - top - geometry::ARROW_HEIGHT - margin,
    }
}

/// Opens downwards from controls in the top half of the window and upwards
/// from those in the bottom half (`autoPlacement`).
pub fn auto_placement(anchor: Option<Frame>, height: f32, end: bool) -> Placement {
    let low = anchor.is_some_and(|a| a.y > height / 2.0);
    match (low, end) {
        (true, false) => Placement::AboveStart,
        (true, true) => Placement::AboveEnd,
        (false, false) => Placement::BelowStart,
        (false, true) => Placement::BelowEnd,
    }
}

/// How a popover looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopoverLook {
    /// An arrow pointing at the control.
    #[default]
    Bubble,
    /// A plain panel under the control.
    Plain,
    /// A card-cornered panel that scrolls, flush with the page.
    Flush,
}

/// A popover. Place it in a [`crate::surface::Level::Popover`] layer that
/// covers the window.
#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    open: bool,
    anchor: Option<Frame>,
    bounds: (f32, f32),
    placement: Placement,
    width: f32,
    kind: Presence,
    fill: Option<Role>,
    label: SharedString,
    on_close: OnClose,
    look: PopoverLook,
    instant: bool,
    leaving: bool,
    toggled_by_anchor: bool,
    button: Option<Frame>,
    corner_radius: Option<f32>,
    pours: Option<(Pour, Frame)>,
    children: SmallVec<[AnyElement; 2]>,
}

debug_fields!(Popover { id, open, anchor, bounds, placement, width, look, label });

impl Popover {
    /// A popover for the control at `anchor` in a window `bounds` big.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        open: bool,
        anchor: Option<Frame>,
        bounds: (f32, f32),
        on_close: impl Fn(CloseReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            open,
            anchor,
            bounds,
            placement: Placement::BelowStart,
            width: geometry::POPOVER,
            kind: presence::POPOVER,
            fill: None,
            label: label.into(),
            on_close: Rc::new(on_close),
            look: PopoverLook::Bubble,
            instant: false,
            leaving: false,
            toggled_by_anchor: false,
            button: None,
            corner_radius: None,
            pours: None,
            children: SmallVec::new(),
        }
    }

    /// The anchor's own click handler toggles this popover. Leave presses
    /// on that button to it, so one click cannot dismiss and reopen it.
    pub fn toggled_by_anchor(mut self) -> Self {
        self.toggled_by_anchor = true;
        self
    }

    /// As [`Self::toggled_by_anchor`], for a button that can have moved since
    /// and is at `frame` now. The popover stays where it opened.
    pub fn toggled_at(mut self, frame: Frame) -> Self {
        self.button = Some(frame);
        self.toggled_by_anchor()
    }

    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Comes and goes in its own way.
    pub fn presence(mut self, kind: Presence) -> Self {
        self.kind = kind;
        self
    }

    pub fn fill(mut self, fill: Role) -> Self {
        self.fill = Some(fill);
        self
    }

    pub fn look(mut self, look: PopoverLook) -> Self {
        self.look = look;
        self
    }

    /// Shows and hides at once, and leaves Escape to its field.
    pub fn instant(mut self) -> Self {
        self.instant = true;
        self
    }

    /// Its owner has let it go but still draws what it showed
    /// ([`crate::leaving::use_held`]), so it folds back into its arrow,
    /// and takes no more presses. Without it, closing removes it at once.
    pub fn leaving(mut self, leaving: bool) -> Self {
        self.leaving = leaving;
        self
    }

    pub fn corner_radius(mut self, radius: f32) -> Self {
        self.corner_radius = Some(radius);
        self
    }

    /// A plain panel pours out of the button at `from` and goes back into it.
    pub fn pours(mut self, pour: Pour, from: Frame) -> Self {
        self.pours = Some((pour, from));
        self
    }
}

impl ParentElement for Popover {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let showing = self.open && self.anchor.is_some();
        // An owner that drops its rows on close has the surface removed in
        // the same frame, so an empty strip cannot flash under the anchor.
        let reduce = theme.reduce_motion || self.instant || !(showing || self.leaving);
        let progress = match &self.pours {
            Some(_) => (showing || self.leaving).then_some(1.0),
            None => use_presence((self.id.clone(), "presence"), showing, self.kind, reduce, window, cx),
        };
        let (Some(progress), Some(frame)) = (progress, self.anchor) else {
            return div().into_any_element();
        };
        let close = self.on_close;
        if !self.leaving {
            dismiss::register((self.id.clone(), "dismiss"), !self.instant, close.clone(), window, cx);
        }
        let (bw, bh) = self.bounds;
        let w = self.width.min(bw - 2.0 * space::SM).max(0.0);
        let fill = self.fill.unwrap_or(Role::SurfacePopoverSolid);
        let content_pad = geometry::PANEL_ROW_INSET;
        let scroll_id = (self.id.clone(), "scroll");
        let scroll = window.use_keyed_state((self.id.clone(), "scrolled"), cx, |_, _| ScrollHandle::new()).read(cx).clone();
        let give = use_give((self.id.clone(), "give"), &scroll, window, cx).when_it_scrolls();
        let rows =
            div().id(scroll_id).overflow_y_scroll().track_scroll(&scroll).children(self.children.into_iter().map(stretchy));

        let (container, upward, body) = match self.look {
            PopoverLook::Bubble => {
                let place = place_bubble(frame, w, self.bounds);
                let upward = place.arrow == Arrow::Bottom;
                // Reserve the arrow and the rounded ends outside the scroll
                // viewport. First/last-child margins collapse through a block,
                // leaving the header or footer under the arrow.
                let (top, bottom) = if upward {
                    (content_pad, content_pad + geometry::ARROW_HEIGHT)
                } else {
                    (content_pad + geometry::ARROW_HEIGHT, content_pad)
                };
                let body = div()
                    .relative()
                    .pt(pt(top))
                    .pb(pt(bottom))
                    .child(PopoverSurface::new().arrow(place.arrow, place.arrow_x).fill(fill))
                    .child(give.around(rows.max_h(pt((place.room - 2.0 * content_pad).max(0.0)))));
                (positioned(place.left, place.top, place.bottom, place.width), upward, body.into_any_element())
            }
            look => {
                let place = place_popover(frame, w, self.bounds, self.placement, POPOVER_GAP);
                let upward = place.bottom.is_some();
                let body = match look {
                    PopoverLook::Flush => {
                        // An extension above the footer leaves the window controls clear.
                        let height = place.bottom.map_or(place.max_height, |b| (bh - b - geometry::TITLEBAR).max(0.0));
                        Panel::new()
                            .fill(Role::ContentBackground)
                            .radius(Radius::Card)
                            .elevation(Elevation::Popover)
                            .overflow_hidden()
                            .child(give.around(rows.max_h(pt((height - 2.0 * geometry::HAIRLINE).max(0.0)))))
                            .into_any_element()
                    }
                    _ => {
                        let room = (place.max_height - 2.0 * content_pad).max(0.0);
                        let round = self.corner_radius.unwrap_or(Radius::Bubble.value());
                        let surface = move |round: f32| PopoverSurface::new().fill(fill).radius(round);
                        let rows = give.around(rows.relative().max_h(pt(room)));
                        let body = div().relative().py(pt(content_pad));
                        match &self.pours {
                            Some((pour, from)) => Poured {
                                pour: pour.clone(),
                                from: *from,
                                held: self.placement.shares(upward),
                                round,
                                surface: Box::new(move |round| surface(round).into_any_element()),
                                body: body.child(rows).into_any_element(),
                            }
                            .into_any_element(),
                            None => body.child(surface(round)).child(rows).into_any_element(),
                        }
                    }
                };
                (positioned(place.left, place.top, place.bottom, w), upward, body)
            }
        };

        let body = if theme.glass.on && self.look != PopoverLook::Flush {
            ThemeScope::new(panel_theme(&theme), body).into_any_element()
        } else {
            body
        };
        let (opacity, shift, scale) = match &self.pours {
            Some((pour, _)) => (pour.shade(), 0.0, 1.0),
            None => self.kind.style(progress, upward),
        };
        let leaving = self.leaving;
        let popover = container
            .id(self.id)
            .role(AxRole::Group)
            .aria_label(self.label)
            .opacity(opacity as f32)
            .mt(px(shift as f32))
            .scale(scale as f32)
            .occlude()
            .on_mouse_down_out(move |event, window, cx| {
                if leaving {
                    return;
                }
                let frame = self.button.unwrap_or(frame);
                let button =
                    gpui::Bounds::new(gpui::point(pt(frame.x), pt(frame.y)), gpui::size(pt(frame.width), pt(frame.height)));
                if !(self.toggled_by_anchor && event.button == gpui::MouseButton::Left && button.contains(&event.position)) {
                    close(CloseReason::Press, window, cx);
                }
            })
            .child(body);
        Ghost::new(leaving, popover).into_any_element()
    }
}

fn positioned(left: f32, top: Option<f32>, bottom: Option<f32>, width: f32) -> gpui::Div {
    let mut container = div().absolute().left(pt(left)).w(pt(width));
    if let Some(top) = top {
        container = container.top(pt(top));
    }
    if let Some(bottom) = bottom {
        container = container.bottom(pt(bottom));
    }
    container
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: (f32, f32) = (1000.0, 800.0);

    #[test]
    fn a_popover_stays_inside_the_window() {
        let at_right = Frame::new(980.0, 10.0, 20.0, 20.0);
        let place = place_popover(at_right, 300.0, WINDOW, Placement::BelowStart, POPOVER_GAP);
        assert_eq!(place.left, 1000.0 - 300.0 - space::SM);
        assert_eq!(place.top, Some(30.0 + POPOVER_GAP));
        let at_left = Frame::new(-50.0, 10.0, 20.0, 20.0);
        assert_eq!(place_popover(at_left, 300.0, WINDOW, Placement::BelowEnd, POPOVER_GAP).left, space::SM);
    }

    #[test]
    fn an_upward_popover_grows_from_above_its_control() {
        let low = Frame::new(100.0, 700.0, 40.0, 30.0);
        let place = place_popover(low, 200.0, WINDOW, Placement::AboveStart, POPOVER_GAP);
        assert_eq!(place.top, None);
        assert_eq!(place.bottom, Some(800.0 - 700.0 + POPOVER_GAP));
        assert_eq!(place.max_height, 700.0 - POPOVER_GAP - space::MD);
        assert_eq!(auto_placement(Some(low), 800.0, true), Placement::AboveEnd);
        assert_eq!(auto_placement(None, 800.0, false), Placement::BelowStart);
    }

    #[test]
    fn a_bubble_points_at_its_control_even_when_pushed_inside() {
        let control = Frame::new(950.0, 20.0, 20.0, 20.0);
        let place = place_bubble(control, 300.0, WINDOW);
        assert_eq!(place.arrow, Arrow::Top);
        assert_eq!(place.top, Some(control.y + control.height + geometry::ARROW_GAP));
        assert_eq!(place.top.unwrap() + geometry::ARROW_HEIGHT + place.room, WINDOW.1 - geometry::POPOVER_MARGIN);
        assert_eq!(place.left, 1000.0 - geometry::POPOVER_MARGIN - 300.0);
        assert_eq!(place.left + place.arrow_x, 960.0);
        let low = Frame::new(100.0, 600.0, 20.0, 20.0);
        let up = place_bubble(low, 300.0, WINDOW);
        assert_eq!(up.arrow, Arrow::Bottom);
        assert_eq!(up.bottom, Some(800.0 - 600.0 + geometry::ARROW_GAP));
        assert_eq!(up.bottom.unwrap() + geometry::ARROW_HEIGHT + up.room, WINDOW.1 - geometry::POPOVER_MARGIN);
    }

    #[test]
    fn a_bubbles_arrow_never_overlaps_a_rounded_corner() {
        for x in [0.0, 970.0] {
            for y in [0.0, 760.0] {
                let place = place_bubble(Frame::new(x, y, 20.0, 20.0), 300.0, WINDOW);
                let radius = Radius::Bubble.value();
                assert!(place.arrow_x - geometry::ARROW_WIDTH / 2.0 >= radius);
                assert!(place.arrow_x + geometry::ARROW_WIDTH / 2.0 <= place.width - radius);
            }
        }
    }
}

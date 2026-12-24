//! Window gestures (`Native.tsx`): empty space that moves the window,
//! sideways two-finger swipes over an area (`ShellSwipe.swift`), and files
//! dragged out of the window (`FileDrag`).
//!
//! The React shell needed native views for each: AppKit gave them the
//! events. GPUI already sees them: a hosted window's drag and title-bar
//! double click are GPUI's own (`performWindowDragWithEvent:`, and
//! `AppleActionOnDoubleClick` honoured), swipes arrive as phased scroll
//! events it offers in a capture phase before any list under the pointer
//! scrolls, and a drag that leaves the window becomes a native file drag.

use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, ElementId, Entity, ExternalDragPayload, FileDragPaths, MouseButton, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Render, ScrollDelta, ScrollEvent, ScrollPhase, SharedString, Window, canvas, div, prelude::*,
};
use merlin_theme::tokens::space;

/// Empty space that moves the window when dragged and zooms it (or what
/// System Settings says) on a double click. Controls inside it keep their
/// presses: [`crate::press::Interaction`] stops a press from reaching here.
///
/// Assistive technology sees it as the window's title bar, under the name
/// React's drag region views had, which tests probe for.
pub fn drag_region(id: impl Into<ElementId>) -> gpui::Stateful<gpui::Div> {
    div().id(id).role(gpui::Role::TitleBar).accessibility_id("MerlinWindowDragRegion").on_mouse_down(
        gpui::MouseButton::Left,
        |event, window, cx| {
            if event.click_count >= 2 {
                window.titlebar_double_click();
            } else {
                window.start_window_move();
            }
            cx.stop_propagation();
        },
    )
}

/// A press on `element` acts when it is let go, and moves the window
/// instead if it is dragged first: a field in the title bar can be both.
pub fn press_or_move(
    element: gpui::Stateful<gpui::Div>,
    id: impl Into<ElementId>,
    on_press: crate::rows::RunAction,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<gpui::Div> {
    let held: Entity<Option<Point<Pixels>>> = window.use_keyed_state((id.into(), "held"), cx, |_, _| None);
    let press = held.clone();
    let follow = canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            let moving = held.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                let Some(from) = *moving.read(cx) else { return };
                if phase != DispatchPhase::Capture {
                    return;
                }
                let moved = event.position - from;
                if !event.dragging() {
                    // Let go where the window couldn't see it.
                    moving.update(cx, |held, _| *held = None);
                } else if f32::from(moved.x).hypot(f32::from(moved.y)) > space::XS {
                    moving.update(cx, |held, _| *held = None);
                    window.start_window_move();
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture
                    && event.button == MouseButton::Left
                    && held.update(cx, |held, _| held.take()).is_some()
                {
                    on_press(window, cx);
                }
            });
        },
    );
    element
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            cx.stop_propagation();
            press.update(cx, |held, _| *held = Some(event.position));
        })
        .child(follow.absolute().size_0())
}

/// How a sideways swipe went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipePhase {
    Begin,
    Move,
    End,
    /// The system cancelled it.
    Cancel,
}

/// A sideways two-finger swipe over an area: its phase, how far the
/// fingers have moved in points (right is positive) and, at the end, their
/// speed in points per second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swipe {
    pub phase: SwipePhase,
    pub dx: f32,
    pub velocity: f32,
}

/// One trackpad scroll event, as the tracker needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollSample {
    pub gesture: ScrollPhase,
    pub momentum: ScrollPhase,
    /// The fingers' movement, whichever way scrolling is set to go.
    pub finger: (f32, f32),
    /// From a trackpad, rather than wheel notches.
    pub precise: bool,
    /// Seconds, from any fixed origin.
    pub time: f64,
    /// Over the area.
    pub inside: bool,
}

impl ScrollSample {
    /// `event` over an area at `bounds`, at `time` seconds.
    pub fn of(event: &ScrollEvent, bounds: Bounds<Pixels>, time: f64) -> Self {
        let delta = match event.delta {
            ScrollDelta::Pixels(delta) => (f32::from(delta.x), f32::from(delta.y)),
            ScrollDelta::Lines(delta) => (delta.x, delta.y),
        };
        // AppKit's deltas move the content; with natural scrolling that is
        // the way the fingers go.
        let sign = if event.direction_inverted_from_device { 1.0 } else { -1.0 };
        Self {
            gesture: event.gesture_phase,
            momentum: event.momentum_phase,
            finger: (delta.0 * sign, delta.1 * sign),
            precise: event.delta.precise(),
            time: event.timestamp.map_or(time, |t| t.as_secs_f64()),
            inside: bounds.contains(&event.position),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Tracking {
    #[default]
    None,
    Deciding(f32, f32),
    Swiping,
    Ignored,
}

/// How far fingers move before a gesture counts as sideways or not.
const DECIDE_DISTANCE: f32 = 6.0;
/// How much more sideways than upright a swipe must start.
const SIDEWAYS: f32 = 1.2;
/// The stretch of movement the end speed is measured over.
const SPEED_WINDOW: f64 = 0.1;

/// Decides which trackpad gestures over an area are its sideways swipes:
/// one that starts over it mostly sideways belongs to it until the fingers
/// lift, its momentum included, and goes no further; vertical gestures,
/// mouse wheels and momentum of other gestures pass through.
#[derive(Clone, Debug, Default)]
pub struct SwipeTracker {
    tracking: Tracking,
    distance: f32,
    samples: Vec<(f64, f32)>,
}

impl SwipeTracker {
    /// Feeds one event: whether the area takes it (so nothing under it
    /// scrolls), and the swipe it makes, if any.
    pub fn feed(&mut self, sample: ScrollSample) -> (bool, Option<Swipe>) {
        if sample.momentum != ScrollPhase::None {
            return (self.tracking == Tracking::Swiping, None);
        }
        if !sample.precise || sample.gesture == ScrollPhase::None || sample.gesture == ScrollPhase::MayBegin {
            return (false, None);
        }
        let (dx, dy) = sample.finger;
        let finished = matches!(sample.gesture, ScrollPhase::Ended | ScrollPhase::Cancelled);
        if sample.gesture == ScrollPhase::Began {
            self.tracking = if sample.inside { Tracking::Deciding(dx, dy) } else { Tracking::Ignored };
            return (false, None);
        }
        match self.tracking {
            Tracking::None | Tracking::Ignored => {
                if finished {
                    self.tracking = Tracking::None;
                }
                (false, None)
            }
            Tracking::Deciding(x, y) => {
                let (x, y) = (x + dx, y + dy);
                if finished {
                    self.tracking = Tracking::None;
                    return (false, None);
                }
                if x.abs() + y.abs() < DECIDE_DISTANCE {
                    self.tracking = Tracking::Deciding(x, y);
                    return (false, None);
                }
                if x.abs() <= y.abs() * SIDEWAYS {
                    self.tracking = Tracking::Ignored;
                    return (false, None);
                }
                self.tracking = Tracking::Swiping;
                self.distance = x;
                self.samples = vec![(sample.time, x)];
                (true, Some(Swipe { phase: SwipePhase::Begin, dx: x, velocity: 0.0 }))
            }
            Tracking::Swiping if finished => {
                self.tracking = Tracking::None;
                let recent: Vec<_> = self.samples.iter().filter(|(t, _)| sample.time - t <= SPEED_WINDOW).collect();
                let span = (sample.time - recent.first().map_or(sample.time, |(t, _)| *t)).max(0.016);
                let velocity = (recent.iter().map(|(_, d)| f64::from(*d)).sum::<f64>() / span) as f32;
                let phase = if sample.gesture == ScrollPhase::Cancelled { SwipePhase::Cancel } else { SwipePhase::End };
                let swipe = Swipe { phase, dx: self.distance, velocity };
                self.samples.clear();
                self.distance = 0.0;
                (true, Some(swipe))
            }
            Tracking::Swiping => {
                self.distance += dx;
                self.samples.push((sample.time, dx));
                self.samples.retain(|(t, _)| sample.time - t <= SPEED_WINDOW);
                (true, Some(Swipe { phase: SwipePhase::Move, dx: self.distance, velocity: 0.0 }))
            }
        }
    }
}

/// What an area does with its swipes.
pub type OnSwipe = Rc<dyn Fn(Swipe, &mut Window, &mut App)>;

/// Hears sideways trackpad swipes over `child` (moving between spaces, as
/// in Zen and Arc); clicks and vertical scrolling reach it as usual.
pub fn swipe_area(
    id: impl Into<ElementId>,
    enabled: bool,
    on_swipe: OnSwipe,
    child: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id: ElementId = id.into();
    let tracker: Entity<SwipeTracker> = window.use_keyed_state((id.clone(), "swipe"), cx, |_, _| SwipeTracker::default());
    let started = std::time::Instant::now();
    let watch = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            if !enabled {
                return;
            }
            let tracker = tracker.clone();
            let on_swipe = on_swipe.clone();
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let sample = ScrollSample::of(event, bounds, started.elapsed().as_secs_f64());
                let (take, swipe) = tracker.update(cx, |tracker, _| tracker.feed(sample));
                if take {
                    cx.stop_propagation();
                }
                if let Some(swipe) = swipe {
                    on_swipe(swipe, window, cx);
                }
            });
        },
    )
    // Pinned to the corner: an absolute box with no inset would sit where
    // the flow leaves it, under the child, and hear nothing over it.
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    div().id(id).relative().size_full().child(child).child(watch).into_any_element()
}

/// What a file drag shows under the pointer: the file's name.
#[derive(Debug)]
struct FilePreview(SharedString);

impl Render for FilePreview {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        use crate::style::{Space, TextVariant, Tokens, text, theme};
        let theme = theme(cx);
        crate::surface::Panel::new().pad_x(Space::Sm).pad_y(Space::Xs).child(text(
            self.0.clone(),
            TextVariant::Label,
            None,
            &theme,
        ))
    }
}

/// Lets `element` be dragged out of the window as the file at `path`, into
/// Finder or another app (a finished download).
pub fn file_drag(element: gpui::Stateful<gpui::Div>, path: Option<PathBuf>) -> gpui::Stateful<gpui::Div> {
    let Some(path) = path else { return element };
    let name: SharedString =
        path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned()).into();
    element.on_drag(path, move |_, _, _, cx| cx.new(|_| FilePreview(name.clone()))).external_drag_payload(
        |path: &PathBuf, _, _| Some(ExternalDragPayload::Files(FileDragPaths::new([(path.clone(), path.is_dir())]))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(gesture: ScrollPhase, dx: f32, dy: f32, time: f64) -> ScrollSample {
        ScrollSample { gesture, momentum: ScrollPhase::None, finger: (dx, dy), precise: true, time, inside: true }
    }

    #[test]
    fn a_sideways_gesture_becomes_a_swipe_and_keeps_its_momentum() {
        let mut t = SwipeTracker::default();
        assert_eq!(t.feed(at(ScrollPhase::Began, 1.0, 0.0, 0.0)), (false, None));
        assert_eq!(t.feed(at(ScrollPhase::Changed, 2.0, 0.5, 0.01)), (false, None), "still deciding");
        let (take, swipe) = t.feed(at(ScrollPhase::Changed, 4.0, 0.0, 0.02));
        assert!(take);
        assert_eq!(swipe, Some(Swipe { phase: SwipePhase::Begin, dx: 7.0, velocity: 0.0 }));
        let (_, swipe) = t.feed(at(ScrollPhase::Changed, 10.0, 0.0, 0.03));
        assert_eq!(swipe.map(|s| (s.phase, s.dx)), Some((SwipePhase::Move, 17.0)));
        let (take, swipe) = t.feed(at(ScrollPhase::Ended, 0.0, 0.0, 0.04));
        let swipe = swipe.unwrap();
        assert!(take);
        assert_eq!((swipe.phase, swipe.dx), (SwipePhase::End, 17.0));
        assert!(swipe.velocity > 500.0, "17 points in 20ms: {}", swipe.velocity);
        let mut momentum = at(ScrollPhase::None, 3.0, 0.0, 0.05);
        momentum.momentum = ScrollPhase::Changed;
        assert_eq!(t.feed(momentum), (false, None), "the swipe ended; momentum goes on to lists");
    }

    #[test]
    fn momentum_during_a_swipe_is_the_swipes() {
        let mut t = SwipeTracker::default();
        t.feed(at(ScrollPhase::Began, 0.0, 0.0, 0.0));
        t.feed(at(ScrollPhase::Changed, 9.0, 0.0, 0.0));
        let mut momentum = at(ScrollPhase::None, 3.0, 0.0, 0.01);
        momentum.momentum = ScrollPhase::Began;
        assert_eq!(t.feed(momentum), (true, None));
    }

    #[test]
    fn vertical_gestures_wheels_and_outside_starts_pass_through() {
        let mut t = SwipeTracker::default();
        t.feed(at(ScrollPhase::Began, 0.0, 0.0, 0.0));
        assert_eq!(t.feed(at(ScrollPhase::Changed, 5.0, 5.0, 0.01)), (false, None));
        assert_eq!(t.feed(at(ScrollPhase::Changed, 40.0, 0.0, 0.02)), (false, None), "decided: not a swipe");
        let mut t = SwipeTracker::default();
        let mut outside = at(ScrollPhase::Began, 0.0, 0.0, 0.0);
        outside.inside = false;
        t.feed(outside);
        assert_eq!(t.feed(at(ScrollPhase::Changed, 40.0, 0.0, 0.01)), (false, None));
        let mut wheel = at(ScrollPhase::None, 40.0, 0.0, 0.0);
        wheel.precise = false;
        assert_eq!(SwipeTracker::default().feed(wheel), (false, None));
    }

    #[test]
    fn a_cancelled_swipe_says_so() {
        let mut t = SwipeTracker::default();
        t.feed(at(ScrollPhase::Began, 0.0, 0.0, 0.0));
        t.feed(at(ScrollPhase::Changed, -9.0, 0.0, 0.0));
        let (_, swipe) = t.feed(at(ScrollPhase::Cancelled, 0.0, 0.0, 0.01));
        assert_eq!(swipe.map(|s| (s.phase, s.dx)), Some((SwipePhase::Cancel, -9.0)));
    }
}

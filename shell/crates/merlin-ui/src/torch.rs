//! Light that follows the pointer over a panel of glass tiles: the edges of
//! the tiles nearest it catch the light, as they would a torch along glass.

use std::sync::{Arc, OnceLock};
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, ContentMask, DispatchPhase, Element, ElementId, Entity, Global, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, MouseMoveEvent, Pixels, Point, RenderImage, TransformationMatrix, Window, canvas, div, point,
    prelude::*, quad, size,
};
use image::{Frame, RgbaImage};
use merlin_theme::motion::marks::torch as motion;
use merlin_theme::tokens::marks as shape;
use merlin_theme::{Rgba, Theme};
use smallvec::SmallVec;

use crate::motion::SpringValue;
use crate::style::{color, pt, theme};

/// Where the light is in the window, and how strong.
#[derive(Debug)]
pub struct Torch {
    x: SpringValue,
    y: SpringValue,
    on: SpringValue,
}

impl Torch {
    fn new() -> Self {
        let at = |spring| SpringValue::at(spring, 0.0).resting_within(0.05, 1.0);
        Self { x: at(motion::follows()), y: at(motion::follows()), on: SpringValue::at(motion::fades(), 0.0) }
    }

    /// The pointer is at `to`, or has left.
    fn aim(&mut self, to: Option<(f64, f64)>) -> bool {
        let was = (self.x.target(), self.y.target(), self.on.target());
        match to {
            Some((x, y)) => {
                // Dark until now, it comes on where the pointer is.
                if self.on.value() <= 0.0 && self.on.target() <= 0.0 {
                    self.x.jump(x);
                    self.y.jump(y);
                }
                self.x.aim(x);
                self.y.aim(y);
                self.on.aim(1.0);
            }
            None => self.on.aim(0.0),
        }
        was != (self.x.target(), self.y.target(), self.on.target())
    }

    fn tick(&mut self, now: Instant) -> bool {
        self.x.tick(now);
        self.y.tick(now);
        self.on.tick(now);
        self.x.moving() || self.y.moving() || self.on.moving()
    }

    fn light(&self) -> Light {
        let strength = self.on.value().clamp(0.0, 1.0) as f32;
        Light { at: point(pt(self.x.value() as f32), pt(self.y.value() as f32)), strength }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Light {
    at: Point<Pixels>,
    strength: f32,
}

/// The torch over what is being drawn.
#[derive(Clone)]
struct Held(Entity<Torch>);

impl Global for Held {}

/// A panel whose tiles catch the light.
pub struct TorchLit {
    torch: Option<Entity<Torch>>,
    child: AnyElement,
}

impl std::fmt::Debug for TorchLit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TorchLit").field("torch", &self.torch).finish_non_exhaustive()
    }
}

/// `child` with a light over its tiles that follows the pointer: only on
/// glass, which is what catches it.
pub fn torch_lit(
    id: impl Into<ElementId>,
    child: impl IntoElement,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> TorchLit {
    let child = child.into_any_element();
    if !theme.glass.on {
        return TorchLit { torch: None, child };
    }
    let torch = window.use_keyed_state(id, cx, |_, _| Torch::new());
    if torch.update(cx, |torch, _| torch.tick(Instant::now())) {
        window.request_animation_frame();
    }
    TorchLit { torch: Some(torch), child }
}

impl TorchLit {
    fn within<R>(torch: Option<&Entity<Torch>>, cx: &mut App, body: impl FnOnce(&mut App) -> R) -> R {
        let Some(torch) = torch else { return body(cx) };
        let outer = cx.try_global::<Held>().cloned();
        cx.set_global(Held(torch.clone()));
        let result = body(cx);
        match outer {
            Some(outer) => cx.set_global(outer),
            None => {
                cx.remove_global::<Held>();
            }
        }
        result
    }
}

impl Element for TorchLit {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let child = &mut self.child;
        (Self::within(self.torch.as_ref(), cx, |cx| child.request_layout(window, cx)), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        Self::within(self.torch.as_ref(), cx, |cx| {
            child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(torch) = self.torch.clone() {
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let at = bounds.contains(&event.position).then(|| (f64::from(event.position.x), f64::from(event.position.y)));
                torch.update(cx, |torch, cx| {
                    if torch.aim(at) {
                        cx.notify();
                    }
                });
            });
        }
        let child = &mut self.child;
        Self::within(self.torch.as_ref(), cx, |cx| child.paint(window, cx));
    }
}

/// How far `at` is from a box, 0 inside it.
fn apart(at: Point<Pixels>, bounds: Bounds<Pixels>) -> f32 {
    let gap = |at: Pixels, from: Pixels, to: Pixels| f32::from(from - at).max(f32::from(at - to)).max(0.0);
    gap(at.x, bounds.left(), bounds.right()).hypot(gap(at.y, bounds.top(), bounds.bottom()))
}

/// The pieces of a box's edge, going round it, each as a part of the box.
fn pieces(width: f32, height: f32, side: f32) -> Vec<(f32, f32, f32, f32)> {
    let cuts = |length: f32| {
        let many = (length / side).ceil().max(1.0) as usize;
        let each = length / many as f32;
        (0..many).map(move |index| (index as f32 * each, each))
    };
    // The corners' rounds are within the first pieces of the sides.
    let across = cuts(width).flat_map(|(x, w)| [(x, 0.0, w, side), (x, height - side, w, side)]);
    let down =
        cuts((height - 2.0 * side).max(0.0)).flat_map(|(y, h)| [(0.0, side + y, side, h), (width - side, side + y, side, h)]);
    across.chain(down).filter(|(_, _, w, h)| *w > 0.0 && *h > 0.0).collect()
}

/// The light itself: full in the middle, gone at the edge.
fn picture() -> Arc<RenderImage> {
    static PICTURE: OnceLock<Arc<RenderImage>> = OnceLock::new();
    PICTURE
        .get_or_init(|| {
            let side = shape::TORCH_PICTURE;
            let middle = (side as f32 - 1.0) / 2.0;
            let pixels = RgbaImage::from_fn(side, side, |x, y| {
                let far = (x as f32 - middle).hypot(y as f32 - middle) / middle;
                let strength = (255.0 * (1.0 - far).max(0.0)).round() as u8;
                image::Rgba([strength; 4])
            });
            Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(pixels), 1)))
        })
        .clone()
}

/// What a tile catches of the light over its panel. It goes into the tile.
#[derive(Clone, Copy, Debug, IntoElement)]
pub struct Catches {
    /// The tile's corners.
    pub round: f32,
}

impl RenderOnce for Catches {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let light = cx.try_global::<Held>().map(|held| held.0.clone()).map(|torch| torch.read(cx).light());
        let light = light.filter(|light| light.strength > 0.0);
        div().absolute().inset_0().children(light.map(|light| caught(light, self.round, &theme(cx))))
    }
}

fn caught(light: Light, round: f32, theme: &Theme) -> impl IntoElement + use<> {
    let (edge, inside) = if theme.dark() { shape::TORCH_DARK } else { shape::TORCH_LIGHT };
    let drawing = canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let near = (1.0 - apart(light.at, bounds) / shape::TORCH_NEAR).clamp(0.0, 1.0) * light.strength;
            if near <= 0.0 {
                return;
            }
            glow(light.at, bounds, round, inside * near, window);
            let side = shape::TORCH_PIECE;
            // On whole pixels, so that no two light the same one.
            let scale = window.scale_factor();
            let snap = |at: Point<Pixels>| at.map(|at| pt((f32::from(at) * scale).round() / scale));
            for (x, y, w, h) in pieces(f32::from(bounds.size.width), f32::from(bounds.size.height), side) {
                let from = bounds.origin + point(pt(x), pt(y));
                let piece = Bounds::from_corners(snap(from), snap(from + point(pt(w), pt(h))));
                let far = piece.center() - light.at;
                let strength = (1.0 - f32::from(far.x).hypot(f32::from(far.y)) / shape::TORCH_EDGE) * edge * near;
                if strength <= 0.0 {
                    continue;
                }
                let line = quad(
                    bounds,
                    pt(round),
                    color(Rgba::TRANSPARENT),
                    pt(shape::TORCH_LINE),
                    color(Rgba::WHITE.with_alpha(strength)),
                    gpui::BorderStyle::Solid,
                );
                window.with_content_mask(Some(ContentMask { bounds: piece }), |window| window.paint_quad(line));
            }
        },
    );
    drawing.absolute().inset_0()
}

/// The faint light inside a tile, kept within its round corners line by line.
fn glow(at: Point<Pixels>, bounds: Bounds<Pixels>, round: f32, strength: f32, window: &mut Window) {
    let reach = pt(shape::TORCH_NEAR * 2.0);
    let place = Bounds::centered_at(at, size(reach, reach));
    let height = f32::from(bounds.size.height);
    let round = round.min(height / 2.0);
    let image = picture();
    let ink = color(Rgba::WHITE.with_alpha(strength));
    let band = |top: f32, tall: f32, inset: f32, window: &mut Window| {
        let band = Bounds::new(bounds.origin + point(pt(inset), pt(top)), size(bounds.size.width - pt(inset * 2.0), pt(tall)));
        window.with_content_mask(Some(ContentMask { bounds: band }), |window| {
            let _ = window.paint_image_mask(place, image.clone(), 0, TransformationMatrix::unit(), ink);
        });
    };
    band(round, height - 2.0 * round, 0.0, window);
    for line in 0..round.ceil() as usize {
        let down = line as f32;
        let tall = (round - down).min(1.0);
        let inset = round - (round * round - (round - down - tall / 2.0).powi(2)).max(0.0).sqrt();
        band(down, tall, inset, window);
        band(height - down - tall, tall, inset, window);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_comes_on_where_the_pointer_is_and_then_follows_it() {
        let mut torch = Torch::new();
        assert!(torch.aim(Some((40.0, 60.0))));
        assert_eq!((torch.x.value(), torch.y.value()), (40.0, 60.0));
        assert!(!torch.aim(Some((40.0, 60.0))), "nothing new");
        let start = Instant::now();
        torch.tick(start);
        torch.aim(Some((90.0, 60.0)));
        torch.tick(start);
        assert!(torch.x.value() > 40.0 && torch.x.value() < 90.0, "on its way: {}", torch.x.value());
        torch.aim(None);
        assert_eq!(torch.on.target(), 0.0);
        assert_eq!(torch.x.target(), 90.0, "it fades where it was");
    }

    #[test]
    fn the_pieces_of_an_edge_go_all_the_way_round() {
        let all = pieces(128.0, 36.0, 4.0);
        let around: f32 = all.iter().map(|(_, _, w, h)| w * h).sum();
        assert!((around - (2.0 * 128.0 * 4.0 + 2.0 * 28.0 * 4.0)).abs() < 1e-3, "{around}");
        assert!(all.iter().all(|(x, y, w, h)| *x >= 0.0 && *y >= 0.0 && x + w <= 128.01 && y + h <= 36.01));
        assert!(pieces(16.0, 16.0, 4.0).len() < 20);
    }

    #[test]
    fn a_light_is_apart_from_a_box_only_outside_it() {
        let bounds = Bounds::new(point(pt(10.0), pt(10.0)), size(pt(20.0), pt(20.0)));
        assert_eq!(apart(point(pt(15.0), pt(28.0)), bounds), 0.0);
        assert_eq!(apart(point(pt(33.0), pt(34.0)), bounds), 5.0);
    }
}

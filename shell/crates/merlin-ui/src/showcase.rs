//! One choice of a few, each shown as a picture of what it does. A picture
//! lifts under the pointer and leans with it, and one ring goes from the
//! chosen one to the next. The painted pictures are `scenery`'s: they follow
//! the other choices, so what is chosen in one row shows in every row.

use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    AnyElement, App, BorderStyle, Bounds, DispatchPhase, ElementId, Entity, HitboxBehavior, KeyDownEvent, MouseExitEvent,
    MouseMoveEvent, Pixels, RenderImage, ScrollHandle, SharedString, Window, canvas, div, fill, point, prelude::*, quad, size,
};
use merlin_theme::motion::controls::{Gait, pictures as motion};
use merlin_theme::motion::spring;
use merlin_theme::tokens::pictures as shape;
use merlin_theme::{Rgba, Role};

use crate::artwork::bitmap;
use crate::controls::neighbour;
use crate::motion::{SpringValue, use_hover_fade};
use crate::press::Interaction;
use crate::reach::Reach;
use crate::scenery::{Looks, Painter, Pose, Shows};
use crate::style::{TextVariant, Tokens, Weight, color, pt, text, theme};
use crate::surface::shadow_of;

type Choose = Rc<dyn Fn(&mut App)>;

/// What the painted pictures have in common: who paints them, and how far
/// the other choices they follow have come.
#[derive(Debug)]
pub struct Scenes {
    painter: Painter,
    looks: Looks,
    /// From day to night.
    night: SpringValue,
    /// From tabs along the top to the sidebar.
    side: SpringValue,
    tint: SpringValue,
}

impl Scenes {
    fn new(looks: &Looks, night: bool) -> Self {
        Self {
            painter: Painter::default(),
            looks: looks.clone(),
            night: SpringValue::at(motion::turns(), share(night)),
            side: SpringValue::at(motion::crosses(), looks.side.into()),
            tint: SpringValue::at(motion::turns(), looks.tint.into()),
        }
    }

    /// Goes on towards `looks`, by day or by `night`. Says whether anything
    /// is still on its way.
    fn follow(&mut self, looks: Looks, night: bool, reduce: bool, now: Instant) -> bool {
        // An amount that is being dragged is there at once.
        let dragged = self.tint.target() > 0.0 && looks.tint > 0.0;
        let ways = [
            (&mut self.night, share(night), reduce),
            (&mut self.side, looks.side.into(), reduce),
            (&mut self.tint, looks.tint.into(), reduce || dragged),
        ];
        let mut moving = false;
        for (spring, to, at_once) in ways {
            if at_once && spring.target() != to {
                spring.jump(to);
            }
            spring.aim(to);
            spring.tick(now);
            moving |= spring.moving();
        }
        // Past the end it goes only as far as a window can show.
        let side = (self.side.value() as f32).clamp(-0.02, 1.02);
        self.looks = Looks { side, tint: (self.tint.value() as f32).clamp(0.0, 1.0), ..looks };
        moving
    }

    fn night(&self) -> f32 {
        (self.night.value() as f32).clamp(0.0, 1.0)
    }
}

fn share(on: bool) -> f64 {
    f64::from(u8::from(on))
}

/// The pictures kept under `id`, on their way to showing `looks`: `side` and
/// `tint` are where those go.
pub fn use_scenes(id: impl Into<ElementId>, looks: Looks, window: &mut Window, cx: &mut App) -> Entity<Scenes> {
    let (night, reduce) = {
        let theme = theme(cx);
        (theme.dark(), theme.reduce_motion)
    };
    let scenes = window.use_keyed_state(id, cx, |_, _| Scenes::new(&looks, night));
    if scenes.update(cx, |scenes, _| scenes.follow(looks, night, reduce, Instant::now())) {
        window.request_animation_frame();
    }
    scenes
}

/// What a choice is shown with.
pub enum Face {
    /// One of the painted pictures.
    Scene(Shows),
    /// A finished picture, whole, on a colour of its own.
    Picture(Option<Arc<RenderImage>>, Rgba),
    /// Something small on the painted background.
    Stands(AnyElement),
}

impl std::fmt::Debug for Face {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Scene(shows) => f.debug_tuple("Scene").field(shows).finish(),
            Self::Picture(image, ground) => f.debug_tuple("Picture").field(&image.is_some()).field(ground).finish(),
            Self::Stands(_) => f.write_str("Stands"),
        }
    }
}

/// One of the choices.
pub struct Sample {
    name: SharedString,
    face: Face,
    chosen: bool,
    choose: Choose,
}

impl std::fmt::Debug for Sample {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sample")
            .field("name", &self.name)
            .field("face", &self.face)
            .field("chosen", &self.chosen)
            .finish_non_exhaustive()
    }
}

impl Sample {
    pub fn new(name: impl Into<SharedString>, chosen: bool, face: Face, choose: impl Fn(&mut App) + 'static) -> Self {
        Self { name: name.into(), face, chosen, choose: Rc::new(choose) }
    }
}

/// The choices side by side, with their title over them.
#[derive(IntoElement)]
pub struct Showcase {
    id: ElementId,
    label: SharedString,
    titled: bool,
    lit: Option<ScrollHandle>,
    scenes: Entity<Scenes>,
    tall: f32,
    gap: f32,
    /// How many stand in a row, when that isn't all of them.
    across: Option<u16>,
    samples: Vec<Sample>,
}

impl std::fmt::Debug for Showcase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Showcase").field("id", &self.id).field("label", &self.label).finish_non_exhaustive()
    }
}

impl Showcase {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, scenes: &Entity<Scenes>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            titled: true,
            lit: None,
            scenes: scenes.clone(),
            tall: shape::CHOICE,
            gap: shape::GAP,
            across: None,
            samples: Vec::new(),
        }
    }

    /// What it is called is said elsewhere already.
    pub fn untitled(mut self) -> Self {
        self.titled = false;
        self
    }

    /// A search led here: its title glows, and comes into view.
    pub fn lit(mut self, lit: Option<ScrollHandle>) -> Self {
        self.lit = lit;
        self
    }

    /// How high its pictures are, and the room between two of them.
    pub fn measures(mut self, tall: f32, gap: f32) -> Self {
        (self.tall, self.gap) = (tall, gap);
        self
    }

    /// Goes on in another row after this many.
    pub fn across(mut self, across: u16) -> Self {
        self.across = Some(across.max(1));
        self
    }

    pub fn samples(mut self, samples: impl IntoIterator<Item = Sample>) -> Self {
        self.samples.extend(samples);
        self
    }
}

impl RenderOnce for Showcase {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let interaction = Interaction::of(&self.id, window, cx);
        let focused = window.last_input_was_keyboard() && interaction.focus.is_focused(window);
        let chosen = self.samples.iter().position(|sample| sample.chosen);
        let chooses: Vec<Choose> = self.samples.iter().map(|sample| sample.choose.clone()).collect();

        // The ring is drawn over the pictures, where prepaint finds the
        // chosen one in the same frame.
        let state = window.use_keyed_state((self.id.clone(), "ring"), cx, |_, _| Ring::default());
        let (found, drawn) = (Rc::new(Cell::new(None::<Bounds<Pixels>>)), color(theme.colors.get(Role::Accent)));
        let paint = found.clone();
        let ring = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let Some(at) = paint.get() else { return };
                let line = |window: &mut Window, out: f32, wide: f32, ink: gpui::Hsla| {
                    let (at, clear) = (at.dilate(pt(out)), color(Rgba::TRANSPARENT));
                    window.paint_quad(quad(at, pt(shape::ROUND + out), clear, pt(wide), ink, BorderStyle::Solid));
                };
                line(window, shape::RING, shape::RING_LINE, drawn);
                if focused {
                    let (wide, much) = shape::HALO;
                    line(window, shape::RING + wide, wide, drawn.opacity(much));
                }
            },
        )
        .absolute()
        .inset_0();

        let (tall, count) = (self.tall, self.samples.len());
        let (id, scenes) = (self.id.clone(), self.scenes.clone());
        let tiles = self.samples.into_iter().enumerate().map(|(at, sample)| {
            let id = ElementId::from((id.clone(), SharedString::from(format!("picture-{at}"))));
            picture(id, sample, tall, &scenes, window, cx).into_any_element()
        });
        let tiles: Vec<AnyElement> = tiles.collect();
        let reduce = theme.reduce_motion;
        let row = div()
            .on_children_prepainted(move |bounds, window, cx| {
                let place = chosen.zip(bounds.last()).and_then(|(at, own)| Some((at, *bounds.get(at)?, own.origin)));
                let Some((at, tile, corner)) = place else { return found.set(None) };
                let target = Bounds::new(tile.origin - corner, size(tile.size.width, pt(tall)));
                let (lies, moving) = state.update(cx, |ring, _| ring.follow(at, target, reduce, Instant::now()));
                found.set(Some(Bounds::new(lies.origin + corner, lies.size)));
                if moving {
                    window.request_animation_frame();
                }
            })
            .relative()
            .grid()
            .grid_cols(self.across.unwrap_or(count as u16))
            .gap_x(pt(self.gap))
            .gap_y(pt(shape::ABOVE))
            .p(pt(shape::RING))
            .children(tiles)
            .child(ring);

        let (glow, reveal) = crate::overlay::lit_glow((self.id.clone(), "lit").into(), self.lit, true, window, cx);
        let title =
            self.titled.then(|| {
                div().relative().mx(pt(shape::RING)).mb(pt(shape::TITLE)).children(glow).child(
                    text(self.label.clone(), TextVariant::Label, Some(Role::TextSecondary), &theme).weight(Weight::Semibold),
                )
            });
        div()
            .id(self.id)
            .role(gpui::Role::RadioGroup)
            .aria_label(self.label)
            .track_focus(&interaction.focus)
            .relative()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .children(title)
            .child(row)
            .children(reveal)
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let onward = match event.keystroke.key.as_str() {
                    "right" | "down" => true,
                    "left" | "up" => false,
                    _ => return,
                };
                if let Some(next) = neighbour(chosen, count, onward) {
                    chooses[next](cx);
                }
                cx.stop_propagation();
            })
    }
}

/// One choice: its picture, and its name under it.
fn picture(
    id: ElementId,
    sample: Sample,
    tall: f32,
    scenes: &Entity<Scenes>,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<gpui::Div> {
    let theme = theme(cx);
    let Sample { name, face, chosen, choose } = sample;
    let interaction = Interaction::of(&id, window, cx);
    let press = interaction.scale(motion::PRESS, window, cx);
    let tile = window.use_keyed_state((id.clone(), "tile"), cx, |window, cx| {
        cx.on_release_in(window, |tile: &mut Tile, window, _| tile.let_go(window)).detach();
        Tile::default()
    });
    let (pose, over, moving) = tile.update(cx, |tile, _| {
        let moving = tile.tick(theme.reduce_motion, Instant::now());
        (tile.pose(), tile.over, moving)
    });
    if moving {
        window.request_animation_frame();
    }

    let (shows, whole, stands) = match face {
        Face::Scene(shows) => (Some(shows), None, None),
        Face::Picture(image, ground) => (None, Some((image, ground)), None),
        Face::Stands(small) => (Some(Shows::Bare), None, Some(small)),
    };
    let (scenes, painted) = (scenes.clone(), tile.clone());
    let paint = canvas(
        |_, _, _| {},
        move |at, _, window, cx| {
            if at.intersects(&window.content_mask().bounds) {
                let at = on_pixels(at, window.scale_factor());
                if let Some(shows) = shows {
                    paint_scene(at, shows, &scenes, &painted, window, cx);
                }
                if let Some((image, ground)) = whole {
                    window.paint_quad(fill(at, color(ground)).corner_radii(pt(shape::ROUND)));
                    if let Some(image) = image {
                        window.paint_image(at, fitted(at, &image), pt(shape::ROUND).into(), image, 0, false).ok();
                    }
                }
            }
        },
    );
    let edge = canvas(
        |_, _, _| {},
        |at, _, window, _| {
            let at = on_pixels(at, window.scale_factor());
            for (ink, much, wide) in [shape::EDGE_DARK, shape::EDGE_LIGHT] {
                let (ink, clear) = (color(ink.with_alpha(much)), color(Rgba::TRANSPARENT));
                window.paint_quad(quad(at, pt(shape::ROUND), clear, pt(wide), ink, BorderStyle::Solid));
            }
        },
    );
    let by = pose.stands();
    let art = div()
        .relative()
        .w_full()
        .h(pt(tall))
        .top(pt(-motion::LIFT * pose.up.max(0.0)))
        .rounded(pt(shape::ROUND))
        .shadow(shadow_of(shape::shadow(pose.up), Rgba::BLACK, false))
        .scale(press)
        .child(paint.absolute().inset_0())
        .children(stands.map(|small| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(div().relative().left(pt(by.0)).top(pt(by.1)).child(small))
        }))
        .child(edge.absolute().inset_0());

    let near = use_hover_fade((id.clone(), "near"), over, theme.reduce_motion, window, cx) as f32;
    let (quiet, full) = (theme.colors.get(Role::TextSecondary), theme.colors.get(Role::TextPrimary));
    let ink = if chosen { full } else { quiet.towards(full, near) };
    let weight = if chosen { Weight::Semibold } else { Weight::Medium };
    let under = text(name.clone(), TextVariant::Caption, None, &theme).weight(weight).text_color(color(ink));
    let whole = div()
        .id(id)
        .role(gpui::Role::RadioButton)
        .aria_label(name)
        .aria_selected(chosen)
        .relative()
        .min_w_0()
        .max_w(pt(shape::WIDEST))
        .flex()
        .flex_col()
        .gap(pt(shape::NAME))
        .cursor_pointer()
        .child(art)
        .child(div().w_full().flex().justify_center().child(under))
        .child(feels(&tile, tall))
        .on_click(move |_, _, cx| choose(cx));
    interaction.press_on(whole)
}

/// Feels for the pointer over a picture and its name.
fn feels(tile: &Entity<Tile>, tall: f32) -> impl IntoElement + use<> {
    let tile = tile.clone();
    canvas(
        |bounds: Bounds<Pixels>, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            let moved = tile.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    let across =
                        |at: Pixels, whole: Pixels| (f32::from(at) / f32::from(whole).max(1.0) * 2.0 - 1.0).clamp(-1.0, 1.0);
                    let at = event.position - bounds.origin;
                    let to = hitbox.is_hovered(window).then(|| (across(at.x, bounds.size.width), across(at.y, pt(tall))));
                    moved.update(cx, |tile, cx| tile.aim(to).then(|| cx.notify()));
                }
            });
            window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    tile.update(cx, |tile, cx| tile.aim(None).then(|| cx.notify()));
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

/// What a picture was painted of.
#[derive(Clone, Debug, PartialEq)]
struct Painted {
    shows: Shows,
    size: (f32, f32),
    scale: f32,
    pose: Pose,
    looks: Looks,
}

/// How a picture leans with the pointer, and what it was last painted as.
#[derive(Debug)]
struct Tile {
    over: bool,
    x: SpringValue,
    y: SpringValue,
    up: SpringValue,
    /// By day and by night.
    shown: [Option<(Painted, Arc<RenderImage>)>; 2],
    /// What the last frames showed, which may still be on its way to the
    /// screen.
    gone: VecDeque<Arc<RenderImage>>,
}

/// How many replaced pictures are kept before the oldest is let go.
const KEPT: usize = 3;

impl Default for Tile {
    fn default() -> Self {
        let at = || SpringValue::at(motion::lift(), 0.0);
        Self { over: false, x: at(), y: at(), up: at(), shown: [None, None], gone: VecDeque::new() }
    }
}

impl Tile {
    /// The pointer is at `to`, from -1 to 1 each way, or isn't over it. True
    /// when that changes anything.
    fn aim(&mut self, to: Option<(f32, f32)>) -> bool {
        let was = (self.over, self.x.target(), self.y.target());
        self.over = to.is_some();
        let (x, y) = to.unwrap_or_default();
        self.x.aim(x.into());
        self.y.aim(y.into());
        self.up.aim(share(self.over));
        was != (self.over, self.x.target(), self.y.target())
    }

    /// Goes on to `now`. Says whether it still moves.
    fn tick(&mut self, reduce: bool, now: Instant) -> bool {
        let springs = [&mut self.x, &mut self.y, &mut self.up];
        if reduce {
            springs.into_iter().for_each(|spring| spring.jump(0.0));
            return false;
        }
        springs.into_iter().fold(false, |moving, spring| {
            spring.tick(now);
            moving || spring.moving()
        })
    }

    fn pose(&self) -> Pose {
        Pose { x: self.x.value() as f32, y: self.y.value() as f32, up: self.up.value() as f32 }
    }

    /// Puts `next` in place of what one of its two pictures was.
    fn replace(&mut self, at: usize, next: Option<(Painted, Arc<RenderImage>)>, window: &mut Window) {
        let old = std::mem::replace(&mut self.shown[at], next);
        self.gone.extend(old.map(|(_, image)| image));
        while self.gone.len() > KEPT {
            if let Some(image) = self.gone.pop_front() {
                window.drop_image(image).ok();
            }
        }
    }

    fn let_go(&mut self, window: &mut Window) {
        for image in self.shown.iter_mut().filter_map(Option::take).map(|(_, image)| image).chain(self.gone.drain(..)) {
            window.drop_image(image).ok();
        }
    }
}

/// Paints `shows`, afresh only when something in it has changed. One that
/// follows the time of day turns from one to the other through both.
fn paint_scene(
    at: Bounds<Pixels>,
    shows: Shows,
    scenes: &Entity<Scenes>,
    tile: &Entity<Tile>,
    window: &mut Window,
    cx: &mut App,
) {
    let pose = tile.read(cx).pose();
    let (looks, night) = {
        let scenes = scenes.read(cx);
        (shows.of(&scenes.looks), if shows.keeps_its_time() { 0.0 } else { scenes.night() })
    };
    let (wide, high) = (f32::from(at.size.width), f32::from(at.size.height));
    let want = Painted { shows, size: (wide, high), scale: window.scale_factor(), pose, looks };
    for (time, much) in [if night < 1.0 { 1.0 } else { 0.0 }, night].into_iter().enumerate() {
        if much <= 0.0 {
            tile.update(cx, |tile, _| tile.replace(time, None, window));
            continue;
        }
        let held = tile.read(cx).shown[time].as_ref().filter(|(of, _)| *of == want).map(|(_, image)| image.clone());
        let image = held.or_else(|| {
            let (pixels, (wide, high)) =
                scenes.update(cx, |scenes, _| scenes.painter.paint(shows, want.size, want.scale, time == 1, pose, &want.looks));
            let image = bitmap(wide, high, pixels)?;
            tile.update(cx, |tile, _| tile.replace(time, Some((want.clone(), image.clone())), window));
            Some(image)
        });
        if let Some(image) = image {
            window.with_opacity(Some(much), false, |window| {
                window.paint_image(at, at, pt(shape::ROUND).into(), image, 0, false).ok();
            });
        }
    }
}

/// `at` with its edges on the screen's pixels, where a painted picture is as
/// sharp as it was painted.
fn on_pixels(at: Bounds<Pixels>, scale: f32) -> Bounds<Pixels> {
    let snap = |v: Pixels| pt((f32::from(v) * scale).round() / scale);
    let (from, to) = (at.origin.map(snap), at.bottom_right().map(snap));
    Bounds::from_corners(from, to)
}

/// Where a picture lies, whole and in the middle of `at`.
fn fitted(at: Bounds<Pixels>, image: &RenderImage) -> Bounds<Pixels> {
    let (own, room) = (image.size(0), (f32::from(at.size.width), f32::from(at.size.height)));
    let (wide, high) = (own.width.0 as f32, own.height.0 as f32);
    let fit = (room.0 / wide.max(1.0)).min(room.1 / high.max(1.0));
    let fits = size(pt(wide * fit), pt(high * fit));
    Bounds::new(at.center() - point(fits.width / 2.0, fits.height / 2.0), fits)
}

/// The ring round the chosen picture, from the corner of the row they are in.
#[derive(Debug)]
struct Ring {
    across: Reach,
    down: Reach,
    chosen: Option<usize>,
}

impl Default for Ring {
    fn default() -> Self {
        Self { across: Reach::at(0.0, 0.0), down: Reach::at(0.0, 0.0), chosen: None }
    }
}

impl Ring {
    /// Sends it round picture `chosen`, which is at `target`. In one row it
    /// reaches over; to another row it goes as it is. When only the row was
    /// laid out again it is simply there.
    fn follow(&mut self, chosen: usize, target: Bounds<Pixels>, reduce: bool, now: Instant) -> (Bounds<Pixels>, bool) {
        let edge = |at: Pixels| f64::from(f32::from(at));
        let across = (edge(target.left()), edge(target.right()));
        let down = (edge(target.top()), edge(target.bottom()));
        let lies = (self.across.target(), self.down.target()) == (across, down);
        if self.chosen.is_none_or(|last| last == chosen && !lies) || reduce {
            self.across.jump(across.0, across.1);
            self.down.jump(down.0, down.1);
        } else if !lies {
            let gait = if self.down.target() == down { motion::ring() } else { Gait::whole(spring::slide()) };
            self.across.aim(across.0, across.1, gait);
            self.down.aim(down.0, down.1, gait);
        }
        self.chosen = Some(chosen);
        let ((left, right), (top, foot)) = (self.across.tick(now), self.down.tick(now));
        let at = |x: f64, y: f64| point(pt(x as f32), pt(y as f32));
        (Bounds::from_corners(at(left, top), at(right, foot)), self.across.moving() || self.down.moving())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use merlin_theme::blend::Hue;

    use super::*;

    const FRAME: Duration = Duration::from_micros(16_667);

    fn looks(side: f32, tint: f32) -> Looks {
        Looks { hues: vec![Hue::GREY], angle: 135.0, strength: 0.5, accents: [Rgba::BLACK, Rgba::WHITE], side, tint }
    }

    fn at(x: f32, y: f32) -> Bounds<Pixels> {
        Bounds::new(point(pt(x), pt(y)), size(pt(100.0), pt(84.0)))
    }

    #[test]
    fn a_picture_lifts_leans_and_comes_to_rest() {
        let mut tile = Tile::default();
        let start = Instant::now();
        assert!(!tile.aim(None), "nothing was over it");
        assert!(tile.aim(Some((1.0, -1.0))));
        assert!(!tile.aim(Some((1.0, -1.0))), "a pointer that stays changes nothing");
        let frames = (1..240).take_while(|frame| tile.tick(false, start + FRAME * *frame)).count();
        assert!((6..60).contains(&frames), "it took {frames} frames");
        assert_eq!(tile.pose(), Pose { x: 1.0, y: -1.0, up: 1.0 });
        assert!(tile.aim(None));
        assert!(!tile.tick(true, start), "with Reduce Motion it lies flat at once");
        assert_eq!(tile.pose(), Pose::default());
    }

    #[test]
    fn the_ring_reaches_over_in_its_row_and_keeps_its_shape_to_another() {
        let start = Instant::now();
        let mut ring = Ring::default();
        assert_eq!(ring.follow(0, at(4.0, 4.0), false, start), (at(4.0, 4.0), false), "there from the first frame");
        let widest = |ring: &mut Ring, chosen: usize, target: Bounds<Pixels>, from: Instant| {
            (1..120).fold(0f32, |widest, frame| {
                let (lies, _) = ring.follow(chosen, target, false, from + FRAME * frame);
                widest.max(f32::from(lies.size.width))
            })
        };
        let over = widest(&mut ring, 1, at(116.0, 4.0), start);
        assert!((120.0..180.0).contains(&over), "it was {over} wide on its way over");
        assert_eq!(ring.follow(1, at(116.0, 4.0), false, start + FRAME * 200), (at(116.0, 4.0), false));
        let below = widest(&mut ring, 2, at(4.0, 120.0), start + FRAME * 200);
        assert!(below < 101.0, "it was {below} wide on its way down");
        // The window got wider: it doesn't travel for that.
        assert_eq!(ring.follow(2, at(4.0, 130.0), false, start + FRAME * 400), (at(4.0, 130.0), false));
        assert_eq!(ring.follow(0, at(4.0, 4.0), true, start + FRAME * 401), (at(4.0, 4.0), false), "nor with Reduce Motion");
    }

    #[test]
    fn pictures_turn_with_the_other_choices() {
        let start = Instant::now();
        let mut scenes = Scenes::new(&looks(0.0, 0.0), false);
        assert!(!scenes.follow(looks(0.0, 0.0), false, false, start), "nothing to do");
        assert!(scenes.follow(looks(1.0, 0.0), true, false, start));
        let frames = (1..240).take_while(|frame| scenes.follow(looks(1.0, 0.0), true, false, start + FRAME * *frame)).count();
        assert!((15..90).contains(&frames), "it took {frames} frames");
        assert_eq!((scenes.night(), scenes.looks.side), (1.0, 1.0));
        // The tint comes in, and then goes where the slider is.
        assert!(scenes.follow(looks(1.0, 0.2), true, false, start + FRAME * 300));
        assert!(scenes.looks.tint < 0.2);
        scenes.follow(looks(1.0, 0.6), true, false, start + FRAME * 301);
        assert_eq!(scenes.looks.tint, 0.6);
        assert!(!scenes.follow(looks(0.0, 0.0), false, true, start + FRAME * 302), "at once with Reduce Motion");
        assert_eq!((scenes.night(), scenes.looks.side, scenes.looks.tint), (0.0, 0.0, 0.0));
    }

    #[test]
    fn a_picture_lies_on_whole_pixels() {
        let lies = on_pixels(Bounds::new(point(pt(10.3), pt(4.1)), size(pt(144.66), pt(94.0))), 2.0);
        assert_eq!(lies, Bounds::from_corners(point(pt(10.5), pt(4.0)), point(pt(155.0), pt(98.0))));
    }
}

//! A button that does its own waiting: it looks, fills up and ends in a tick
//! in its own place, changing its width to fit each word. It keeps the
//! keyboard's focus all the way. One for what can't be undone has to be held
//! down ([`CarryButton::held`]): it fills under the press, and drains when it
//! is let go.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, ClickEvent, DispatchPhase, ElementId, Entity, HitboxBehavior, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Role as AxRole, SharedString, Window, canvas, div, prelude::*,
};
use merlin_theme::chrome::panel_tile;
use merlin_theme::motion::waiting::button as motion;
use merlin_theme::motion::{Curve, curve, duration, marks, press_scale};
use merlin_theme::tokens::{geometry, opacity, page_controls, space};
use merlin_theme::{Role, Theme};

use crate::button::{ButtonSize, ButtonVariant, Look};
use crate::clip::part;
use crate::glyph::{tick, tick_at};
use crate::hold::{self, Grip};
use crate::icon::{IconSize, IconWeight, icon};
use crate::motion::{use_hover_fade, use_since, use_spring, use_tween};
use crate::press::Interaction;
use crate::style::{Radius, TextVariant, Tokens, Weight, color, pt, text, text_size_width, theme};
use crate::torch::Catches;
use crate::waiting::{TilesSize, tiles};

/// What the button has come to.
#[derive(Clone, Debug, PartialEq)]
pub enum Carries {
    /// It can be pressed.
    Ready(SharedString),
    /// It can be pressed, and is the one thing to do now.
    Next(SharedString),
    /// At work, with no saying how far: the tiles stand before its words.
    Busy(SharedString),
    /// At work and this far, 0 to 1: it fills from the left.
    Filling(SharedString, f64),
    /// Done: a tick draws itself before its words.
    Done(SharedString),
}

impl Carries {
    pub fn words(&self) -> &SharedString {
        match self {
            Self::Ready(words) | Self::Next(words) | Self::Busy(words) | Self::Filling(words, _) | Self::Done(words) => words,
        }
    }

    /// It waits for a press.
    pub fn open(&self) -> bool {
        matches!(self, Self::Ready(_) | Self::Next(_))
    }

    /// It is in the colours of the one thing to do.
    fn strong(&self) -> bool {
        matches!(self, Self::Next(_) | Self::Done(_))
    }

    /// The same words with the same mark before them.
    fn like(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other) && self.words() == other.words()
    }
}

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type Work = Rc<dyn Fn(&mut Window, &mut App)>;

/// What it takes to press one that can't be undone.
struct Hold {
    grip: Entity<Grip>,
    /// What it says while it is held.
    keep: SharedString,
    asks: Work,
}

#[derive(IntoElement)]
pub struct CarryButton {
    id: ElementId,
    carries: Carries,
    size: ButtonSize,
    variant: ButtonVariant,
    symbol: Option<SharedString>,
    tile: bool,
    disabled: bool,
    hold: Option<Hold>,
    on_click: Option<OnClick>,
}

debug_fields!(CarryButton { id, carries, size, variant, symbol, tile, disabled });

impl CarryButton {
    pub fn new(id: impl Into<ElementId>, carries: Carries) -> Self {
        Self {
            id: id.into(),
            carries,
            size: ButtonSize::default(),
            variant: ButtonVariant::default(),
            symbol: None,
            tile: false,
            disabled: false,
            hold: None,
            on_click: None,
        }
    }
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }
    /// Its colours while it only waits for a press.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }
    /// A symbol before its words while it waits for a press.
    pub fn icon(mut self, symbol: impl Into<SharedString>) -> Self {
        self.symbol = Some(symbol.into());
        self
    }
    /// One of a panel's tiles, as wide as its place.
    pub fn tile(mut self) -> Self {
        self.tile = true;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// It has to be held down until it is full, and says `keep` meanwhile.
    /// VoiceOver can't hold: its press does `asks` instead.
    pub fn held(
        mut self,
        grip: &Entity<Grip>,
        keep: impl Into<SharedString>,
        asks: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.hold = Some(Hold { grip: grip.clone(), keep: keep.into(), asks: Rc::new(asks) });
        self
    }
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

/// The words it shows, the ones before them, and when they changed.
struct Turning {
    now: Carries,
    was: Option<Carries>,
    since: Option<Instant>,
}

/// How its words are set.
#[derive(Clone)]
struct Set {
    variant: TextVariant,
    ink: Role,
    symbol: Option<SharedString>,
}

/// One set of words with its mark, centred in the button.
#[allow(clippy::too_many_arguments, reason = "what it says and how it is set")]
fn said(
    id: (ElementId, &'static str),
    carries: &Carries,
    since: Duration,
    set: &Set,
    (strength, down): (f32, f32),
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let mark = match carries {
        Carries::Busy(_) => Some(tiles((id.0, id.1), TilesSize::Small).tone(set.ink).into_any_element()),
        Carries::Done(_) => {
            let (drawn, drawing) = tick_at(since, theme.reduce_motion);
            if drawing {
                window.request_animation_frame();
            }
            Some(tick(drawn, IconSize::Small, set.ink, theme).into_any_element())
        }
        _ => set
            .symbol
            .clone()
            .map(|symbol| icon(symbol, set.ink, IconSize::Small, IconWeight::Medium, theme, window, cx).into_any_element()),
    };
    div()
        .absolute()
        .inset_0()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(pt(GAP))
        .opacity(strength)
        .when(down != 0.0, |words| words.top(pt(down)).bottom(pt(-down)))
        .children(mark)
        .child(text(carries.words().clone(), set.variant, Some(set.ink), theme).weight(Weight::Medium).whitespace_nowrap())
        .into_any_element()
}

const GAP: f32 = space::XS + space::HAIR;

/// Listens over what it fills for the button being held with the pointer.
fn holds(grip: Entity<Grip>, work: Work) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds: Bounds<Pixels>, hitbox, window, _| {
            let begins = grip.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left && hitbox.is_hovered(window) {
                    let work = work.clone();
                    hold::press(&begins, false, move |window, cx| work(window, cx), window, cx);
                }
            });
            let leaves = grip.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && !leaves.read(cx).by_key() && !bounds.contains(&event.position) {
                    hold::let_go(&leaves, cx);
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && !grip.read(cx).by_key() {
                    hold::let_go(&grip, cx);
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

/// Return or the space bar, by itself.
fn presses(key: &gpui::Keystroke) -> bool {
    matches!(key.key.as_str(), "enter" | "space") && !key.modifiers.modified()
}

impl RenderOnce for CarryButton {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let reduce = theme.reduce_motion;
        let interaction = Interaction::of(&self.id, window, cx);
        let scale = interaction.scale(press_scale::CONTROL, window, cx);
        let (height, padding, variant) =
            if self.tile { (page_controls::TILE, space::SM, TextVariant::Body) } else { self.size.shape() };
        let round = if self.tile { Radius::Tile } else { Radius::Pill };
        let open = !self.disabled && self.carries.open();
        let focused = !self.disabled && window.last_input_was_keyboard() && interaction.focus.is_focused(window);

        // Held, it says to keep on, and how far it is.
        let hold = self.hold.take();
        let mut gripped = None;
        let mut says = self.carries.clone();
        if let Some(hold) = &hold {
            if hold.grip.read(cx).by_key() && !interaction.focus.is_focused(window) {
                hold::let_go(&hold.grip, cx);
            }
            let (grip, now) = (hold.grip.read(cx), Instant::now());
            if grip.moving(now) {
                window.request_animation_frame();
            }
            gripped = Some(grip.filled(now));
            if open && grip.tells() {
                says = Carries::Ready(hold.keep.clone());
            }
        }

        let first = says.clone();
        let state = window.use_keyed_state((self.id.clone(), "words"), cx, |_, _| Turning { now: first, was: None, since: None });
        let (was, since) = state.update(cx, |turning, _| {
            if !turning.now.like(&says) {
                let was = std::mem::replace(&mut turning.now, says.clone());
                (turning.was, turning.since) = ((!reduce).then_some(was), Some(Instant::now()));
            }
            turning.now = says.clone();
            (turning.was.clone(), turning.since.map(|since| since.elapsed()))
        });
        let share = |of: Duration| since.map_or(1.0, |since| (since.as_secs_f64() / of.as_secs_f64()).min(1.0));
        let gone = curve::EXIT.ease(share(motion::LEAVE)) as f32;
        let here = if reduce { 1.0 } else { curve::SLIDE.ease(share(motion::ARRIVE)) as f32 };
        if here < 1.0 || gone < 1.0 {
            window.request_animation_frame();
        }

        let mark = match &says {
            Carries::Busy(_) => TilesSize::Small.points() + GAP,
            Carries::Done(_) => IconSize::Small.points() + GAP,
            _ if self.symbol.is_some() => IconSize::Small.points() + GAP,
            _ => 0.0,
        };
        let words = text_size_width(says.words(), variant, Weight::Medium, variant.style().size, window);
        let own = (words + mark + 2.0 * (padding + geometry::HAIRLINE)).ceil();
        let wide = use_spring((self.id.clone(), "width"), motion::width(), f64::from(own), reduce, window, cx) as f32;

        let over = open && interaction.hovered(cx);
        let warm = use_hover_fade((self.id.clone(), "warmth"), over, reduce, window, cx) as f32;
        // Held, the fill says it is pressed.
        let pressed = interaction.pressed(cx) && open && hold.is_none();

        // What has filled it, with the words turned over inside it. Done, it
        // stays a moment and then clears; what was held stays full for as
        // long as it says what it did.
        let filled = match (&self.carries, gripped) {
            (Carries::Filling(_, share), None) => Some(*share),
            (Carries::Done(_), None) | (Carries::Busy(_) | Carries::Done(_) | Carries::Filling(..), Some(_)) => Some(1.0),
            (_, Some(share)) => {
                // It was full until it could be pressed again, and drains.
                let full = since.filter(|_| was.as_ref().is_some_and(|was| !was.open()));
                let left = full.map_or(0.0, |since| 1.0 - since.as_secs_f64() / marks::hold::DRAINS.as_secs_f64());
                if left > 0.0 {
                    window.request_animation_frame();
                }
                Some(share.max(left)).filter(|share| *share > 0.0)
            }
            _ => None,
        };
        let pour = match gripped {
            Some(_) => filled.unwrap_or(0.0),
            None => {
                let (id, still) = ((self.id.clone(), "fill"), reduce || filled.is_none());
                use_spring(id, motion::fill(), filled.unwrap_or(0.0), still, window, cx)
            }
        };
        let done = hold.is_none() && matches!(self.carries, Carries::Done(_));
        let full = done && pour >= motion::COVERS;
        let clears = match use_since((self.id.clone(), "full"), full, true, window, cx) {
            _ if !full => 1.0,
            Some(since) if !reduce => {
                let t = since.saturating_sub(motion::CLEARS_AFTER).as_secs_f64() / motion::CLEARS.as_secs_f64();
                if t < 1.0 {
                    window.request_animation_frame();
                }
                1.0 - curve::MOVE.ease(t.min(1.0)) as f32
            }
            // It was done when it was first drawn.
            _ => 0.0,
        };
        let filled = filled.filter(|_| pour > 0.0 && clears > 0.0);

        // Done, its plate takes its new colour under what covers it.
        let strong = use_tween(
            (self.id.clone(), "strong"),
            if says.strong() && (full || !done) { 1.0 } else { 0.0 },
            duration::BASE,
            Curve::Linear,
            reduce,
            window,
            cx,
        ) as f32;
        let plate = |look: Look| {
            let rest = theme.colors.get(look.fill).towards(theme.colors.get(look.hover), warm);
            if pressed { theme.colors.get(look.pressed) } else { rest }
        };
        let (calm, next) = (self.variant.look(), ButtonVariant::Primary.look());
        let tile = self.tile.then(|| panel_tile(&theme));
        let ground = match &tile {
            Some(look) => look.rest.towards(look.hover, warm),
            None if hold.is_some() => plate(calm),
            None => plate(calm).towards(plate(next), strong),
        };
        let ink = match hold {
            None if strong > 0.5 => next.text,
            _ if self.tile => Role::TextPrimary,
            _ => calm.text,
        };

        let time = since.unwrap_or(duration::PROMPT_DONE);
        let mut faces = Vec::new();
        for (layer, ink) in [("calm", ink)].into_iter().chain(filled.map(|_| ("poured", Role::TextOnAccent))) {
            let set = Set { variant, ink, symbol: self.symbol.clone().filter(|_| self.carries == says) };
            let mut face = Vec::new();
            if let Some(was) = was.as_ref().filter(|_| gone < 1.0) {
                let at = (1.0 - gone, -motion::UP * gone);
                let was_set = Set { symbol: self.symbol.clone().filter(|_| was.open() && self.carries != says), ..set.clone() };
                // Its tick was drawn long ago.
                let drawn = duration::PROMPT_DONE;
                face.push(said(((self.id.clone(), layer).into(), "was"), was, drawn, &was_set, at, &theme, window, cx));
            }
            let at = (here, motion::FROM * (1.0 - here));
            face.push(said(((self.id.clone(), layer).into(), "now"), &says, time, &set, at, &theme, window, cx));
            faces.push(face);
        }
        let poured = filled.and_then(|_| faces.pop()).map(|face| {
            let tone = if hold.is_some() { Role::Danger } else { Role::Accent };
            let whole = div().size_full().overflow_hidden().radius(round).fill(tone, &theme).relative().children(face);
            div().absolute().inset_0().opacity(clears).child(part(whole, pour as f32))
        });
        let value =
            if let Carries::Filling(_, share) = &self.carries { Some(format!("{:.0} percent", share * 100.0)) } else { None };
        let button = div()
            .id(self.id.clone())
            .role(AxRole::Button)
            .aria_label(self.carries.words().clone())
            .when_some(value, |button, value| button.aria_value(value))
            .aria_disabled(self.disabled || !self.carries.open())
            .relative()
            .flex_none()
            .h(pt(height))
            .radius(round)
            .overflow_hidden()
            .bg(color(ground))
            .map(|button| if self.tile { button.w_full() } else { button.self_center().w(pt(wide)) })
            .when_some(tile, |button, look| {
                button.border(pt(page_controls::LINE)).border_color(color(look.line)).child(Catches { round: round.value() })
            })
            .when(self.disabled, |button| button.opacity(opacity::DISABLED))
            .child(div().absolute().inset_0().scale(scale).children(faces.pop().unwrap_or_default()))
            .children(poured)
            .when(focused, |button| {
                button.child(
                    div()
                        .absolute()
                        .inset_0()
                        .radius(round)
                        .border(pt(geometry::FOCUS_RING))
                        .border_color(color(theme.colors.get(Role::FocusRing))),
                )
            });
        let button = interaction.wire(button, !self.disabled);
        let Some(handler) = self.on_click.filter(|_| open) else { return button };
        let Some(Hold { grip, asks, .. }) = hold else {
            let tapped = interaction.clone();
            return button.cursor_pointer().on_click(move |event, window, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    tapped.tap(cx);
                }
                handler(event, window, cx);
            });
        };
        let work: Work = Rc::new(move |window, cx| handler(&ClickEvent::default(), window, cx));
        let (by_key, done, left) = (grip.clone(), work.clone(), grip.clone());
        button
            .cursor_pointer()
            .on_key_down(move |event, window, cx| {
                if presses(&event.keystroke) {
                    cx.stop_propagation();
                    let work = done.clone();
                    hold::press(&by_key, true, move |window, cx| work(window, cx), window, cx);
                }
            })
            .on_key_up(move |_, _, cx| {
                if left.read(cx).by_key() {
                    hold::let_go(&left, cx);
                }
            })
            .on_a11y_action(gpui::accesskit::Action::Click, move |_, window, cx| asks(window, cx))
            .child(holds(grip, work))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filling_up_doesnt_turn_its_words_over_at_every_report() {
        let at = |share| Carries::Filling("Getting 0.6.26".into(), share);
        assert!(at(0.1).like(&at(0.4)));
        assert!(!at(1.0).like(&Carries::Done("Restarting".into())));
        assert!(!Carries::Ready("Add".into()).like(&Carries::Busy("Add".into())), "the mark changes");
    }

    #[test]
    fn it_takes_presses_only_while_it_waits_for_one() {
        assert!(Carries::Ready("Check Now".into()).open() && Carries::Next("Update and Restart".into()).open());
        for busy in [Carries::Busy("Checking".into()), Carries::Filling("Getting".into(), 0.5), Carries::Done("Done".into())] {
            assert!(!busy.open());
        }
    }
}

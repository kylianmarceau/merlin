//! A Space's colours, mixed where they show: a panel over the page's lower
//! corner, from the palette button on a new tab or the Space's menu. Every
//! change goes on at once, and Undo takes it off again.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gpui::{
    AnyElement, App, Bounds, Context, DispatchPhase, ElementId, Entity, FocusHandle, KeyDownEvent, MouseButton, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Window, canvas, div, prelude::*,
};
use merlin_protocol::TabLayout;
use merlin_protocol::vocabulary::{AppearanceAccent, AppearanceMode};
use merlin_state::prefs::SimpleKey;
use merlin_state::space_colour::{SPACE_COLOURS, closest};
use merlin_state::store::{AnchorName, PopoverName};
use merlin_state::surfaces::PopoverLayer;
use merlin_state::workspace_theme::{MOST_STOPS, TEXTURES, WorkspaceTheme, space_theme};
use merlin_theme::blend::{Blend, Hue, PLUMAGES, Plumage, ramp};
use merlin_theme::chrome::panel_theme;
use merlin_theme::motion::{colour_panel as motion, spring, telling};
use merlin_theme::tokens::colour_panel as token;
use merlin_theme::tokens::{geometry, new_tab, radius, space};
use merlin_theme::{Rgba, Role, Theme};
use merlin_ui::blend_picture::blend_picture;
use merlin_ui::button::IconButton;
use merlin_ui::colour_mix as mix;
use merlin_ui::colour_wheel::{
    Pull, Ripple, SliderLook, WheelFace, dial_angle, needle, off_wheel, paint_feather, paint_sand, wheel_face,
};
use merlin_ui::controls::{Segment, Segmented};
use merlin_ui::icon::{IconWeight, icon_ink};
use merlin_ui::leaving::use_held;
use merlin_ui::motion::{SpringValue, use_eased, use_hover_fade, use_spring};
use merlin_ui::popover::{Frame, Placement, Popover, PopoverLook};
use merlin_ui::pour::{Landing, use_pour};
use merlin_ui::press::Interaction;
use merlin_ui::shell_wash::hues;
use merlin_ui::slider::Slider;
use merlin_ui::style::{TextVariant, Tokens, Weight, color, pt, text, theme};
use merlin_ui::surface::shadow_of;
use merlin_ui::tooltip::{TooltipSpec, with_tooltip};
use merlin_ui::torch::{Catches, torch_lit};
use merlin_ui::tulip::tulip;

use crate::model::WindowModel;
use crate::settings_panes::set_look;

/// Changes that can be taken back, the oldest forgotten first.
const UNDO: usize = 60;
/// How much further a blend's tulip opens under the pointer.
const WELCOME: f64 = 1.3;
/// Pressed this far from the notch, the dial's comes to the pointer.
const GRIP: f64 = 40.0;

const NAMES: [&str; 3] = ["First colour", "Second colour", "Third colour"];

/// What a change was made with. One stroke of a slider is one change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edit {
    Whole,
    Colour,
    Strength,
    Grain,
    Turn,
}

/// What the pointer has hold of.
#[derive(Clone, Debug)]
enum Held {
    /// A colour, from where they all were, and how far off its middle.
    Colour { index: usize, from: Vec<Hue>, off: Hue },
    /// The dial, this far round from its notch.
    Dial { off: f64 },
}

/// The panel's state in one window.
pub struct ColourPanel {
    model: Entity<WindowModel>,
    focus: FocusHandle,
    open: bool,
    /// By Space, or the window's own.
    undo: HashMap<Option<String>, Vec<WorkspaceTheme>>,
    last: Option<(Edit, Instant)>,
    /// Exactly where the colours last put on are: a Space keeps them as the
    /// screen can show them, which some near the rim are not.
    placed: Option<(Vec<String>, Vec<Hue>)>,
    held: Option<Held>,
    pointer: Option<Hue>,
    ripples: Vec<(Hue, Instant, f32)>,
    handles: [Handle; 3],
    bloom: SpringValue,
    strength: SpringValue,
    grain: SpringValue,
    angle: SpringValue,
    wheel: Rc<Cell<Bounds<Pixels>>>,
    dial: Rc<Cell<Bounds<Pixels>>>,
}

impl std::fmt::Debug for ColourPanel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ColourPanel").field("open", &self.open).field("held", &self.held).finish_non_exhaustive()
    }
}

/// A colour's handle on its springs.
#[derive(Clone, Debug)]
struct Handle {
    x: SpringValue,
    y: SpringValue,
    shown: SpringValue,
}

impl Handle {
    fn new() -> Self {
        let place = || SpringValue::at(motion::handle(), 0.0).resting_within(0.0005, 0.005);
        Self { x: place(), y: place(), shown: SpringValue::at(motion::shown(), 0.0) }
    }

    fn place(&self) -> Hue {
        Hue { x: self.x.value() as f32, y: self.y.value() as f32 }
    }
}

/// What the panel shows this frame.
struct Shown {
    wears: WorkspaceTheme,
    stops: Vec<Hue>,
    handles: [(Hue, f32); 3],
    bloom: f32,
    strength: (f32, f32),
    grain: (f32, f32),
    angle: f32,
    ripples: Vec<Ripple>,
}

/// The Space showing, its name, and what it wears.
fn showing(model: &WindowModel, accent: AppearanceAccent, cx: &App) -> Subject {
    let prefs = crate::prefs::get(cx);
    let id = model.state().active_space.clone();
    let space = id.as_ref().and_then(|id| prefs.spaces.iter().find(|space| space.id == *id));
    let own = space_theme(&prefs.spaces, id.as_deref(), prefs.workspace_theme.as_ref()).cloned();
    Subject {
        id: space.map(|space| space.id.clone()),
        name: space.map(|space| space.name.clone()),
        wears: own.unwrap_or_else(|| merlin_state::space_colour::beside(accent).theme()),
        alone: prefs.spaces.len() <= 1,
    }
}

struct Subject {
    id: Option<String>,
    name: Option<String>,
    wears: WorkspaceTheme,
    /// Merlin's accent goes along with the only Space there is.
    alone: bool,
}

impl ColourPanel {
    pub fn new(model: &Entity<WindowModel>, cx: &mut Context<Self>) -> Self {
        let slider = || SpringValue::at(motion::slider(), 0.0).resting_within(0.001, 0.01);
        Self {
            model: model.clone(),
            focus: cx.focus_handle(),
            open: false,
            undo: HashMap::new(),
            last: None,
            placed: None,
            held: None,
            pointer: None,
            ripples: Vec::new(),
            handles: std::array::from_fn(|_| Handle::new()),
            bloom: SpringValue::at(motion::bloom(), 0.0),
            strength: slider(),
            grain: slider(),
            angle: SpringValue::at(motion::dial(), 0.0).resting_within(0.05, 0.5),
            wheel: Rc::default(),
            dial: Rc::default(),
        }
    }

    fn subject(&self, cx: &App) -> Subject {
        let model = self.model.read(cx);
        let accent = model.snapshot().map_or(AppearanceAccent::Ocean, |s| s.appearance.accent);
        showing(model, accent, cx)
    }

    /// Where `wears`' colours are on the wheel.
    fn places(&self, wears: &WorkspaceTheme) -> Vec<Hue> {
        match &self.placed {
            Some((kept, places)) if *kept == wears.stops => places.clone(),
            _ => hues(wears).into_iter().map(Hue::held).collect(),
        }
    }

    /// Remembers what is worn before `edit` changes it.
    fn keep(&mut self, edit: Edit, subject: &Subject) {
        let now = Instant::now();
        let same = self.last.is_some_and(|(last, at)| last == edit && now.duration_since(at) < motion::STROKE);
        self.last = (edit != Edit::Whole).then_some((edit, now));
        if same {
            return;
        }
        let undo = self.undo.entry(subject.id.clone()).or_default();
        undo.push(subject.wears.clone());
        if undo.len() > UNDO {
            undo.remove(0);
        }
    }

    fn put_on(&mut self, wears: WorkspaceTheme, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| model.wear(wears, cx));
        cx.notify();
    }

    /// Changes what is worn, and remembers what was.
    fn edit(&mut self, edit: Edit, change: impl FnOnce(&mut WorkspaceTheme), cx: &mut Context<Self>) {
        let subject = self.subject(cx);
        self.keep(edit, &subject);
        let mut wears = subject.wears;
        change(&mut wears);
        self.put_on(wears, cx);
    }

    /// Puts the colours at `stops`, exactly.
    fn place(&mut self, stops: Vec<Hue>, mut wears: WorkspaceTheme, cx: &mut Context<Self>) {
        wears.stops = mix::kept(&stops);
        self.placed = Some((wears.stops.clone(), stops));
        self.put_on(wears, cx);
    }

    fn ripple(&mut self, from: Hue, force: f32) {
        self.ripples.push((from, Instant::now(), force));
    }

    /// Other colours as they come, with the accent beside them.
    fn dress(&mut self, wears: WorkspaceTheme, subject: &Subject, cx: &mut Context<Self>) {
        self.keep(Edit::Whole, subject);
        if let Some(first) = hues(&wears).first() {
            self.ripple(*first, 1.0);
        }
        if subject.alone {
            let accent = closest(wears.stops.first().map_or("", String::as_str)).accent;
            set_look(&self.model, cx, |look| look.accent = accent);
        }
        self.put_on(wears, cx);
    }

    fn add(&mut self, cx: &mut Context<Self>) {
        let subject = self.subject(cx);
        let stops = self.places(&subject.wears);
        let Some(more) = mix::added(&stops) else { return };
        self.keep(Edit::Whole, &subject);
        // It comes out of the first.
        let from = self.handles[0].place();
        let new = &mut self.handles[stops.len()];
        new.x.jump(from.x.into());
        new.y.jump(from.y.into());
        self.ripple(stops[0], 0.8);
        self.place(more, subject.wears, cx);
    }

    fn remove(&mut self, cx: &mut Context<Self>) {
        let subject = self.subject(cx);
        let mut stops = self.places(&subject.wears);
        if stops.len() > 1 {
            self.keep(Edit::Whole, &subject);
            stops.pop();
            self.place(stops, subject.wears, cx);
        }
    }

    fn shuffle(&mut self, cx: &mut Context<Self>) {
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |since| since.as_nanos() as u64);
        let (stops, angle) = mix::shuffled(mix::dice(seed));
        let subject = self.subject(cx);
        self.keep(Edit::Whole, &subject);
        self.ripple(Hue::GREY, 1.2);
        self.place(stops, WorkspaceTheme { angle, ..subject.wears }, cx);
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        let subject = self.subject(cx);
        self.last = None;
        if let Some(before) = self.undo.get_mut(&subject.id).and_then(Vec::pop) {
            self.put_on(before, cx);
        }
    }

    /// A press on the wheel: on a colour it takes that one, elsewhere the
    /// first comes to it.
    fn press_wheel(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let at = off_wheel(self.wheel.get().center(), position);
        let subject = self.subject(cx);
        let stops = self.places(&subject.wears);
        // The first lies over the others.
        let hit = (0..stops.len()).find(|&index| {
            let size = if index == 0 { token::wheel::LEAD } else { token::wheel::HANDLE + space::SM };
            (stops[index].x - at.x).hypot(stops[index].y - at.y) * token::wheel::RADIUS <= size / 2.0
        });
        if hit.is_none() && at.rich() > token::wheel::REACH {
            return;
        }
        window.focus(&self.focus, cx);
        self.last = None;
        self.keep(Edit::Colour, &subject);
        let index = hit.unwrap_or(0);
        let off = hit.map_or(Hue::GREY, |index| Hue { x: stops[index].x - at.x, y: stops[index].y - at.y });
        self.held = Some(Held::Colour { index, from: stops, off });
        if hit.is_none() {
            self.drag(position, cx);
        }
        cx.notify();
    }

    fn press_dial(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let subject = self.subject(cx);
        window.focus(&self.focus, cx);
        self.last = None;
        self.keep(Edit::Turn, &subject);
        let off = (dial_angle(self.dial.get().center(), position) - subject.wears.angle + 540.0).rem_euclid(360.0) - 180.0;
        self.held = Some(Held::Dial { off: if off.abs() > GRIP { 0.0 } else { off } });
        self.drag(position, cx);
    }

    fn drag(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let subject = self.subject(cx);
        match self.held.clone() {
            Some(Held::Colour { index, from, off }) => {
                let at = off_wheel(self.wheel.get().center(), position);
                let to = Hue { x: at.x + off.x, y: at.y + off.y }.held();
                self.pointer = Some(at);
                self.place(mix::moved(&from, index, to), subject.wears, cx);
            }
            Some(Held::Dial { off }) => {
                let angle = (dial_angle(self.dial.get().center(), position) - off).rem_euclid(360.0).round();
                self.put_on(WorkspaceTheme { angle, ..subject.wears }, cx);
            }
            None => {}
        }
    }

    fn release(&mut self, cx: &mut Context<Self>) {
        let subject = self.subject(cx);
        if let Some(Held::Colour { index, from, .. }) = self.held.take() {
            let stops = self.places(&subject.wears);
            if stops == from {
                // Only pressed: nothing to take back.
                self.undo.get_mut(&subject.id).and_then(Vec::pop);
            } else if let Some(at) = stops.get(index) {
                self.ripple(*at, 0.8);
            }
        }
        self.last = None;
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let keys = &event.keystroke;
        if keys.key == "z" && keys.modifiers.platform && !keys.modifiers.shift {
            self.undo(cx);
            return true;
        }
        false
    }

    /// An arrow key on colour `index`: round the wheel, or in and out.
    fn nudge(&mut self, index: usize, key: &str, cx: &mut Context<Self>) -> bool {
        let (turn, out) = match key {
            "right" => (4.0, 0.0),
            "left" => (-4.0, 0.0),
            "up" => (0.0, 0.04),
            "down" => (0.0, -0.04),
            "backspace" | "delete" => {
                self.remove(cx);
                return true;
            }
            _ => return false,
        };
        let subject = self.subject(cx);
        let stops = self.places(&subject.wears);
        let Some(from) = stops.get(index).copied() else { return false };
        self.keep(Edit::Colour, &subject);
        let to = Hue::at(from.degrees() + turn, (from.rich() + out).clamp(0.02, 1.0));
        self.place(mix::moved(&stops, index, to), subject.wears, cx);
        true
    }

    /// Everything on its way to what `wears` has, as far as it is `now`,
    /// and whether it goes on.
    fn step(&mut self, wears: WorkspaceTheme, reduce: bool, now: Instant) -> (Shown, bool) {
        let stops = self.places(&wears);
        let middle = |i: usize| stops.get(i).copied().or(stops.first().copied()).unwrap_or_default();
        let spring = if self.held.is_some() { motion::held() } else { motion::handle() };
        let mut moving = false;
        for (i, handle) in self.handles.iter_mut().enumerate() {
            let there = i < stops.len();
            // One that goes shrinks where it is.
            let to = if there { middle(i) } else { handle.place() };
            for (value, to) in [(&mut handle.x, to.x), (&mut handle.y, to.y)] {
                if reduce {
                    value.jump(to.into())
                } else {
                    value.aim_on(spring, to.into())
                }
                value.tick(now);
                moving |= value.moving();
            }
            let shown = if there { 1.0 } else { 0.0 };
            if reduce {
                handle.shown.jump(shown)
            } else {
                handle.shown.aim(shown)
            }
            handle.shown.tick(now);
            moving |= handle.shown.moving();
        }
        let around = self.angle.value();
        let angle = around + (wears.angle - around + 540.0).rem_euclid(360.0) - 180.0;
        let targets = [
            (&mut self.bloom, 1.0),
            (&mut self.strength, wears.intensity),
            (&mut self.grain, wears.noise),
            (&mut self.angle, angle),
        ];
        for (value, to) in targets {
            if reduce {
                value.jump(to)
            } else {
                value.aim(to)
            }
            value.tick(now);
            moving |= value.moving();
        }
        self.ripples.retain(|(_, at, _)| !reduce && now.saturating_duration_since(*at) < motion::RIPPLE);
        moving |= !self.ripples.is_empty();
        let ripples = self.ripples.iter().map(|(from, at, force)| Ripple {
            from: *from,
            way: now.saturating_duration_since(*at).as_secs_f32() / motion::RIPPLE.as_secs_f32(),
            force: *force,
        });
        let pair = |value: &SpringValue| (value.value() as f32, value.velocity() as f32);
        let shown = Shown {
            handles: std::array::from_fn(|i| (self.handles[i].place(), self.handles[i].shown.value() as f32)),
            bloom: self.bloom.value() as f32,
            strength: pair(&self.strength),
            grain: pair(&self.grain),
            angle: self.angle.value() as f32,
            ripples: ripples.collect(),
            wears,
            stops,
        };
        (shown, moving)
    }

    /// The panel opens on what is worn, with only the dots still to come.
    fn begin(&mut self, wears: &WorkspaceTheme) {
        let stops = self.places(wears);
        for (i, handle) in self.handles.iter_mut().enumerate() {
            let at = stops.get(i).or(stops.first()).copied().unwrap_or_default();
            handle.x.jump(at.x.into());
            handle.y.jump(at.y.into());
            handle.shown.jump(if i < stops.len() { 1.0 } else { 0.0 });
        }
        self.bloom.jump(0.0);
        self.strength.jump(wears.intensity);
        self.grain.jump(wears.noise);
        self.angle.jump(wears.angle);
        (self.held, self.pointer, self.last) = (None, None, None);
        self.ripples.clear();
    }
}

type Panel = Entity<ColourPanel>;

/// The window's palette button, on a new tab page in `ink`.
pub fn palette_button(model: &Entity<WindowModel>, ink: Rgba, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let id = ElementId::from("space-colours");
    let interaction = Interaction::of(&id, window, cx);
    let open = model.read(cx).state().popover == Some(PopoverName::Colours);
    let near = use_hover_fade((id.clone(), "near"), open || interaction.hovered(cx), theme.reduce_motion, window, cx) as f32;
    let press = interaction.scale(0.92, window, cx);
    let toggle = model.clone();
    let mark = icon_ink("paintpalette", ink, geometry::ICON, IconWeight::Regular, window, cx);
    let button = div()
        .id(id.clone())
        .role(gpui::Role::Button)
        .aria_label("Space colours")
        .aria_expanded(open)
        .cursor_pointer()
        .size(pt(token::BUTTON))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .opacity(0.7 + 0.3 * near)
        .bg(color(ink.with_alpha(0.13 * near)))
        .scale(press)
        .child(mark)
        .on_click(move |_, _, cx| {
            toggle.update(cx, |model, cx| match model.showing_popover() == Some(PopoverName::Colours) {
                true => model.close_popover(cx),
                false => model.show_colours(cx),
            })
        });
    let tip = (!open).then(|| TooltipSpec::new("Space colours"));
    let button = with_tooltip(interaction.wire(button, true), id, tip, window, cx);
    div().absolute().right(pt(token::BUTTON_INSET)).bottom(pt(token::BUTTON_INSET)).child(button).into_any_element()
}

/// The panel, over the page's lower right corner.
pub fn colour_panel(panel: &Panel, model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = panel_theme(&theme(cx));
    let (open, page, bounds) = {
        let model = model.read(cx);
        let state = model.state();
        let page = state.anchors.get(&AnchorName::Page).copied();
        let open = model.shown_popover() == Some(PopoverLayer::Shell(PopoverName::Colours));
        (open, page, (state.window_size.0 as f32, state.window_size.1 as f32))
    };
    // Where the palette button is, whether or not this page has one.
    let anchor = page.map(|page| {
        let (right, foot) = ((page.x + page.width) as f32, (page.y + page.height) as f32);
        let width = token::BUTTON + token::BUTTON_INSET;
        Frame::new(right - width, foot - token::LIFT, token::BUTTON, token::LIFT - token::BUTTON_INSET)
    });
    // It pours out of the button itself.
    let button = page.map(|page| {
        let side = token::BUTTON + token::BUTTON_INSET;
        let (right, foot) = ((page.x + page.width) as f32, (page.y + page.height) as f32);
        Frame::new(right - side, foot - side, token::BUTTON, token::BUTTON)
    });
    let exit = telling::panel::GONE;
    let held = use_held("colours-held", anchor.zip(button).filter(|_| open), exit, theme.reduce_motion, window, cx);
    let leaving = held.is_some_and(|held| held.leaving);
    let anchor = held.map_or(anchor, |held| Some(held.value.0));
    let close = model.clone();
    let mut popover = Popover::new("colours-panel", "Space colours", open, anchor, bounds, move |_, _, cx| {
        close.update(cx, |model, cx| model.close_popover(cx));
    })
    .toggled_by_anchor()
    .look(PopoverLook::Plain)
    .placement(Placement::AboveEnd)
    .corner_radius(token::RADIUS)
    .leaving(leaving)
    .width(token::WIDTH);
    let subject = panel.read(cx).subject(cx);
    let opening = panel.update(cx, |panel, _| {
        let opening = open && !panel.open;
        if opening {
            panel.begin(&subject.wears);
        }
        panel.open = open;
        opening
    });
    if opening {
        let focus = panel.read(cx).focus.clone();
        window.focus(&focus, cx);
    }
    if let Some(held) = held {
        let pour = use_pour("colours-pour", !held.leaving, theme.reduce_motion, window, cx);
        let content = content(panel, subject, pour.landing(), &theme, window, cx);
        popover = popover.child(torch_lit("colours-light", content, &theme, window, cx)).pours(pour, held.value.1);
    }
    popover.into_any_element()
}

fn content(panel: &Panel, subject: Subject, landing: &Landing, theme: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let (id, title) = (subject.id.clone(), subject.name.clone());
    let (shown, moving) = panel.update(cx, |panel, _| panel.step(subject.wears.clone(), theme.reduce_motion, Instant::now()));
    if moving {
        window.request_animation_frame();
    }
    let undoable = panel.read(cx).undo.get(&id).is_some_and(|undo| !undo.is_empty());
    let focus = panel.read(cx).focus.clone();
    let act = |change: fn(&mut ColourPanel, &mut Context<ColourPanel>)| {
        let panel = panel.clone();
        move |click: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            panel.update(cx, |panel, cx| {
                panel.model.read(cx).picked.set(Some(click.position()));
                change(panel, cx);
            });
        }
    };
    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::HAIR))
        .h(pt(token::HEADER))
        .child(
            text(title.map_or_else(|| "Colours".to_owned(), |name| format!("{name} colours")), TextVariant::Title, None, theme)
                .flex_1()
                .min_w_0()
                .truncate()
                .weight(Weight::Semibold),
        )
        .child(
            IconButton::new("colours-undo", "Undo", "arrow.uturn.backward")
                .tip(Some(TooltipSpec::new("Undo").keys(["⌘", "Z"])))
                .disabled(!undoable)
                .on_click(act(ColourPanel::undo)),
        )
        .child(
            IconButton::new("colours-shuffle", "Shuffle colours", "shuffle")
                .tip(Some(TooltipSpec::new("Shuffle")))
                .on_click(act(ColourPanel::shuffle)),
        );
    let keys = panel.clone();
    div()
        .id("colours")
        .role(gpui::Role::Dialog)
        .aria_label("Space colours")
        .track_focus(&focus)
        .on_key_down(move |event, _, cx| {
            if keys.update(cx, |panel, cx| panel.key(event, cx)) {
                cx.stop_propagation();
            }
        })
        .relative()
        .flex()
        .flex_col()
        .px(pt(token::SIDE))
        .pt(pt(token::HEAD))
        .pb(pt(token::FOOT))
        .child(landing.row(header))
        .child(landing.row(wheel(panel, &shown, theme, act(ColourPanel::remove), act(ColourPanel::add), window, cx)))
        .child(landing.row(birds(panel, &shown, theme, window, cx)))
        .child(landing.row(dots(panel, &shown, theme, window, cx)))
        .child(landing.row(tuning(panel, &shown, theme, window, cx)))
        .child(landing.row(looks(panel, cx)))
        .child(following(panel))
        .into_any_element()
}

/// Whatever is held follows the pointer, out of the panel too.
fn following(panel: &Panel) -> impl IntoElement {
    let panel = panel.clone();
    canvas(
        |_, _, _| {},
        move |_, (), window, cx| {
            if panel.read(cx).held.is_none() {
                return;
            }
            let moved = panel.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.dragging() {
                    moved.update(cx, |panel, cx| panel.drag(event.position, cx));
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    panel.update(cx, |panel, cx| panel.release(cx));
                }
            });
        },
    )
    .absolute()
    .size_full()
}

type Click = Box<dyn Fn(&gpui::ClickEvent, &mut Window, &mut App)>;

fn wheel(
    panel: &Panel,
    shown: &Shown,
    theme: &Theme,
    remove: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    add: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (held, pointer, bounds) = {
        let panel = panel.read(cx);
        let held = match panel.held {
            Some(Held::Colour { index, .. }) => Some(index),
            _ => None,
        };
        (held, panel.pointer, panel.wheel.clone())
    };
    let mut pulls: Vec<Pull> = Vec::new();
    for (index, (at, shown)) in shown.handles.iter().enumerate().filter(|(_, (_, shown))| *shown > 0.02) {
        let (force, wide) = if index == 0 { (*shown, 0.04) } else { (*shown * 0.75, 0.025) };
        pulls.push(Pull { at: *at, force, wide });
    }
    if let Some(at) = pointer.filter(|_| held.is_none()) {
        pulls.push(Pull { at, force: 0.6, wide: 0.035 });
    }
    let face = WheelFace { bloom: shown.bloom, pulls, ripples: shown.ripples.clone(), colours: shown.handles };
    // The first is drawn last, over the others.
    let handles: Vec<AnyElement> =
        [1, 2, 0].into_iter().filter_map(|index| handle(panel, shown, index, held == Some(index), window, cx)).collect();
    let (down, over, out) = (panel.clone(), panel.clone(), panel.clone());
    let corner = |id: &'static str, label: &'static str, symbol: &'static str, off: bool, click: Click| {
        let button = IconButton::new(id, label, symbol).tip(Some(TooltipSpec::new(label))).disabled(off).on_click(click);
        div().absolute().bottom_0().occlude().rounded_full().fill(Role::FillHover, theme).child(button)
    };
    div()
        .id("colours-wheel")
        .relative()
        .h(pt(token::wheel::HEIGHT))
        .w_full()
        .child(canvas(move |at, _, _| bounds.set(at), |_, _, _, _| {}).absolute().size_full())
        .child(wheel_face(face, theme.mode))
        .children(handles)
        .child(corner("colours-remove", "Remove a colour", "minus", shown.stops.len() < 2, Box::new(remove)).left_0())
        .child(corner("colours-add", "Add a colour", "plus", shown.stops.len() >= MOST_STOPS, Box::new(add)).right_0())
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            down.update(cx, |panel, cx| panel.press_wheel(event.position, window, cx));
        })
        .on_mouse_move(move |event: &MouseMoveEvent, _, cx| {
            over.update(cx, |panel, cx| {
                let at = off_wheel(panel.wheel.get().center(), event.position);
                let near = (at.rich() < token::wheel::REACH).then_some(at);
                if panel.pointer != near {
                    panel.pointer = near;
                    cx.notify();
                }
            });
        })
        .on_hover(move |inside, _, cx| {
            if !inside {
                out.update(cx, |panel, cx| {
                    panel.pointer = None;
                    cx.notify();
                });
            }
        })
        .into_any_element()
}

/// Colour `index` on the wheel, to take hold of or move with the arrows.
fn handle(panel: &Panel, shown: &Shown, index: usize, held: bool, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let (at, there) = shown.handles[index];
    let size = there.clamp(0.0, 1.3) * (shown.bloom * 1.4 - 0.3).clamp(0.0, 1.0);
    if size < 0.03 {
        return None;
    }
    let (wide, ring) =
        if index == 0 { (token::wheel::LEAD, token::wheel::LEAD_RING) } else { (token::wheel::HANDLE, token::wheel::RING) };
    let id = ElementId::Name(format!("colours-handle-{index}").into());
    let interaction = Interaction::of(&id, window, cx);
    let grown = use_spring((id.clone(), "held"), spring::nudge(), if held { 1.14 } else { 1.0 }, false, window, cx);
    let whole = wide + 2.0 * ring;
    let keys = panel.clone();
    let degrees = shown.stops.get(index).copied().unwrap_or(at).degrees().round();
    let middle = |along: f32, room: f32| pt(room / 2.0 + along * token::wheel::RADIUS - whole / 2.0);
    let room = token::WIDTH - 2.0 * (token::SIDE);
    Some(
        div()
            .id(id)
            .role(gpui::Role::Slider)
            .aria_label(NAMES[index])
            .aria_value(format!("{degrees}°"))
            .aria_numeric_value(f64::from(degrees))
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(359.0)
            .track_focus(&interaction.focus)
            .on_key_down(move |event, _, cx| {
                if keys.update(cx, |panel, cx| panel.nudge(index, &event.keystroke.key, cx)) {
                    cx.stop_propagation();
                }
            })
            .absolute()
            .left(middle(at.x, room))
            .top(middle(at.y, token::wheel::HEIGHT))
            .size(pt(whole))
            .rounded_full()
            .cursor_pointer()
            .scale(size * grown as f32)
            .border(pt(ring))
            .border_color(color(Rgba::WHITE))
            .bg(color(token::handle(at)))
            .shadow(shadow_of(token::HANDLE_SHADOW, Rgba::BLACK, false))
            .into_any_element(),
    )
}

/// The twelve blends, each as the tulip a new tab would have.
fn birds(panel: &Panel, shown: &Shown, theme: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let rows = PLUMAGES.chunks(token::BIRDS_ACROSS).map(|row| {
        let birds: Vec<AnyElement> = row.iter().map(|bird| bird_tile(panel, shown, bird, theme, window, cx)).collect();
        div().flex().flex_row().gap(pt(token::BIRD_GAP)).children(birds)
    });
    let rows: Vec<_> = rows.collect();
    div()
        .id("colours-blends")
        .role(gpui::Role::RadioGroup)
        .aria_label("Blends")
        .flex()
        .flex_col()
        .gap(pt(token::BIRD_GAP))
        .pt(pt(token::GAP))
        .children(rows)
        .into_any_element()
}

fn bird_tile(
    panel: &Panel,
    shown: &Shown,
    bird: &'static Plumage,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = ElementId::Name(format!("colours-bird-{}", bird.name).into());
    let interaction = Interaction::of(&id, window, cx);
    let over = interaction.hovered(cx);
    let chosen = mix::wears_plumage(&shown.wears, bird);
    let reduce = theme.reduce_motion;
    let open = use_spring((id.clone(), "petals"), spring::nudge(), if over { WELCOME } else { 1.0 }, reduce, window, cx);
    let near = use_hover_fade((id.clone(), "near"), over, reduce, window, cx) as f32;
    let on = use_eased((id.clone(), "on"), chosen, reduce, window, cx) as f32;
    let hues: Vec<Hue> = bird.hues().collect();
    let ramp = ramp(&hues);
    let petals = new_tab::tulip::petals(&ramp);
    let inks = std::array::from_fn(|i| new_tab::tulip::ink(theme.mode, i, petals[i]));
    let back = theme.colors.get(Role::FillTransparent).towards(theme.colors.get(Role::FillHover), near);
    let back = back.towards(theme.colors.get(Role::FillSelectedStrong), on);
    let wear = panel.clone();
    let tile = div()
        .id(id.clone())
        .role(gpui::Role::RadioButton)
        .aria_label(bird.name)
        .aria_selected(chosen)
        .cursor_pointer()
        .flex_1()
        .h(pt(token::BIRD))
        .rounded(pt(token::BIRD_RADIUS))
        .bg(color(back))
        .relative()
        .child(Catches { round: token::BIRD_RADIUS })
        .child(tulip(token::BIRD_MARK, open as f32, inks, new_tab::tulip::stem(theme.mode, ramp[0])))
        .on_click(move |click, _, cx| {
            wear.update(cx, |panel, cx| {
                let subject = panel.subject(cx);
                panel.model.read(cx).picked.set(Some(click.position()));
                panel.dress(mix::plumed(&subject.wears, bird), &subject, cx);
            });
        });
    with_tooltip(interaction.wire(tile, true), id, Some(TooltipSpec::new(bird.name)), window, cx).into_any_element()
}

/// The nine colours a Space can have on their own.
fn dots(panel: &Panel, shown: &Shown, theme: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let dots: Vec<AnyElement> = SPACE_COLOURS
        .iter()
        .map(|colour| {
            let id = ElementId::Name(format!("colours-single-{}", colour.name).into());
            let interaction = Interaction::of(&id, window, cx);
            let chosen = mix::wears_only(&shown.wears, colour.hex);
            let reduce = theme.reduce_motion;
            let near = use_hover_fade((id.clone(), "near"), interaction.hovered(cx), reduce, window, cx) as f32;
            let on = use_spring((id.clone(), "on"), spring::nudge(), if chosen { 1.0 } else { 0.0 }, reduce, window, cx) as f32;
            let press = interaction.scale(0.92, window, cx);
            let wear = panel.clone();
            let ring = pt(-token::DOT_RING);
            let dot = div()
                .id(id.clone())
                .role(gpui::Role::RadioButton)
                .aria_label(colour.name)
                .aria_selected(chosen)
                .cursor_pointer()
                .relative()
                .size(pt(token::DOT))
                .scale((1.0 + 0.12 * near) * press)
                .child(
                    div()
                        .absolute()
                        .top(ring)
                        .left(ring)
                        .right(ring)
                        .bottom(ring)
                        .rounded_full()
                        .scale(0.8 + 0.2 * on)
                        .border(pt(geometry::FOCUS_RING))
                        .border_color(color(theme.colors.get(Role::TextPrimary).with_alpha(0.85 * on.clamp(0.0, 1.0)))),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_full()
                        .bg(color(Rgba::parse_opaque_hex(colour.hex).unwrap_or(Rgba::BLACK))),
                )
                .on_click(move |click, _, cx| {
                    wear.update(cx, |panel, cx| {
                        let subject = panel.subject(cx);
                        panel.model.read(cx).picked.set(Some(click.position()));
                        let wears = WorkspaceTheme { stops: vec![colour.hex.to_owned()], ..subject.wears.clone() };
                        panel.dress(wears, &subject, cx);
                    });
                });
            with_tooltip(interaction.wire(dot, true), id, Some(TooltipSpec::new(colour.name)), window, cx).into_any_element()
        })
        .collect();
    div()
        .id("colours-singles")
        .role(gpui::Role::RadioGroup)
        .aria_label("Single colours")
        .flex()
        .flex_row()
        .justify_between()
        .pt(pt(token::GAP))
        .children(dots)
        .into_any_element()
}

fn percent(value: f64) -> String {
    format!("{}%", (value * 100.0).round())
}

/// How strong the colours are, their texture, and which way they run.
fn tuning(panel: &Panel, shown: &Shown, theme: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let mode = theme.mode;
    let places: Vec<Hue> = shown.stops.iter().enumerate().map(|(i, _)| shown.handles[i].0).collect();
    let ramp = ramp(&places);
    let look = |(value, speed): (f32, f32)| SliderLook { value, speed, ramp, mode };
    let change = |edit: Edit, set: fn(&mut WorkspaceTheme, f64)| {
        let panel = panel.clone();
        move |value: f64, _: &mut Window, cx: &mut App| {
            panel.update(cx, |panel, cx| panel.edit(edit, |wears| set(wears, value), cx));
        }
    };
    let wears = &shown.wears;
    let texture = wears.texture.clone();
    let weave = format!("{}{}", texture[..1].to_uppercase(), &texture[1..]);
    let row = || div().flex().flex_row().items_center().justify_between().h(pt(token::SLIDER_HEIGHT));
    let (feather, sand) = (look(shown.strength), look(shown.grain));
    let (width, height) = (token::SLIDER, token::SLIDER_HEIGHT);
    let strength =
        row().child(text("Strength", TextVariant::Label, Some(Role::TextSecondary), theme).w(pt(token::NAME)).flex_none()).child(
            Slider::new("colours-strength", "Strength", wears.intensity, percent(wears.intensity))
                .face(width, height, move |bounds, _, window| paint_feather(feather, bounds, window))
                .on_change(change(Edit::Strength, |wears, value| wears.intensity = value)),
        );
    let id = ElementId::from("colours-texture");
    let interaction = Interaction::of(&id, window, cx);
    let near = use_hover_fade((id.clone(), "near"), interaction.hovered(cx), theme.reduce_motion, window, cx) as f32;
    let next = panel.clone();
    let name = div()
        .id(id.clone())
        .role(gpui::Role::Button)
        .aria_label(format!("Texture: {weave}"))
        .cursor_pointer()
        .h(pt(token::NAME_HEIGHT))
        .flex()
        .items_center()
        .rounded(pt(radius::CONTROL))
        .child(
            text(weave.clone(), TextVariant::Label, None, theme)
                .text_color(color(theme.colors.get(Role::TextSecondary).towards(theme.colors.get(Role::TextPrimary), near))),
        )
        .on_click(move |_, _, cx| {
            next.update(cx, |panel, cx| {
                panel.edit(
                    Edit::Whole,
                    |wears| {
                        let at = TEXTURES.iter().position(|texture| *texture == wears.texture).unwrap_or(0);
                        wears.texture = TEXTURES[(at + 1) % TEXTURES.len()].to_owned();
                        // Too faint to tell which it is.
                        if wears.noise < 0.3 {
                            wears.noise = 0.5;
                        }
                    },
                    cx,
                );
            });
        });
    let name = with_tooltip(interaction.wire(name, true), id, Some(TooltipSpec::new("Change the texture")), window, cx);
    let grain = row().child(div().w(pt(token::NAME)).flex_none().child(name)).child(
        Slider::new("colours-grain", weave, wears.noise, percent(wears.noise))
            .face(width, height, move |bounds, _, window| paint_sand(sand, bounds, window))
            .on_change(change(Edit::Grain, |wears, value| wears.noise = value)),
    );
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::LG))
        .pt(pt(token::GAP))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(pt(token::BIRD_GAP)).child(strength).child(grain))
        .child(dial(panel, shown, &places, theme, window, cx))
        .into_any_element()
}

fn dial(panel: &Panel, shown: &Shown, places: &[Hue], theme: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let id = ElementId::from("colours-direction");
    let interaction = Interaction::of(&id, window, cx);
    let bounds = panel.read(cx).dial.clone();
    let face = Blend::face(places, f64::from(shown.angle), theme.mode);
    let inset = pt((token::DIAL - token::DIAL_FACE) / 2.0);
    let round = gpui::Corners::all(pt(token::DIAL_FACE / 2.0));
    let (down, keys) = (panel.clone(), panel.clone());
    let degrees = shown.wears.angle.round();
    let dial = div()
        .id(id.clone())
        .role(gpui::Role::Slider)
        .aria_label("Direction")
        .aria_value(format!("{degrees}°"))
        .aria_numeric_value(degrees)
        .aria_min_numeric_value(0.0)
        .aria_max_numeric_value(360.0)
        .track_focus(&interaction.focus)
        .cursor_pointer()
        .relative()
        .flex_none()
        .size(pt(token::DIAL))
        .rounded_full()
        .fill(Role::FillHover, theme)
        .child(canvas(move |at, _, _| bounds.set(at), |_, _, _, _| {}).absolute().size_full())
        .child(div().absolute().top(inset).left(inset).size(pt(token::DIAL_FACE)).child(blend_picture(&face.into(), round, cx)))
        .child(needle(shown.angle))
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            cx.stop_propagation();
            down.update(cx, |panel, cx| panel.press_dial(event.position, window, cx));
        })
        .on_key_down(move |event: &KeyDownEvent, _, cx| {
            let by = match event.keystroke.key.as_str() {
                "right" | "up" => 6.0,
                "left" | "down" => -6.0,
                _ => return,
            };
            cx.stop_propagation();
            keys.update(cx, |panel, cx| {
                panel.edit(Edit::Turn, |wears| wears.angle = (wears.angle + by).rem_euclid(360.0), cx);
            });
        });
    with_tooltip(dial, id, Some(TooltipSpec::new("Direction")), window, cx).into_any_element()
}

/// Light or dark, and where the tabs are.
fn looks(panel: &Panel, cx: &mut App) -> AnyElement {
    let model = panel.read(cx).model.clone();
    let (mode, layout) = {
        let snapshot = model.read(cx).snapshot();
        let layout = snapshot.and_then(|s| s.modal.tab_layout).unwrap_or(TabLayout::Sidebar);
        (snapshot.map_or(AppearanceMode::System, |s| s.appearance.mode), layout)
    };
    let (look, tabs) = (model.clone(), model);
    let modes = [(AppearanceMode::Light, "Light"), (AppearanceMode::Dark, "Dark"), (AppearanceMode::System, "Auto")];
    let modes = modes.map(|(mode, name)| Segment::new(mode, name)).into();
    let places = vec![Segment::new(TabLayout::Sidebar, "Sidebar"), Segment::new(TabLayout::Top, "Top")];
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(pt(space::SM))
        .pt(pt(token::GAP))
        .child(
            Segmented::new("colours-appearance", "Appearance", mode, modes)
                .on_change(move |mode, _, cx| set_look(&look, cx, |look| look.mode = mode)),
        )
        .child(Segmented::new("colours-tabs", "Tabs", layout, places).on_change(move |layout, _, cx| {
            let side = if layout == TabLayout::Sidebar { "on" } else { "off" };
            tabs.update(cx, |model, cx| {
                model.command(format!("vertical-tabs {side}"), cx);
            });
        }))
        .into_any_element()
}

impl WindowModel {
    /// Opens the panel. A new tab does by itself, until it has been seen.
    pub(crate) fn show_colours(&mut self, cx: &mut Context<Self>) {
        if !crate::prefs::get(cx).colours_met {
            crate::prefs::set(cx, SimpleKey::colours_met, |prefs| prefs.colours_met = true);
        }
        self.update_state(cx, |state| state.popover = Some(PopoverName::Colours));
    }

    /// A new tab shows the panel by itself, once ever, unless something
    /// else is open.
    pub(crate) fn meet_colours(&mut self, cx: &mut Context<Self>) {
        if self.state().popover.is_none() && self.state().panel.is_none() {
            return self.show_colours(cx);
        }
        crate::prefs::set(cx, SimpleKey::colours_met, |prefs| prefs.colours_met = true);
    }
}

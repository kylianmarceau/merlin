//! Settings › Appearance › Space colour: a little window wearing the colour
//! of the space showing, the nine colours under it, and the mixer behind
//! Customise (its stops, wheel, sliders, texture and direction). In a
//! window without spaces it is the window's own colour.

use std::rc::Rc;

use gpui::{AnyElement, App, ElementId, MouseButton, Pixels, Point, SharedString, Window, div, prelude::*};
use merlin_state::space_colour::{SPACE_COLOURS, SpaceColour, along, closest, worn};
use merlin_state::workspace_theme::{MOST_STOPS, TEXTURES, WorkspaceTheme, to_hex, to_hsl};
use merlin_theme::color::Rgba;
use merlin_theme::motion::spring;
use merlin_theme::tokens::{TRAFFIC_LIGHT_COLORS, geometry, radius, settings_geometry, space};
use merlin_theme::{Role, Theme};
use merlin_ui::artwork::{picture, picture_element};
use merlin_ui::button::{Button, ButtonSize, ButtonVariant, IconButton, IconButtonSize};
use merlin_ui::controls::PopUp;
use merlin_ui::fold::fold;
use merlin_ui::motion::{use_hover_fade, use_spring};
use merlin_ui::overlay::FormRow;
use merlin_ui::press::Interaction;
use merlin_ui::slider::Slider;
use merlin_ui::style::{TextVariant, color, pt, text, theme};

use crate::settings::{Pane, row_id};
use crate::settings_panes::set_look;
use crate::shell_tint::colour_sample;

/// Puts a space colour on, picked at a place in the window.
type Choose = Rc<dyn Fn(&'static SpaceColour, Point<Pixels>, &mut App)>;

const HUE_WHEEL: &[u8] = include_bytes!("../../../assets/settings/hue-wheel.png");

/// How large the chosen swatch is, and the others beside it.
const CHOSEN: f64 = 1.1;
const RESTING: f64 = 0.87;

/// Gives the space a colour.
type Apply = Rc<dyn Fn(WorkspaceTheme, &mut App)>;

/// The section.
pub fn group(pane: &Pane, card_width: f32, top: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let prefs = crate::prefs::get(cx);
    let theme = theme(cx).settings();
    let accent = pane.model.read(cx).snapshot().map_or(theme.accent, |s| s.appearance.accent);
    let active = pane.model.read(cx).state().active_space.clone();
    let active = active.and_then(|id| prefs.spaces.iter().find(|s| s.id == id)).cloned();
    let current = active.as_ref().and_then(|s| s.theme.clone()).or_else(|| prefs.workspace_theme.clone());
    let (colour, edited) = worn(current.as_ref(), accent);
    let model = pane.model.clone();
    let apply: Apply = Rc::new(move |value, cx| model.update(cx, |model, cx| model.wear(value, cx)));
    // Private windows, pop-ups and the start of a new space take Merlin's
    // accent. With one space it goes along; with more it is nobody's to change.
    let alone = prefs.spaces.len() <= 1;
    let (model, give) = (pane.model.clone(), apply.clone());
    let choose: Choose = Rc::new(move |colour, at, cx| {
        model.read(cx).picked.set(Some(at));
        give(colour.theme(), cx);
        if alone {
            set_look(&model, cx, |look| look.accent = colour.accent);
        }
    });

    let open = pane.data.read(cx).mixing;
    let data = pane.data.clone();
    let customise = Button::new("settings-colour-customise", "Customise…").size(ButtonSize::Small).selected(open).on_click(
        move |_, _, cx| {
            data.update(cx, |data, cx| {
                data.mixing = !data.mixing;
                cx.notify();
            })
        },
    );
    let reset = choose.clone();
    let label = if edited { format!("{}, edited", colour.name) } else { colour.name.to_owned() };
    let mixer = fold("settings-colour-mixer", open, theme.reduce_motion, window, cx, |window, cx| {
        mixer(&current.clone().unwrap_or_else(|| colour.theme()), apply.clone(), window, cx)
    });
    let whose = active.as_ref().map_or_else(
        || "Colours this window’s sidebar, top bar and highlights.".to_owned(),
        |space| match alone {
            true => "Colours the sidebar, the top bar, new tabs and highlights.".to_owned(),
            false => {
                format!("Colours the sidebar, the top bar, new tabs and highlights in {}. Each Space has its own.", space.name)
            }
        },
    );
    let body = div()
        .flex()
        .flex_col()
        .w_full()
        .pb(pt(space::XS))
        .child(sample(current.as_ref(), top, &theme, window, cx))
        .child(swatches(colour, card_width, choose.clone(), window, cx))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(pt(space::SM))
                .min_h(pt(geometry::CONTROL))
                .child(text(label, TextVariant::Label, Some(Role::TextPrimary), &theme))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(pt(space::XS))
                        .when(edited, |row| {
                            row.child(
                                Button::new("settings-colour-reset", "Reset")
                                    .size(ButtonSize::Small)
                                    .variant(ButtonVariant::Ghost)
                                    .on_click(move |click, _, cx| reset(colour, click.position(), cx)),
                            )
                        })
                        .child(customise),
                ),
        )
        .children(mixer);
    let row = FormRow::new(row_id("Space colour"), "Space colour")
        .lit(pane.lit("Space colour"))
        .stacked(true)
        .detail(whose)
        .control(body)
        .into_any_element();
    pane.group("window-colour", Some("Colour"), None, vec![row], window, cx)
}

/// A little window in the colour, its tabs where this window has them.
fn sample(wears: Option<&WorkspaceTheme>, top: bool, theme: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let ink = theme.colors.tab_text;
    let bar = |width: f32, alpha: f32| {
        div().h(pt(space::XS)).w(pt(width)).flex_none().rounded(pt(radius::PILL)).bg(color(ink.with_alpha(alpha)))
    };
    let tab = |width: f32, lit: bool| {
        div()
            .h(pt(space::LG))
            .rounded(pt(space::XS))
            .px(pt(space::XS))
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(space::XS))
            .when(lit, |tab| tab.bg(color(theme.colors.get(Role::TabActive))))
            .child(div().size(pt(space::XS + space::HAIR)).flex_none().rounded(pt(space::HAIR)).bg(color(ink.with_alpha(0.5))))
            .child(bar(width, if lit { 0.65 } else { 0.35 }))
    };
    let lights = div().flex().flex_row().flex_none().gap(pt(space::XS)).children(
        TRAFFIC_LIGHT_COLORS.map(|dot| div().size(pt(space::XS + space::HAIR)).rounded(pt(radius::PILL)).bg(color(dot))),
    );
    let page = div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .rounded(pt(space::SM))
        .bg(color(theme.colors.get(Role::ContentBackground)))
        .shadow_sm()
        .p(pt(space::MD))
        .flex()
        .flex_col()
        .gap(pt(space::SM))
        .children([(72.0, 0.28), (150.0, 0.12), (128.0, 0.12)].map(|(width, alpha)| bar(width, alpha)));
    let tabs = [(46.0, true), (58.0, false), (38.0, false)];
    let front = if top {
        div()
            .size_full()
            .p(pt(space::SM))
            .flex()
            .flex_col()
            .gap(pt(space::SM))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(pt(space::SM))
                    .child(lights)
                    .children(tabs.map(|(width, lit)| tab(width, lit))),
            )
            .child(page)
    } else {
        div()
            .size_full()
            .p(pt(space::SM))
            .flex()
            .flex_row()
            .gap(pt(space::SM))
            .child(
                div()
                    .w(pt(settings_geometry::SAMPLE_SIDEBAR))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(pt(space::XS))
                    .child(lights.pb(pt(space::XS)))
                    .children(tabs.map(|(width, lit)| tab(width, lit))),
            )
            .child(page)
    };
    div()
        .id("settings-colour-sample")
        .relative()
        .w_full()
        .h(pt(settings_geometry::SAMPLE))
        .rounded(pt(radius::CARD))
        .overflow_hidden()
        .child(colour_sample("settings-colour-sample-fade", wears, radius::CARD, window, cx))
        .child(front)
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(pt(radius::CARD))
                .border(pt(geometry::HAIRLINE))
                .border_color(color(theme.colors.get(Role::BorderDefault))),
        )
        .into_any_element()
}

/// The nine, with an arrow either side to go along them.
fn swatches(chosen: &'static SpaceColour, card_width: f32, choose: Choose, window: &mut Window, cx: &mut App) -> AnyElement {
    let arrow = |id: &'static str, label: &'static str, symbol: &'static str, by: isize| {
        let choose = choose.clone();
        IconButton::new(id, label, symbol)
            .size(IconButtonSize::Compact)
            .on_click(move |click, _, cx| choose(along(chosen, by), click.position(), cx))
    };
    let (back, next) = (
        arrow("settings-colour-previous", "Previous colour", "chevron.left", -1),
        arrow("settings-colour-next", "Next colour", "chevron.right", 1),
    );
    // As much room between them as there is, up to a hand's spread.
    let room = card_width - 2.0 * geometry::CONTROL_COMPACT - SPACE_COLOURS.len() as f32 * geometry::SWATCH;
    let gap = (room / (SPACE_COLOURS.len() + 1) as f32).clamp(0.0, space::MD);
    let dots: Vec<AnyElement> = SPACE_COLOURS
        .iter()
        .map(|colour| {
            let choose = choose.clone();
            swatch(colour, colour == chosen, move |at, cx| choose(colour, at, cx), window, cx)
        })
        .collect();
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(pt(gap))
        .py(pt(space::MD))
        .child(back)
        .child(
            div()
                .id("settings-space-colour")
                .role(gpui::Role::RadioGroup)
                .aria_label("Space colour")
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(gap))
                .children(dots),
        )
        .child(next)
        .into_any_element()
}

/// A colour to choose. The one worn is larger, in a ring of its own colour.
fn swatch(
    colour: &'static SpaceColour,
    chosen: bool,
    choose: impl Fn(Point<Pixels>, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx).settings();
    let id = ElementId::Name(format!("settings-swatch-{}", colour.name).into());
    let interaction = Interaction::of(&id, window, cx);
    let reduce = theme.reduce_motion;
    let size = use_spring((id.clone(), "size"), spring::nudge(), if chosen { CHOSEN } else { RESTING }, reduce, window, cx);
    let near = use_hover_fade((id.clone(), "near"), interaction.hovered(cx), reduce, window, cx);
    let press = interaction.scale(0.92, window, cx);
    let grown = ((size - RESTING) / (CHOSEN - RESTING)).clamp(0.0, 1.0);
    let fill = Rgba::parse_opaque_hex(colour.hex).unwrap_or(Rgba::hex(0));
    let scale = size + (1.0 - grown) * near * 0.09;
    let dot = div()
        .id(id)
        .role(gpui::Role::RadioButton)
        .aria_label(colour.name)
        .aria_selected(chosen)
        .cursor_pointer()
        .relative()
        .flex_none()
        .size(pt(geometry::SWATCH))
        .scale(scale as f32 * press)
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(pt(radius::PILL))
                .border(pt(geometry::FOCUS_RING))
                .border_color(color(fill.with_alpha(grown as f32))),
        )
        .child({
            let inset = pt(grown as f32 * (geometry::FOCUS_RING + space::HAIR));
            div().absolute().top(inset).left(inset).right(inset).bottom(inset).rounded(pt(radius::PILL)).bg(color(fill))
        })
        .on_click(move |click, _, cx| choose(click.position(), cx));
    interaction.wire(dot, true).into_any_element()
}

/// The mixer: one to three stops, the wheel and sliders for the one picked,
/// then how strongly it shows, its texture and its direction.
fn mixer(wears: &WorkspaceTheme, apply: Apply, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx).settings();
    let picked = window.use_keyed_state("settings-gradient-stop", cx, |_, _| 0usize);
    let stop = (*picked.read(cx)).min(wears.stops.len().saturating_sub(1));
    let (hue, saturation, lightness) = to_hsl(&wears.stops[stop]);
    let stops = wears.stops.iter().enumerate().map(|(index, hex)| {
        let picked = picked.clone();
        let on = index == stop;
        div()
            .id(ElementId::Name(format!("settings-gradient-stop-{index}").into()))
            .role(gpui::Role::Button)
            .aria_label(SharedString::from(format!("Colour stop {}", index + 1)))
            .aria_selected(on)
            .cursor_pointer()
            .size(pt(geometry::CONTROL))
            .rounded(pt(radius::PILL))
            .bg(color(Rgba::parse_opaque_hex(hex).unwrap_or(Rgba::hex(0))))
            .border(pt(if on { geometry::FOCUS_RING } else { geometry::HAIRLINE }))
            .border_color(color(theme.colors.get(if on { Role::FocusRing } else { Role::BorderSubtle })))
            .on_click(move |_, _, cx| {
                picked.update(cx, |picked, cx| {
                    *picked = index;
                    cx.notify();
                })
            })
    });
    let (add, more, last) = (apply.clone(), wears.clone(), picked.clone());
    let beside = wears.stops.last().map_or(SPACE_COLOURS[0].hex, |hex| along(closest(hex), 1).hex);
    let (remove, fewer, before) = (apply.clone(), wears.clone(), picked.clone());
    let row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(pt(space::SM))
        .children(stops)
        .child(
            Button::new("settings-gradient-add", "Add colour")
                .size(ButtonSize::Small)
                .disabled(wears.stops.len() >= MOST_STOPS)
                .on_click(move |_, _, cx| {
                    last.update(cx, |picked, _| *picked = more.stops.len());
                    add(more.with_added(beside.to_owned()), cx);
                }),
        )
        .when(wears.stops.len() > 1, |row| {
            row.child(
                Button::new("settings-gradient-remove", "Remove").size(ButtonSize::Small).variant(ButtonVariant::Ghost).on_click(
                    move |_, _, cx| {
                        before.update(cx, |picked, _| *picked = stop.saturating_sub(1));
                        remove(fewer.without(stop), cx);
                    },
                ),
            )
        });
    let edit = {
        let (apply, wears) = (apply.clone(), wears.clone());
        Rc::new(move |hue: f64, saturation: f64, lightness: f64, cx: &mut App| {
            apply(wears.with_stop(stop, to_hex(hue, saturation, lightness)), cx)
        })
    };
    let turned = edit.clone();
    let wheel = colour_wheel(&wears.stops[stop], move |h, s, cx| turned(h, s, lightness, cx), window, cx);
    let (e1, e2, e3) = (edit.clone(), edit.clone(), edit);
    let sliders = div()
        .flex_grow(1.0)
        .flex_basis(pt(geometry::SLIDER + settings_geometry::PREVIEW))
        .min_w(pt(geometry::SLIDER))
        .flex()
        .flex_col()
        .gap(pt(space::XS))
        .child(editor_slider(
            "Hue",
            hue / 360.0,
            format!("{}°", hue.round()),
            move |v, cx| e1(v * 360.0, if saturation > 0.0 { saturation } else { 0.55 }, lightness, cx),
            &theme,
        ))
        .child(editor_slider("Saturation", saturation, percent(saturation), move |v, cx| e2(hue, v, lightness, cx), &theme))
        .child(editor_slider("Lightness", lightness, percent(lightness), move |v, cx| e3(hue, saturation, v, cx), &theme));
    let field = |name: &'static str, value: f64, display: String, set: fn(&mut WorkspaceTheme, f64)| {
        let (apply, wears) = (apply.clone(), wears.clone());
        editor_slider(
            name,
            value,
            display,
            move |v, cx| {
                let mut next = wears.clone();
                set(&mut next, v);
                apply(next, cx);
            },
            &theme,
        )
    };
    let textures = TEXTURES.iter().map(|t| ((*t).into(), format!("{}{}", t[..1].to_uppercase(), &t[1..]).into())).collect();
    let (weave, plain) = (apply.clone(), wears.clone());
    let texture =
        PopUp::new("settings-gradient-texture", "Texture", wears.texture.clone(), textures).on_change(move |value, _, cx| {
            let mut next = plain.clone();
            next.texture = value.to_string();
            weave(next, cx);
        });
    div()
        .flex()
        .flex_col()
        .gap(pt(space::SM))
        .pt(pt(space::MD))
        .pb(pt(space::SM))
        .child(row)
        .child(
            div().flex().flex_row().flex_wrap().items_center().gap(pt(space::MD)).py(pt(space::SM)).child(wheel).child(sliders),
        )
        .child(field("Intensity", wears.intensity, percent(wears.intensity), |t, v| t.intensity = v))
        .child(field("Pass-through blur", wears.translucency, percent(wears.translucency), |t, v| t.translucency = v))
        .child(field("Texture strength", wears.noise, percent(wears.noise), |t, v| t.noise = v))
        .child(
            div()
                .min_h(pt(geometry::CONTROL))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(text("Texture", TextVariant::Label, None, &theme))
                .child(texture),
        )
        .when(wears.stops.len() > 1, |rows| {
            rows.child(field("Direction", wears.angle / 360.0, format!("{}°", wears.angle), |t, v| {
                t.angle = (v * 360.0).round()
            }))
        })
        .into_any_element()
}

fn percent(value: f64) -> String {
    format!("{}%", (value * 100.0).round())
}

/// A labelled slider in the gradient editor.
fn editor_slider(
    label: &'static str,
    value: f64,
    display: String,
    change: impl Fn(f64, &mut App) + 'static,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .min_h(pt(geometry::CONTROL))
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_x(pt(space::SM))
        .child(text(label, TextVariant::Label, None, theme))
        .child(
            Slider::new(ElementId::Name(format!("settings-gradient-{label}").into()), label, value, display)
                .on_change(move |v, _, cx| change(v, cx)),
        )
}

/// The hue and saturation wheel: pressing or dragging on it picks the
/// colour at the pointer, the hue by angle and the saturation by distance.
fn colour_wheel(hex: &str, pick: impl Fn(f64, f64, &mut App) + 'static, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx).settings();
    let size = settings_geometry::COLOUR_WHEEL;
    let half = size / 2.0;
    let (hue, saturation, _) = to_hsl(hex);
    let bounds = window.use_keyed_state("settings-wheel-bounds", cx, |_, _| gpui::Bounds::<gpui::Pixels>::default());
    let dragging = window.use_keyed_state("settings-wheel-drag", cx, |_, _| false);
    let pick = Rc::new(pick);
    let at = {
        let bounds = bounds.clone();
        let pick = pick.clone();
        move |position: gpui::Point<gpui::Pixels>, cx: &mut App| {
            let b = *bounds.read(cx);
            let radius = f32::from(b.size.width) / 2.0;
            if radius <= 0.0 {
                return;
            }
            let x = f64::from(f32::from(position.x - b.origin.x) - radius);
            let y = f64::from(f32::from(position.y - b.origin.y) - radius);
            pick((y.atan2(x).to_degrees() + 360.0) % 360.0, (x.hypot(y) / f64::from(radius)).min(1.0), cx);
        }
    };
    let (down, moved) = (at.clone(), at);
    let (start, drag, stop, stop_out) = (dragging.clone(), dragging.clone(), dragging.clone(), dragging);
    let record = bounds.clone();
    let wheel = picture("settings-hue-wheel", HUE_WHEEL, None, cx)
        .map(|image| picture_element(image).absolute().inset_0().size_full().into_any_element());
    let knob = (hue.to_radians(), saturation);
    let marker = div()
        .absolute()
        .left(pt(half + half * (knob.1 * knob.0.cos()) as f32 - space::SM))
        .top(pt(half + half * (knob.1 * knob.0.sin()) as f32 - space::SM))
        .size(pt(space::LG))
        .rounded(pt(radius::PILL))
        .bg(color(Rgba::parse_opaque_hex(hex).unwrap_or(Rgba::hex(0))))
        .border(pt(geometry::FOCUS_RING))
        .border_color(color(theme.colors.get(Role::FillThumb)));
    div()
        .id("settings-colour-wheel")
        .role(gpui::Role::Slider)
        .aria_label("Colour")
        .relative()
        .size(pt(size))
        .flex_none()
        .children(wheel)
        .child(marker)
        .child(gpui::canvas(move |b, _, cx| record.update(cx, |r, _| *r = b), |_, _, _, _| {}).absolute().inset_0())
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            start.update(cx, |d, _| *d = true);
            down(event.position, cx);
        })
        .on_mouse_move(move |event: &gpui::MouseMoveEvent, _, cx| {
            if *drag.read(cx) && event.pressed_button == Some(MouseButton::Left) {
                moved(event.position, cx);
            }
        })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| stop.update(cx, |d, _| *d = false))
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| stop_out.update(cx, |d, _| *d = false))
        .into_any_element()
}

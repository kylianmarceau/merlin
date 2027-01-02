//! Sidebar tabs select on mouse-down. The selected row has a translucent
//! face, a fine rim and an optional glow. Unselected rows wash on hover.
//!
//! A row's hit area is a little taller than what it draws: it reaches half
//! way into the gap on either side, so no press between two tabs is lost.
//! It also stays at rest while the row slides, folds or arrives
//! (`list_motion`), so a press always lands on the tab coming to rest there.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    AnyElement, App, ElementId, Entity, ExternalItems, IntoElement, MouseButton, ParentElement, PathBuilder, ScrollHandle,
    SharedString, Styled, Window, canvas, div, linear_color_stop, linear_gradient, point, prelude::*,
};
use merlin_protocol::vocabulary::GroupColor;
use merlin_protocol::{Tab, TabGroup};
use merlin_state::format::tab_title;
use merlin_state::link_drop::dropped_link;
use merlin_state::list_motion::{Away, RowSizes, away, hidden_past, rest, reveal};
use merlin_state::prefs::TabGlow;
use merlin_state::splits::tab_slices;
use merlin_state::store::CardSide;
use merlin_state::tab_groups::{group_open, group_title, open_tabs, tab_blocks};
use merlin_state::visible_rows::{Slot, visible_rows};
use merlin_theme::chrome::{GlassState, SidebarSelection, sidebar_selection, tab_wash};
use merlin_theme::motion::{GLYPH_FROM, PILL_FROM, PILL_LEAVE_REACH, PILL_LEAVE_TO, PILL_REACH, curve, duration, press_scale};
use merlin_theme::tokens::{geometry, opacity, radius, shadow, space};
use merlin_theme::{Rgba, Role};
use merlin_ui::button::{IconButton, IconButtonSize};
use merlin_ui::favicon::PEEK_MARK;
use merlin_ui::give::{stretchy, use_give};
use merlin_ui::icon::{IconSize, IconWeight, icon, turned_icon};
use merlin_ui::menu::context_menu;
use merlin_ui::motion::{use_eased, use_shown};
use merlin_ui::popover::Frame;
use merlin_ui::press::Interaction;
use merlin_ui::scroll_calm::ScrollCalm;
use merlin_ui::stir::{stirred_icon, use_stir};
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, color, pt, text, theme};
use merlin_ui::surface::{Elevation, Panel, control_plate, shadow_of};
use merlin_ui::tooltip::TooltipSpec;

use crate::hover_card::with_hover_card;
use crate::list_motion::{ListFacts, ListFrame, RowMotion};
use crate::model::WindowModel;
use crate::rail::Rail;
use crate::row_drag::{ROW_STEP, RowPlace};

/// The light appearance has a bright upper edge and a faint lower shadow.
/// Stroke a single path so the fill and shadow show through its centre.
fn selection_rim(top: Rgba, bottom: Rgba) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let stroke = pt(geometry::HAIRLINE / 2.0);
            let inset = stroke / 2.0;
            let (left, right) = (bounds.left() + inset, bounds.right() - inset);
            let (y, foot) = (bounds.top() + inset, bounds.bottom() - inset);
            let r = pt(radius::SIDEBAR_TAB) - inset;
            let arc = point(r, r);
            let mut rim = PathBuilder::stroke(stroke);
            rim.move_to(point(left + r, y));
            rim.line_to(point(right - r, y));
            rim.arc_to(arc, pt(0.0), false, true, point(right, y + r));
            rim.line_to(point(right, foot - r));
            rim.arc_to(arc, pt(0.0), false, true, point(right - r, foot));
            rim.line_to(point(left + r, foot));
            rim.arc_to(arc, pt(0.0), false, true, point(left, foot - r));
            rim.line_to(point(left, y + r));
            rim.arc_to(arc, pt(0.0), false, true, point(left + r, y));
            rim.close();
            if let Ok(path) = rim.build() {
                window.paint_path(
                    path,
                    linear_gradient(180.0, linear_color_stop(color(top), 0.0), linear_color_stop(color(bottom), 1.0)),
                );
            }
        },
    )
    .absolute()
    .inset_0()
}

/// Keep the tint outside the face so changing glow never changes text contrast.
pub fn selection_face(paint: SidebarSelection, glow: TabGlow) -> gpui::Div {
    let full = shadow::SIDEBAR_TAB_GLOW;
    if let Some(bottom) = paint.bottom_edge {
        let (strength, spread) = match glow {
            TabGlow::Full => (1.0, 1.0),
            TabGlow::Soft => (0.45, 0.6),
            TabGlow::Off => (0.0, 1.0),
        };
        let halo = shadow::Shadow { opacity: full.opacity * strength, radius: full.radius * spread, offset_y: 0.0 };
        return div()
            .absolute()
            .inset_0()
            .rounded(pt(radius::SIDEBAR_TAB))
            .bg(color(paint.fill))
            .shadow(shadow_of(halo, paint.glow, false))
            .shadow_outside_only()
            .map(|face| {
                if paint.edge == bottom {
                    face.border(pt(geometry::HAIRLINE / 2.0)).border_color(color(paint.edge))
                } else {
                    face.child(selection_rim(paint.edge, bottom))
                }
            });
    }
    let halo = match glow {
        TabGlow::Full => full,
        TabGlow::Soft => shadow::Shadow { radius: full.radius / 2.0, opacity: full.opacity * 0.75, ..full },
        TabGlow::Off => shadow::NONE,
    };
    let mut shadows = shadow_of(halo, paint.glow, false);
    let glint = shadow::Shadow { opacity: 1.0, offset_y: geometry::TAB_ROW_RIM, ..shadow::NONE };
    shadows.extend(shadow_of(glint, paint.glint, false).into_iter().map(|shadow| shadow.inset()));
    div()
        .absolute()
        .inset_0()
        .rounded(pt(radius::SIDEBAR_TAB))
        .bg(color(paint.fill))
        .border(pt(geometry::TAB_ROW_RIM))
        .border_color(color(paint.edge))
        .shadow(shadows)
        .shadow_outside_only()
}

/// Reveal a new keyboard selection, including a tab within a split or a
/// group. Once revealed, let the user scroll away from that tab freely.
pub fn reveal_selection(
    key: &'static str,
    id: &str,
    scroll: &ScrollHandle,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let seen = window.use_keyed_state(key, cx, |_, _| None);
    let (id, scroll) = (id.to_owned(), scroll.clone());
    canvas(
        move |bounds, window, cx| {
            let view = scroll.bounds();
            let current = Some((id, view.size.height));
            if seen.read(cx) == &current || view.size.height <= pt(0.0) {
                return;
            }
            seen.update(cx, |seen, _| *seen = current);
            let mut offset = scroll.offset();
            if bounds.top() < view.top() {
                offset.y += view.top() - bounds.top();
            } else if bounds.bottom() > view.bottom() {
                offset.y -= bounds.bottom() - view.bottom();
            } else {
                return;
            }
            scroll.set_offset(offset);
            window.request_animation_frame();
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset_0()
}

/// The ring on a tab reached with the keyboard.
pub fn focus_ring(interaction: &Interaction, window: &Window, cx: &App) -> Option<gpui::Div> {
    (window.last_input_was_keyboard() && interaction.focus.is_focused(window)).then(|| {
        div()
            .absolute()
            .inset_0()
            .radius(Radius::Row)
            .border(pt(geometry::FOCUS_RING))
            .border_color(color(theme(cx).colors.get(Role::FocusRing)))
    })
}

/// Tabs select on mouse-down. Supply the equivalent keyboard click for
/// Enter and Space, without activating the tab for a nested button press.
pub fn wire_tab(
    row: gpui::Stateful<gpui::Div>,
    interaction: &Interaction,
    model: &Entity<WindowModel>,
    tab_id: &str,
) -> gpui::Stateful<gpui::Div> {
    let (pick, id, focus) = (model.clone(), tab_id.to_owned(), interaction.focus.clone());
    interaction.wire(row, true).on_click(move |event, window, cx| {
        if matches!(event, gpui::ClickEvent::Keyboard(_)) && focus.is_focused(window) {
            pick.update(cx, |model, cx| {
                model.close_hover_card(cx);
                model.activate_tab(id.clone(), cx);
            });
        }
    })
}

/// How far a row's hit area reaches into the gaps above and below it.
type Reach = (f32, f32);

/// Half of the gap to the next row belongs to each.
const HALF_GAP: f32 = geometry::TAB_ROW_GAP / 2.0;

/// Stretches a hit area into the gaps beside it, which stay in the layout.
fn reaching(row: gpui::Stateful<gpui::Div>, (above, below): Reach) -> gpui::Stateful<gpui::Div> {
    row.mt(pt(-above)).mb(pt(-below)).pt(pt(above)).pb(pt(below))
}

/// How a row of the list draws: selected, dragged, or on its way.
struct RowLook {
    selection: Option<SidebarSelection>,
    /// The highlight is still on its way here, drawn under the rows.
    gliding: bool,
    place: RowPlace,
    motion: RowMotion,
    reach: Reach,
}

/// What the rows of the list share.
struct ListView<'a> {
    model: &'a Entity<WindowModel>,
    scroll: &'a ScrollHandle,
    calm: &'a Entity<ScrollCalm>,
    /// The part of the list that is drawn.
    band: (f32, f32),
    selection: Option<(&'a str, SidebarSelection)>,
    rail: Rail,
    places: std::collections::HashMap<String, RowPlace>,
    frame: ListFrame,
}

impl ListView<'_> {
    fn selection(&self, tab: &Tab) -> Option<SidebarSelection> {
        self.selection.filter(|(id, _)| *id == tab.id).map(|(_, paint)| paint)
    }

    /// `carried` is how far whatever holds the row already moves it.
    fn look(&self, tab: &Tab, carried: f32, reach: Reach) -> RowLook {
        let mut motion = self.frame.row(&tab.id);
        motion.shift -= carried;
        RowLook {
            selection: self.selection(tab),
            gliding: self.frame.highlight.is_some(),
            place: self.places.get(&tab.id).cloned().unwrap_or_default(),
            motion,
            reach,
        }
    }
}

/// A tab in the sidebar list.
fn tab_row(view: &ListView<'_>, tab: &Arc<Tab>, look: &RowLook, window: &mut Window, cx: &mut App) -> AnyElement {
    let model = view.model;
    let RowLook { selection, gliding, place, motion, reach } = look;
    let selection = *selection;
    let theme = theme(cx);
    let active = selection.is_some();
    let id = ElementId::from(SharedString::from(format!("tab-{}", tab.id)));
    let interaction = Interaction::of(&id, window, cx).calm(view.calm);
    let (hovered, pressed) = (interaction.hovered(cx), interaction.pressed(cx));
    // Lit and cleared at once: a fade leaves a trail behind a quick pointer.
    let lit = !active && (hovered || place.lifted);
    let title = tab_title(tab, "New Tab");
    let favicon = crate::actions::tab_icon(model, tab, cx);
    // The row and its title stay still under a press; only the icon dips.
    let dip = if place.lifted { 1.0 } else { interaction.scale(press_scale::FAVICON, window, cx) };
    // A link on its way to it brings its icon and its title.
    let (arrival, spot) = model.read(cx).arrival(&tab.id);
    let muted = tab.muted == Some(true);
    let rail = view.rail;
    let sound = rail.named() && ((tab.audible && !muted) || (muted && hovered));
    let cover = || div().absolute().inset_0().rounded(pt(radius::SIDEBAR_TAB));

    let (pick, tab_id) = (model.clone(), tab.id.clone());
    let main = div()
        .flex_1()
        .min_w_0()
        .self_stretch()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(geometry::TAB_ROW_TITLE_GAP))
        .pl(pt(rail.lead()))
        .child(
            div()
                .flex_none()
                .scale(dip)
                .opacity(arrival.icon)
                .child(favicon.busy(tab.loading && !active).badges(true).card(1.0 - rail.names))
                .children(spot),
        )
        .child(
            div()
                .relative()
                .left(pt(arrival.title_shift()))
                .opacity(rail.names * arrival.title)
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .type_style(TextVariant::Body)
                .tone(
                    if active {
                        Role::TabTextActive
                    } else if tab.discarded == Some(true) {
                        Role::TextTertiary
                    } else {
                        Role::TabText
                    },
                    &theme,
                )
                .child(merlin_ui::fade::fade_text(title.clone())),
        );
    let sounding = use_shown(
        (id.clone(), "sound"),
        sound.then_some(muted),
        (duration::BASE, duration::BASE),
        curve::GLIDE,
        theme.reduce_motion,
        window,
        cx,
    );
    let sound_button =
        sounding.map(|(muted, shown)| {
            let shown = shown as f32;
            let (press, tab_id) = (model.clone(), tab.id.clone());
            let (label, tip, symbol) =
                if muted { ("Unmute", "Unmute tab", "speaker.slash.fill") } else { ("Mute", "Mute tab", "speaker.wave.2.fill") };
            let button = IconButton::new(SharedString::from(format!("tab-sound-{}", tab.id)), format!("{label} {title}"), symbol)
                .size(IconButtonSize::Small)
                .tone(Role::IconSecondary)
                .tip(Some(TooltipSpec::new(tip)))
                .on_click(move |_, _, cx| {
                    press.update(cx, |model, cx| {
                        model.mute_tab(tab_id.clone(), !muted, cx);
                    })
                });
            // The title makes room for it as it grows.
            let shown = shown * rail.names;
            div().flex_none().w(pt(geometry::ICON_BUTTON * shown)).flex().justify_center().child(
                div().flex_none().opacity(shown).scale(GLYPH_FROM as f32 + (1.0 - GLYPH_FROM as f32) * shown).child(button),
            )
        });
    let peek = (tab.peek == Some(true)).then(|| {
        div()
            .flex_none()
            .w(pt(geometry::ICON_BUTTON * rail.names))
            .opacity(rail.names)
            .overflow_hidden()
            .flex()
            .justify_center()
            .child(icon(PEEK_MARK, Role::TextAccent, IconSize::Small, IconWeight::Medium, &theme, window, cx))
    });
    let close = div().flex_none().w(pt(geometry::CONTROL * rail.names)).opacity(rail.names).flex().items_center();
    let close = close.when((hovered || active) && rail.names > 0.5, |slot| {
        let (press, tab_id) = (model.clone(), tab.id.clone());
        // Under the pointer it is at rest already: the next tab's × can be
        // pressed while its row is still sliding into place.
        slot.when(hovered && !place.lifted, |slot| slot.relative().top(pt(-motion.shift))).child(
            IconButton::new(SharedString::from(format!("tab-close-{}", tab.id)), format!("Close {title}"), "xmark")
                .size(IconButtonSize::Small)
                .tip(Some(TooltipSpec::new("Close tab").keys(["⌘", "W"])))
                .on_click(move |_, _, cx| {
                    press.update(cx, |model, cx| {
                        model.close_hover_card(cx);
                        model.close_tab(tab_id.clone(), cx);
                    })
                }),
        )
    });
    let spoken = format!(
        "{title}{}{}{}{}{}",
        if tab.loading { ", loading" } else { "" },
        if tab.peek == Some(true) { ", Peek open" } else { "" },
        if muted {
            ", muted"
        } else if tab.audible {
            ", playing audio"
        } else {
            ""
        },
        if tab.engine == Some(merlin_protocol::TabEngine::Webkit) { ", in WebKit" } else { "" },
        if tab.discarded == Some(true) { ", asleep" } else { "" },
    );
    let face = div()
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .min_h(pt(geometry::TAB_ROW))
        .rounded(pt(radius::SIDEBAR_TAB))
        .when(lit, |row| row.child(cover().bg(color(tab_wash(&theme, false, false)))))
        .when(pressed && !active, |row| row.child(cover().bg(color(tab_wash(&theme, true, false)))))
        // Passing over other rows on its way down, only its own title reads.
        .when(place.landing, |row| {
            let clear = (place.offset.abs() / (ROW_STEP / 2.0)).min(1.0);
            row.child(cover().fill(Role::SurfacePopoverSolid, &theme).opacity(clear))
        })
        .when_some(selection.filter(|_| !gliding || place.lifted), |row, paint| {
            row.child(selection_face(paint, crate::prefs::get(cx).selected_tab_glow))
        })
        // Lifted while dragged: a card with a shadow over the rows, as in Ardia.
        .when(place.lifted && !active && !place.pinning, |row| {
            row.child(
                Panel::new()
                    .fill(Role::TabActive)
                    .radius(Radius::Row)
                    .elevation(Elevation::Menu)
                    .border(Some(Role::TabActiveBorder))
                    .absolute()
                    .inset_0(),
            )
        })
        // Resting on another row to group with it, the card turns solid, so only its own title reads.
        .when(place.lifted && place.dragged_contact, |row| {
            row.child(
                Panel::new()
                    .fill(Role::SurfacePopoverSolid)
                    .radius(Radius::Row)
                    .elevation(Elevation::Menu)
                    .border(Some(Role::TabActiveBorder))
                    .absolute()
                    .inset_0(),
            )
        })
        // Keep the drop target's ring inside the scrollable list.
        .when(place.target_contact, |row| {
            row.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(pt(radius::SIDEBAR_TAB))
                    .border(pt(geometry::TILE_RING))
                    .border_color(merlin_ui::style::color(theme.colors.get(Role::Accent))),
            )
        })
        .child(main)
        .children(peek)
        .children(sound_button)
        .child(close)
        .children(focus_ring(&interaction, window, cx))
        .top(pt(place.offset + motion.shift + arrival.dip))
        // Over the favourites the row fades: its tile stands in for it there.
        .opacity(if place.pinning { opacity::DIM } else { motion.shown });
    let row = reaching(div().id(id), *reach)
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(spoken))
        .aria_selected(active)
        .relative()
        .when(active, |row| {
            // Where the row rests, however it is drawn now.
            let at_rest = div().absolute().left_0().right_0().top(pt(reach.0)).bottom(pt(reach.1));
            row.child(at_rest.child(reveal_selection("sidebar-active-row", &tab.id, view.scroll, window, cx)))
        })
        .child(face);
    let (menu_model, menu_tab) = (model.clone(), tab.id.clone());
    // Buttons inside the row intercept their own presses. The rest of the
    // highlighted row, including the padding around them, selects the tab.
    let row = wire_tab(row, &interaction, model, &tab.id).on_mouse_down(MouseButton::Left, move |event, _, cx| {
        pick.update(cx, |model, cx| {
            model.close_hover_card(cx);
            model.press_row(tab_id.clone(), f32::from(event.position.x), f32::from(event.position.y));
            model.activate_tab(tab_id.clone(), cx);
            cx.notify();
        });
    });
    let row = context_menu(row, move |_, cx| {
        menu_model.update(cx, |model, cx| model.tab_menu(menu_tab.clone(), cx));
    });
    let row = with_hover_card(row.into_any_element(), model, &tab.id, CardSide::Right, 0.0, window, cx).into_any_element();
    // Drawn over the other rows while it follows the pointer.
    if place.lifted || place.landing { gpui::deferred(row).with_priority(1).into_any_element() } else { row }
}

/// A group's colour as a role.
pub fn group_role(color: GroupColor) -> Role {
    match color {
        GroupColor::Grey => Role::GroupGrey,
        GroupColor::Blue => Role::GroupBlue,
        GroupColor::Red => Role::GroupRed,
        GroupColor::Yellow => Role::GroupYellow,
        GroupColor::Green => Role::GroupGreen,
        GroupColor::Pink => Role::GroupPink,
        GroupColor::Purple => Role::GroupPurple,
        GroupColor::Cyan => Role::GroupCyan,
        GroupColor::Orange => Role::GroupOrange,
    }
}

/// The sizes the list's rows are laid out with here.
const SIZES: RowSizes = RowSizes {
    row: geometry::TAB_ROW,
    header: geometry::ROW,
    gap: geometry::TAB_ROW_GAP,
    split_gap: geometry::HAIRLINE,
    inset: Space::Sm.value(),
};

/// The open tabs in a list that scrolls, `padding` in from the sidebar's
/// edges, New Tab under them, and the empty space below for `under`.
#[allow(clippy::too_many_arguments, reason = "the column's facts, each read once")]
pub fn tab_column(
    column: gpui::Div,
    model: &Entity<WindowModel>,
    tint: Option<Rgba>,
    padding: f32,
    rail: Rail,
    under: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Div {
    let scroll = window.use_keyed_state("tab-list-scroll", cx, |_, _| ScrollHandle::new()).read(cx).clone();
    let calm = window.use_keyed_state("tab-list-calm", cx, |_, _| ScrollCalm::default());
    // How tall the column was last time: the list may take what New Tab leaves.
    let tall = window.use_keyed_state("tab-column-height", cx, |_, _| Rc::new(Cell::new(0.0_f32))).read(cx).clone();
    let whole = f32::from(window.viewport_size().height);
    let room = if tall.get() > 0.0 { tall.get() - geometry::TAB_ROW_GAP - geometry::TAB_ROW } else { whole };
    let reduce = theme(cx).reduce_motion;
    if let Some(offset) = model.update(cx, |model, _| model.list_motion.revealed(Instant::now(), reduce)) {
        scroll.set_offset(point(scroll.offset().x, pt(-offset)));
    }
    let (list, shown) = tab_list(model, tint, rail, &scroll, &calm, room, window, cx);
    let give = use_give("tab-list-give", &scroll, window, cx).height(shown.view);
    // Pulled down, a short list takes New Tab along.
    let tail = shown.tail.max(0.0) + give.by().max(0.0);
    let (wheel, settle, handle) = (model.clone(), calm.clone(), scroll.clone());
    let list = div()
        .id("tab-list")
        .px(pt(padding))
        .flex_shrink(1.0)
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&scroll)
        .on_scroll(move |event, window, cx| {
            let moved = event.delta.pixel_delta(window.line_height()).y != pt(0.0);
            if moved && handle.max_offset().y > pt(0.0) {
                settle.update(cx, |calm, cx| calm.scrolled(cx));
                wheel.update(cx, |model, _| model.list_motion.stop_reveal());
            }
        })
        .child(div().pb(pt(tail)).child(list));
    let measure = canvas(move |bounds, _, _| tall.set(f32::from(bounds.size.height)), |_, (), _, _| {});
    // A link held over the list: a line shows where it would open.
    let link = window.use_keyed_state("tab-list-link", cx, |_, _| false);
    let over = *link.read(cx) && cx.has_active_drag();
    let line = use_eased("tab-list-link-line", over, reduce, window, cx) as f32;
    let insert = (line > 0.0).then(|| {
        div()
            .absolute()
            .top(pt((geometry::TAB_ROW_GAP - geometry::INSERTION) / 2.0))
            .left(pt(padding + space::SM))
            .right(pt(padding + space::SM))
            .h(pt(geometry::INSERTION))
            .rounded(pt(geometry::INSERTION))
            .fill(Role::Accent, &theme(cx))
            .opacity(line)
    });
    let (held, dropped, opener) = (link.clone(), link, model.clone());
    column
        .on_drag_move::<ExternalItems>(move |event, _, cx| {
            let over = event.bounds.contains(&event.event.position) && link_in(event.drag(cx)).is_some();
            if *held.read(cx) != over {
                held.update(cx, |held, cx| {
                    *held = over;
                    cx.notify();
                });
            }
        })
        .on_drop::<ExternalItems>(move |items, _, cx| {
            dropped.update(cx, |held, _| *held = false);
            if let Some(url) = link_in(items) {
                opener.update(cx, |model, cx| model.open_dropped_link(url, cx));
            }
        })
        .child(measure.absolute().inset_0())
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_shrink(1.0)
                .min_h_0()
                .child(give.around(list))
                .children(edge_lines(&shown, padding, window, cx).into_iter().flatten())
                .children(way_back(model, &shown, &scroll, &calm, window, cx)),
        )
        // A tab opening pushes New Tab down as it comes in.
        .child(
            div()
                .relative()
                .top(pt(shown.tail.min(0.0)))
                .flex_none()
                .px(pt(padding))
                .pt(pt(geometry::TAB_ROW_GAP))
                .children(insert)
                .child(new_tab_row(model, rail, window, cx)),
        )
        // Double-clicking the empty space under the tabs opens a new one, as in Arc.
        .child(div().id("under-tabs").flex_1().on_click(under))
}

fn link_in(items: &ExternalItems) -> Option<&str> {
    dropped_link(items.urls(), items.text())
}

/// What the list shows of itself, for what is drawn over its edges.
struct Shown {
    tail: f32,
    height: f32,
    /// How much of it can be seen at once, and how far down it is scrolled.
    view: f32,
    offset: f32,
    /// The selected tab, and how far down it rests.
    active: Option<(Arc<Tab>, f32)>,
}

/// A line at an edge while tabs are hidden past it.
fn edge_lines(shown: &Shown, padding: f32, window: &mut Window, cx: &mut App) -> [Option<gpui::Div>; 2] {
    let theme = theme(cx);
    let (above, below) = hidden_past(shown.offset, shown.height, shown.view);
    let mut line = |id: &'static str, on: bool| {
        let there = use_eased(id, on, theme.reduce_motion, window, cx) as f32;
        (there > 0.0).then(|| {
            div()
                .absolute()
                .left(pt(padding))
                .right(pt(padding))
                .h(pt(geometry::HAIRLINE))
                .fill(Role::SidebarRule, &theme)
                .opacity(there)
        })
    };
    [line("tab-list-above", above).map(|line| line.top_0()), line("tab-list-below", below).map(|line| line.bottom_0())]
}

/// The selected tab's icon in a pill at the edge it was scrolled past;
/// pressing it scrolls back.
fn way_back(
    model: &Entity<WindowModel>,
    shown: &Shown,
    scroll: &ScrollHandle,
    calm: &Entity<ScrollCalm>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let theme = theme(cx);
    let gone = shown
        .active
        .as_ref()
        .and_then(|(tab, y)| Some((tab.clone(), *y, away(*y, geometry::TAB_ROW, shown.offset, shown.view)?)));
    let here = gone.is_some();
    let ((tab, y, side), there) =
        use_shown("tab-pill-shown", gone, (duration::BASE, duration::PILL_OUT), curve::GLIDE, theme.reduce_motion, window, cx)?;
    let there = there as f32;
    let (reach, from) = if here { (PILL_REACH, PILL_FROM) } else { (PILL_REACH * PILL_LEAVE_REACH, PILL_LEAVE_TO) };
    let (reach, from) = (reach as f32, from as f32);
    let id = ElementId::from("tab-pill");
    let interaction = Interaction::of(&id, window, cx);
    let hovered = interaction.hovered(cx);
    let dip = interaction.scale(press_scale::TILE, window, cx);
    let (symbol, past) = match side {
        Away::Above => ("chevron.up", -reach),
        Away::Below => ("chevron.down", reach),
    };
    let to = reveal(y, geometry::TAB_ROW, shown.offset, shown.view, shown.height, geometry::REVEAL_MARGIN);
    let (press, calm, scroll) = (model.clone(), calm.clone(), scroll.clone());
    let pill = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(format!("Show current tab, {}", tab_title(&tab, "New Tab")))
        .occlude()
        .relative()
        .w(pt(geometry::TAB_PILL_WIDTH))
        .h(pt(geometry::TAB_PILL))
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_t(Space::Sm)
        .child(if theme.glass.on {
            let state = if hovered { GlassState::Lit } else { GlassState::Rest };
            control_plate(geometry::TAB_PILL / 2.0, state, None, &theme)
        } else {
            Panel::new()
                .fill(Role::SurfacePopoverSolid)
                .radius(Radius::Pill)
                .elevation(Elevation::Menu)
                .border(Some(Role::SurfaceBorder))
                .absolute()
                .inset_0()
                .into_any_element()
        })
        .when(hovered && !theme.glass.on, |pill| {
            pill.child(div().absolute().inset_0().radius(Radius::Pill).fill(Role::FillHover, &theme))
        })
        .child(crate::actions::tab_icon(model, &tab, cx))
        .child(icon(symbol, Role::IconSecondary, IconSize::Chevron, IconWeight::Semibold, &theme, window, cx))
        .on_click(move |_, _, cx| {
            let offset = -f32::from(scroll.offset().y);
            press.update(cx, |model, cx| {
                model.list_motion.reveal(offset, to);
                cx.notify();
            });
            // The tabs pass under the pointer here too.
            calm.update(cx, |calm, cx| calm.scrolled(cx));
        });
    let pill = interaction.wire(pill, here);
    Some(
        div()
            .absolute()
            .left_0()
            .right_0()
            .map(|edge| match side {
                Away::Above => edge.top(pt(geometry::TAB_PILL_INSET + past * (1.0 - there))),
                Away::Below => edge.bottom(pt(geometry::TAB_PILL_INSET - past * (1.0 - there))),
            })
            .flex()
            .justify_center()
            .opacity(there)
            .child(div().flex_none().scale((from + (1.0 - from) * there) * dip).child(pill))
            .into_any_element(),
    )
}

/// The sidebar's open tabs, in their groups: runs by group, a split's tabs
/// on one pill. Only the rows in view, and a view's worth either side, are
/// drawn, with the active and dragged ones; the rest are spaces of their
/// height.
#[allow(clippy::too_many_arguments, reason = "the list's facts, each read once")]
fn tab_list(
    model: &Entity<WindowModel>,
    tint: Option<Rgba>,
    rail: Rail,
    scroll: &ScrollHandle,
    calm: &Entity<ScrollCalm>,
    room: f32,
    window: &mut Window,
    cx: &mut App,
) -> (AnyElement, Shown) {
    let offset = -f32::from(scroll.offset().y);
    let Some(snapshot) = model.read(cx).snapshot().cloned() else {
        return (div().into_any_element(), Shown { tail: 0.0, height: 0.0, view: 0.0, offset, active: None });
    };
    let active = snapshot.active_tab_id.as_deref();
    let open = open_tabs(&snapshot.tabs);
    let groups = snapshot.groups.as_deref().unwrap_or_default();
    let (rows, height) = rest(&open, groups, active, SIZES);
    let seen = f32::from(scroll.bounds().size.height);
    let band = merlin_state::visible_rows::band(offset, if seen > 0.0 { seen } else { room });
    let reduce = theme(cx).reduce_motion;
    let glide = crate::prefs::get(cx).selected_tab_glides;
    let frame = model.update(cx, |model, _| {
        let space = model.state().active_space.clone();
        let facts = ListFacts {
            space: space.as_deref(),
            active,
            rows: &rows,
            height,
            offset,
            room,
            band,
            held: model.rows_held(),
            glide,
            pace: model.tabs_pace(crate::list_motion::USUAL),
            reduce,
        };
        model.list_motion.step(&facts, Instant::now())
    });
    if frame.moving {
        window.request_animation_frame();
    }
    let (places, follow) = crate::row_drag::row_places(model, window, cx);
    let selection = active.map(|id| (id, sidebar_selection(&theme(cx), tint)));
    let view = ListView { model, scroll, calm, band, selection, rail, places, frame };
    let current =
        active.and_then(|id| Some((open.iter().find(|tab| tab.id == id)?, rows.iter().find(|row| !row.header && row.id == id)?)));
    let shown = Shown {
        tail: view.frame.tail,
        height,
        view: height.min(room),
        offset,
        active: current.map(|(tab, row)| (tab.clone(), row.y)),
    };
    let mut list = div().relative().flex().flex_col().gap(pt(geometry::TAB_ROW_GAP)).child(follow);
    // The highlight on its way to the tab picked, under every row it passes.
    if let (Some((y, inset)), Some((_, paint))) = (view.frame.highlight, selection)
        && !view.places.values().any(|place| place.lifted)
    {
        let glow = crate::prefs::get(cx).selected_tab_glow;
        list = list.child(stretchy(
            div()
                .absolute()
                .top(pt(y))
                .left(pt(rail.between(inset, 0.0)))
                .right_0()
                .h(pt(geometry::TAB_ROW))
                .child(selection_face(paint, glow)),
        ));
    }
    // No favourites: the first one's place is the band just above the list.
    if open.len() == snapshot.tabs.len() {
        let viewport = scroll.clone();
        list = list.child(crate::favourites::zone_probe(model, move |frame| Frame {
            // The drop target stays above the list even when the first row
            // has scrolled out of view.
            y: f32::from(viewport.bounds().top()) - geometry::FAVOURITE - crate::favourites::TILE_GAP,
            height: geometry::FAVOURITE,
            ..frame
        }));
    }
    let mut y = 0.0;
    for block in tab_blocks(&open, groups) {
        let Some(group) = block.group else {
            let (rows, end) = unit_rows(&view, block.tabs, y, 0.0, window, cx);
            y = end + geometry::TAB_ROW_GAP;
            list = list.children(rows.into_iter().map(stretchy));
            continue;
        };
        let holds_active = block.tabs.iter().any(|t| active == Some(t.id.as_str()));
        let inner = y + geometry::ROW + geometry::TAB_ROW_GAP;
        let unfolded = group_open(group, holds_active);
        let fold = view.frame.fold(&group.id).unwrap_or(if unfolded { 1.0 } else { 0.0 });
        let carried = view.frame.row(&group.id).shift;
        let (rows, end) =
            if unfolded || fold > 0.0 { unit_rows(&view, block.tabs, inner, carried, window, cx) } else { (Vec::new(), inner) };
        let body = GroupBody {
            rows,
            height: end - inner,
            fold,
            // The rail reaches the last tab while it is still on its way.
            tail: block.tabs.last().map_or(0.0, |tab| view.frame.row(&tab.id).shift - carried),
        };
        y = if unfolded { end } else { y + geometry::ROW } + geometry::TAB_ROW_GAP;
        list = list.child(stretchy(sidebar_group(&view, group, block.tabs.len(), unfolded, body, window, cx)));
    }
    (list.into_any_element(), shown)
}

/// The rows of `tabs` laid from `start`: drawn where they cross the band,
/// or when active or dragged, and spaces of their height elsewhere. What
/// holds them is itself moved by `carried`. Returns the rows and where the
/// last one ends.
fn unit_rows(
    view: &ListView<'_>,
    tabs: &[Arc<Tab>],
    start: f32,
    carried: f32,
    window: &mut Window,
    cx: &mut App,
) -> (Vec<AnyElement>, f32) {
    // A split view's rows sit a hairline apart on their pill.
    let units = tab_slices(tabs).map(|unit| {
        let count = unit.len();
        let height = count as f32 * geometry::TAB_ROW + (count - 1) as f32 * geometry::HAIRLINE;
        (unit, height)
    });
    let (slots, end) = visible_rows(units, geometry::TAB_ROW_GAP, start, view.band, |unit| {
        unit.iter().any(|tab| view.selection(tab).is_some() || view.places.contains_key(&tab.id))
    });
    let rows = slots
        .into_iter()
        .map(|slot| match slot {
            Slot::Space(height) => div().flex_shrink_0().h(pt(height)).into_any_element(),
            Slot::Row(unit) => {
                if let [tab] = unit {
                    return tab_row(view, tab, &view.look(tab, carried, (HALF_GAP, HALF_GAP)), window, cx);
                }
                // The pill moves as one, with its first tab.
                let first = view.frame.row(&unit[0].id).shift;
                let last = unit.len() - 1;
                let rows: Vec<AnyElement> = unit
                    .iter()
                    .enumerate()
                    .map(|(index, tab)| {
                        let half = geometry::HAIRLINE / 2.0;
                        let reach = (if index == 0 { HALF_GAP } else { half }, if index == last { HALF_GAP } else { half });
                        tab_row(view, tab, &view.look(tab, first, reach), window, cx)
                    })
                    .collect();
                split_pill(rows, first - carried, cx)
            }
        })
        .collect();
    (rows, end)
}

/// A split view's tabs, together on one soft pill, as across the top.
fn split_pill(rows: Vec<AnyElement>, shift: f32, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    div()
        .relative()
        .top(pt(shift))
        .flex()
        .flex_col()
        .gap(pt(geometry::HAIRLINE))
        .radius(Radius::Row)
        .fill(Role::SplitChip, &theme)
        .children(rows)
        .into_any_element()
}

/// A group's rows, and how much of them shows.
struct GroupBody {
    rows: Vec<AnyElement>,
    height: f32,
    /// How far open it is, 0 to 1.
    fold: f32,
    tail: f32,
}

/// A tab group: its header (colour, name, chevron; pressing it folds the
/// group), then its tabs beside a rail in the group's colour. The tabs fold
/// up under the header while the chevron turns.
fn sidebar_group(
    view: &ListView<'_>,
    group: &TabGroup,
    count: usize,
    open: bool,
    body: GroupBody,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let model = view.model;
    let theme = theme(cx);
    let id = ElementId::from(SharedString::from(format!("group-{}", group.id)));
    let interaction = Interaction::of(&id, window, cx).calm(view.calm);
    let hovered = interaction.hovered(cx);
    let (press, group_id) = (model.clone(), group.id.clone());
    let colour = group_role(group.color);
    // A chevron pointing right turns down as the tabs come out.
    const QUARTER: f32 = 0.25;
    let rail = view.rail;
    // Folded, its dot grows to hold how many tabs it has.
    let chip = div()
        .flex_none()
        .size(pt(rail.between(geometry::DOT, geometry::RAIL_CHIP)))
        .rounded(pt(rail.between(geometry::DOT / 2.0, radius::SM)))
        .fill(colour, &theme)
        .flex()
        .items_center()
        .justify_center()
        .when(rail.fold > 0.5, |chip| {
            let ink = Role::TextOnUnread;
            chip.child(
                text(count.to_string(), TextVariant::Caption, Some(ink), &theme)
                    .weight(Weight::Bold)
                    .opacity(rail.fold * 2.0 - 1.0),
            )
        });
    let face = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(geometry::TAB_ROW_TITLE_GAP))
        .min_h(pt(geometry::ROW))
        .pl(pt(rail.lead()))
        .pr(pt(rail.between(geometry::TAB_ROW_INSET, 0.0)))
        .radius(Radius::Row)
        .when(hovered, |header| header.fill(Role::TabHover, &theme))
        .child(sidebar_icon(chip))
        .child(
            text(
                group_title(group).to_owned(),
                TextVariant::Label,
                Some(if group.title.is_empty() { Role::TextTertiary } else { Role::TextSecondary }),
                &theme,
            )
            .weight(Weight::Semibold)
            .opacity(rail.names)
            .flex_1()
            .min_w_0()
            .truncate(),
        )
        .when(!open && rail.fold < 0.5, |header| {
            let count = text(count.to_string(), TextVariant::Caption, Some(Role::TextTertiary), &theme);
            header.child(count.opacity(1.0 - rail.fold * 2.0))
        })
        .when(rail.named(), |header| {
            let arrow = turned_icon(
                "chevron.right",
                Role::IconSecondary,
                IconSize::Chevron,
                IconWeight::Semibold,
                QUARTER * body.fold,
                &theme,
                window,
                cx,
            );
            let end = pt(rail.between(0.0, geometry::TAB_ROW_INSET));
            header.child(div().flex_none().mr(end).opacity(rail.names).child(arrow))
        });
    let header = reaching(div().id(id), (HALF_GAP, HALF_GAP))
        .role(gpui::Role::Button)
        .aria_label(format!("{} group", group_title(group)))
        .aria_expanded(open)
        .child(face)
        .on_click(move |_, _, cx| {
            press.update(cx, |model, cx| {
                model.toggle_group(group_id.clone(), cx);
            });
        });
    let (menu_model, menu_group) = (model.clone(), group.id.clone());
    let header = context_menu(interaction.wire(header, true), move |_, cx| {
        menu_model.update(cx, |model, cx| model.group_menu(menu_group.clone(), cx));
    });
    let GroupBody { rows, height, fold, tail } = body;
    let tabs = (open || fold > 0.0).then(|| {
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(pt(geometry::TAB_ROW_GAP))
            .pl(pt(rail.between(Space::Sm.value(), 0.0)))
            .child(
                div()
                    .absolute()
                    // Beside the icons, in what the list keeps clear at its edge.
                    .left(pt(rail.between(Space::Xs.value(), geometry::SIDEBAR_INSET - geometry::SIDEBAR_LIST_INSET)))
                    .top(pt(Space::Xs.value()))
                    .bottom(pt(Space::Xs.value() - tail))
                    .w(pt(geometry::GROUP_LINE))
                    .radius(Radius::Pill)
                    .fill(colour, &theme),
            )
            .children(rows)
    });
    // On its way it shows through a window that opens under the header. The
    // layout already has the room it will take, or none.
    let tabs = tabs.map(|tabs| {
        if open && fold >= 1.0 {
            return tabs;
        }
        let sill = if open { 0.0 } else { geometry::ROW + geometry::TAB_ROW_GAP };
        let window = div()
            .absolute()
            .top(pt(sill))
            .left_0()
            .right_0()
            .h(pt(height * fold))
            .overflow_hidden()
            .child(tabs.top(pt(-height * (1.0 - fold))));
        if open { div().relative().h(pt(height)).child(window) } else { window }
    });
    div()
        .relative()
        .top(pt(view.frame.row(&group.id).shift))
        .flex()
        .flex_col()
        .gap(pt(geometry::TAB_ROW_GAP))
        .child(header)
        .children(tabs)
        .into_any_element()
}

/// Align symbols and favicons down the sidebar's leading column.
pub fn sidebar_icon(icon: impl IntoElement) -> gpui::Div {
    div().size(pt(geometry::FAVICON)).flex_none().flex().items_center().justify_center().child(icon)
}

/// New Tab; while the new-tab pop-up is open it stands for the tab about
/// to open.
pub fn new_tab_row(model: &Entity<WindowModel>, rail: Rail, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let pending = model.read(cx).state().panel == Some(merlin_state::Panel::NewTab);
    let id = ElementId::from("new-tab");
    let interaction = Interaction::of(&id, window, cx);
    let (hovered, pressed) = (interaction.hovered(cx), interaction.pressed(cx));
    let tone = if pending { Role::AccentSoftText } else { Role::TextSecondary };
    let stir = use_stir(id.clone(), "plus", hovered, theme.reduce_motion, window, cx);
    let spun = crate::toolbar::plus_nudge(model, "new-tab", window, cx);
    let press = model.clone();
    let row = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label("New tab")
        .aria_selected(pending)
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(geometry::TAB_ROW_TITLE_GAP))
        .min_h(pt(geometry::TAB_ROW))
        .pl(pt(rail.lead() - geometry::HAIRLINE))
        .pr(pt(rail.names * Space::Sm.value()))
        .radius(Radius::Row)
        .border(pt(geometry::HAIRLINE))
        .border_color(merlin_ui::style::color(theme.colors.get(if pending { Role::FocusRing } else { Role::FillTransparent })))
        .when(hovered || pending, |row| row.child(div().absolute().inset_0().radius(Radius::Row).fill(Role::TabHover, &theme)))
        .when(pressed, |row| row.child(div().absolute().inset_0().radius(Radius::Row).fill(Role::TabPressed, &theme)))
        .child(sidebar_icon(stirred_icon(
            "plus",
            if pending { Role::AccentSoftText } else { Role::IconSecondary },
            IconSize::Small,
            IconWeight::Medium,
            stir.and(spun),
            &theme,
            window,
            cx,
        )))
        .when(rail.named(), |row| {
            let name = text(if pending { "New tab…" } else { "New Tab" }, TextVariant::Body, Some(tone), &theme);
            row.child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().opacity(rail.names).child(name))
                .child(text("⌘T", TextVariant::Caption, Some(Role::TextTertiary), &theme).opacity(rail.names))
        })
        .on_click(move |_, _, cx| press.update(cx, |model, cx| model.open_new_tab(cx)));
    interaction.wire(row, true).into_any_element()
}

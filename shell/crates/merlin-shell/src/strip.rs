//! Tabs across the top of the window (`tabs/TabStrip.tsx`), on the tinted
//! shell beside the traffic lights. The active tab grows out of the toolbar
//! like the tab of a folder, in the colour of the site. Pinned tabs are
//! icons in a soft dock; the others share the width. As in Dia, crowded
//! tabs shrink to a minimum (the active one to a wider one), narrow ones
//! drop their ×, and past that the tabs scroll. After a close the tabs keep
//! their widths, so the next × comes under the pointer, until it leaves the
//! strip. Empty space moves the window.
//!
//! Where everything goes is `merlin_state::strip_layout`'s.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, ElementId, Entity, IntoElement, MouseButton, ParentElement, PathBuilder, Pixels, ScrollHandle,
    SharedString, Styled, Window, canvas, div, linear_color_stop, linear_gradient, point, prelude::*,
};
use merlin_protocol::{Tab, TabGroup};
use merlin_state::format::tab_title;
use merlin_state::store::CardSide;
use merlin_state::strip_layout::{
    Chip, Slot, StripDrag, StripFrame, StripItem, StripLayout, StripMetrics, drag_slots, item_slot,
};
use merlin_state::tab_groups::group_title;
use merlin_theme::chrome::{GlassState, SiteChrome, glass_tab_edges, tab_wash};
use merlin_theme::motion::{presence, press_scale, spring};
use merlin_theme::tokens::{geometry, opacity, radius, space, telling};
use merlin_theme::{Rgba, Role, Theme};
use merlin_ui::button::{IconButton, IconButtonSize};
use merlin_ui::gesture::drag_region;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::menu::context_menu;
use merlin_ui::motion::{use_presence, use_spring};
use merlin_ui::press::Interaction;
use merlin_ui::strip_motion::{Closing, Glide, StripMotion};
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, color, pt, text, theme};
use merlin_ui::surface::{Elevation, Panel, control_plate};
use merlin_ui::tooltip::TooltipSpec;

use crate::chrome::PageColours;
use crate::favourites::PinLayout;
use crate::hover_card::with_hover_card;
use crate::model::WindowModel;
use crate::sidebar::group_role;

/// The tabs' pill sits this far down the strip; above and below it is the
/// strip's, which moves the window.
const ROW_TOP: f32 = (geometry::STRIP - geometry::STRIP_TAB_HEIGHT) / 2.0;
/// Room either side of a scrolled lane for the joined tab's ears.
const EAR: f32 = geometry::JOINED_EAR;
const LEFT: f32 = geometry::SIDEBAR_COLLAPSED_INSET + space::XS;
/// The pill at the end, before the window moves again.
const PILL_GAP: f32 = space::SM;
/// Its buttons, from its ends.
const PILL_INSET: f32 = space::HAIR;

/// The width a group's chip takes across the top (`chipWidth`).
pub fn chip_width(group: &TabGroup) -> f32 {
    if group.title.is_empty() {
        return geometry::GROUP_CHIP;
    }
    (geometry::GROUP_CHIP + space::SM + group.title.chars().count() as f32 * geometry::GROUP_CHIP_CHAR)
        .min(geometry::GROUP_CHIP_MAX)
}

pub static METRICS: StripMetrics = StripMetrics {
    tab: geometry::STRIP_TAB,
    floor: geometry::STRIP_TAB_FLOOR,
    active: geometry::STRIP_TAB_ACTIVE,
    icon: geometry::STRIP_TAB_ICON,
    gap: geometry::STRIP_GAP,
    pin_gap: geometry::STRIP_PIN_GAP,
    dock_gap: geometry::STRIP_DOCK_GAP,
    trailing: geometry::CONTROL + geometry::STRIP_GAP,
    chip_width,
};

/// What the strip remembers between frames: whether the pointer is on it,
/// and the cells a close is holding the widths for.
#[derive(Clone, Debug, Default)]
struct Memory {
    inside: bool,
    hold: usize,
    count: usize,
    cells: usize,
    selection: Option<(String, Slot, f32)>,
}

/// How far a lane `lane` wide can scroll over tabs that end at `end`.
fn scroll_room(lane: f32, end: f32) -> f32 {
    (end + EAR - lane).max(0.0)
}

/// Keep the selected cell and its curved edge inside the scrolled lane.
/// The extra ear on the left is outside the tab coordinates.
fn reveal_tab(scroll: f32, lane: f32, end: f32, slot: Slot) -> f32 {
    let spare = (lane - slot.width).max(0.0);
    let margin = EAR.min(spare);
    let first = (slot.x + slot.width + margin - lane).min(slot.x);
    scroll.clamp(first, slot.x).clamp(0.0, scroll_room(lane, end))
}

/// The tab's name for assistive technology and tests, as React gave it.
fn tab_label(tab: &Tab, title: &str) -> String {
    let muted = tab.muted == Some(true);
    format!(
        "{}{title}{}{}{}{}",
        if tab.pinned { "Pinned: " } else { "" },
        if tab.loading { ", loading" } else { "" },
        if tab.peek == Some(true) { ", Peek open" } else { "" },
        if muted {
            ", muted"
        } else if tab.audible {
            ", playing audio"
        } else {
            ""
        },
        if tab.engine.is_some() { ", in WebKit" } else { "" },
    )
}

/// How the active tab meets the toolbar.
#[derive(Clone, Copy, Debug)]
#[allow(clippy::large_enum_variant, reason = "a strip has one, handed on once a frame")]
pub enum Joined {
    /// It grows out of it, sunk this far into it as the page covers the
    /// strip, and shows the colours a new tab page has there.
    Sunk(f32, Option<PageColours>),
    /// Out of the window's edge over the page there is no toolbar to join:
    /// the active tab is a pill.
    Floating,
}

/// The Space and Downloads, icons on one small piece of glass over the end of
/// the toolbar, and before them what it has to say. A private window has no
/// Space.
fn end_pill(
    model: &Entity<WindowModel>,
    says: Option<AnyElement>,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let radius = geometry::CONTROL / 2.0;
    let space = crate::spaces::pill_space(model, window, cx);
    let hold = model.clone();
    div()
        .id("end-pill")
        .on_hover(move |over, _, cx| hold.update(cx, |model, cx| model.hold_corner(*over, cx)))
        .relative()
        .flex_none()
        .h(pt(geometry::CONTROL))
        .px(pt(PILL_INSET))
        .rounded(pt(radius))
        .flex()
        .flex_row()
        .items_center()
        .map(|pill| {
            if theme.glass.on {
                pill.child(control_plate(radius, GlassState::Rest, None, theme))
            } else {
                pill.fill(Role::FillShellControl, theme)
            }
        })
        .children(says)
        .children(space)
        .child(crate::footer::pill_downloads(model, window, cx))
        .into_any_element()
}

fn pill_width(spaces: bool) -> f32 {
    2.0 * PILL_INSET + geometry::PILL_BUTTON * if spaces { 2.0 } else { 1.0 }
}

/// The strip, `width` wide, across the top of the window. The page's card
/// ends `frame` from the window's edge.
pub fn tab_strip(
    model: &Entity<WindowModel>,
    chrome: &SiteChrome,
    (width, frame): (f32, f32),
    meets: Joined,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let (floating, sink, page) = match meets {
        Joined::Sunk(sink, page) => (false, sink, page),
        Joined::Floating => (true, 0.0, None),
    };
    let state = model.read(cx);
    let Some(snapshot) = state.snapshot().cloned() else { return div().into_any_element() };
    let active_id = &snapshot.active_tab_id;
    let private = snapshot.private;
    let has_spaces = state.state().active_space.is_some();
    let memory = window.use_keyed_state("strip-memory", cx, |_, _| Memory::default());
    let remembered = memory.read(cx).clone();
    // The space showing and Downloads end where the toolbar's field does.
    let right = frame + geometry::TOOLBAR_END;
    let pill = PILL_GAP + pill_width(crate::spaces::shows_space(model, cx));
    let room = width - LEFT - right - pill - if private { geometry::ICON_SMALL + space::SM } else { 0.0 };
    // What the pill says takes its room from the tabs as it widens.
    let says = crate::corner::corner(model, room >= telling::ASIDE_MOST + telling::ASIDE_LEAVES, window, cx);
    let room = (room - says.width).max(0.0);
    let previous = model.read(cx).strip_drags.frame.clone();
    let previous = previous.as_ref();
    let mut full = StripFrame::measure(previous, &snapshot, room, &METRICS, remembered.hold, None);
    // A tab closed under the pointer: the others keep their widths until it leaves the strip.
    let mut hold = remembered.hold;
    if full.layout.count < remembered.count && remembered.inside && remembered.cells > hold {
        hold = remembered.cells;
        full = StripFrame::measure(previous, &snapshot, room, &METRICS, hold, None);
    }
    memory.update(cx, |memory, _| {
        memory.hold = hold;
        memory.count = full.layout.count;
        memory.cells = full.layout.cells;
    });

    // A tab pulled out of the tabs leaves its place and the others close up;
    // a split's side stays in its split, faded, until it lands.
    let drag = model.read(cx).strip_drags.drag.clone();
    let lifted = drag.as_ref().and_then(|d| d.lifted(&full.layout));
    let frame = match lifted {
        Some(item) => StripFrame::measure(None, &snapshot, room, &METRICS, hold, Some(&item.key)),
        None => full.clone(),
    };
    let settled = &frame.layout;
    let (slots, place) = drag_slots(&full.layout, settled, drag.as_ref(), &METRICS);
    model.update(cx, |model, _| model.strip_drawn(frame.clone(), place));
    let plus_x = if settled.scrolls { settled.lane } else { settled.end } + METRICS.gap;
    let space = model.read(cx).state().active_space.clone();
    let motion = window.use_keyed_state("strip-motion", cx, |_, _| StripMotion::default());
    let still = theme.reduce_motion || drag.is_some();
    let now = Instant::now();
    let pace = (!still).then(|| model.read(cx).tabs_pace(merlin_ui::strip_motion::USUAL));
    let glide =
        motion.update(cx, |motion, _| motion.step(space.as_deref(), settled, plus_x, previous.map(AsRef::as_ref), pace, now));
    let layout = glide.as_ref().map_or(settled, |glide| &glide.layout);
    let slots = if glide.is_some() { std::borrow::Cow::Borrowed(&layout.slots) } else { slots };
    let plus_x = glide.as_ref().map_or(plus_x, |glide| glide.plus);
    let joined_item = layout.open.iter().find(|i| !floating && i.holds(active_id.as_deref()));
    let joined = joined_item.and_then(|i| item_slot(i, &slots));
    let drawn = Drawn {
        slots: &slots,
        drag: drag.as_ref(),
        lifted,
        joined_key: joined_item.map(|i| i.key.as_str()),
        floating,
        sink,
        page,
        shown: (f32::MIN, f32::MAX),
        settled,
        glide: glide.as_ref(),
    };
    let site = theme.with_roles(&chrome.roles);
    // Only the tabs in the lane, and a lane's worth either side, are drawn.
    let lane_scroll = window.use_keyed_state("strip-lane-scroll", cx, |_, _| ScrollHandle::new()).read(cx).clone();
    // Reveal once when the selection or its layout changes. Scrolling away
    // to browse other tabs must survive the next redraw.
    if drag.is_none() {
        let selection = active_id.as_ref().and_then(|id| {
            // Keep both sides of a split together whenever the lane fits them.
            let item = settled.open.iter().find(|i| i.holds(Some(id))).and_then(|i| item_slot(i, &settled.slots));
            let slot = item.filter(|slot| slot.width <= settled.lane).or_else(|| settled.slots.get(id).copied())?;
            Some((id.clone(), slot, settled.lane))
        });
        let was = -f32::from(lane_scroll.offset().x);
        let scroll = match &selection {
            _ if !settled.scrolls => 0.0,
            Some((_, slot, _)) if selection != remembered.selection => reveal_tab(was, settled.lane, settled.end, *slot),
            // Closing the last tabs leaves nothing to scroll that far for.
            _ => was.clamp(0.0, scroll_room(settled.lane, settled.end)),
        };
        // It glides along with a tab opening or closing. One picked is there at once.
        if glide.is_some() {
            motion.update(cx, |motion, _| motion.scrolled(was, scroll));
        }
        if scroll != was {
            lane_scroll.set_offset(point(pt(-scroll), pt(0.0)));
        }
        if selection != remembered.selection {
            memory.update(cx, |memory, _| memory.selection = selection);
        }
    }
    let shift = motion.update(cx, |motion, _| motion.shift(now));
    if motion.read(cx).moving() {
        window.request_animation_frame();
    }
    let shown = if settled.scrolls {
        merlin_state::visible_rows::band(-f32::from(lane_scroll.offset().x) - EAR - shift, settled.lane + EAR)
    } else {
        (f32::MIN, f32::MAX)
    };
    let drawn = Drawn { shown, ..drawn };
    let tabs = tabs_drawn(model, layout, &drawn, active_id.as_deref(), joined, chrome, &site, &theme, window, cx);
    let tabs = if shift == 0.0 {
        tabs
    } else {
        div().absolute().top_0().bottom_0().left(pt(shift)).w_full().child(tabs).into_any_element()
    };
    let new_tab = model.clone();
    let spun = crate::toolbar::plus_nudge(model, "strip-new-tab", window, cx);
    let plus = div().absolute().left(pt(plus_x)).top(pt(ROW_TOP)).h(pt(geometry::STRIP_TAB_HEIGHT)).flex().items_center().child(
        IconButton::new("strip-new-tab", "New tab", "plus").turn(spun.turn).grow(spun.grow).on_click(move |_, _, cx| {
            new_tab.update(cx, |model, cx| model.open_new_tab(cx));
        }),
    );
    let lane = if settled.scrolls {
        // Tabs wider than the lane scroll sideways, as in Dia.
        div()
            .id("strip-lane")
            .absolute()
            .left(pt(-EAR))
            .top_0()
            .w(pt(settled.lane + EAR))
            .h(pt(geometry::STRIP + geometry::HAIRLINE))
            .overflow_x_scroll()
            .track_scroll(&lane_scroll)
            .child(
                div()
                    .relative()
                    .w(pt(settled.end + EAR * 2.0))
                    .h_full()
                    .child(drag_region("strip-lane-drag").absolute().inset_0())
                    .child(div().absolute().left(pt(EAR)).top_0().bottom_0().w(pt(settled.end)).child(tabs)),
            )
            .into_any_element()
    } else {
        tabs
    };
    let inside = memory.clone();
    div()
        .id("tab-strip")
        .absolute()
        .top_0()
        .left_0()
        .w(pt(width))
        .h(pt(geometry::STRIP))
        .on_hover(move |over, window, cx| {
            inside.update(cx, |memory, _| {
                memory.inside = *over;
                if !*over {
                    memory.hold = 0;
                }
            });
            window.refresh();
        })
        .child(drag_region("strip-drag").absolute().inset_0())
        .child(crate::strip_drag::strip_follow(model, window, cx))
        .child(
            div()
                .size_full()
                .flex()
                .flex_row()
                .pl(pt(LEFT))
                .pr(pt(right))
                .when(private, |row| {
                    row.child(div().h(pt(geometry::STRIP)).flex().items_center().mr(pt(space::SM)).child(icon(
                        "eye.slash",
                        Role::IconSecondary,
                        IconSize::Small,
                        IconWeight::Regular,
                        &theme,
                        window,
                        cx,
                    )))
                })
                .child(div().relative().flex_1().h(pt(geometry::STRIP)).child(crate::slide::space_slide(
                    "strip-slide",
                    model,
                    room,
                    // Crowded tabs scroll sideways under two fingers themselves, so then the swipe is theirs.
                    has_spaces && !settled.scrolls && drag.is_none(),
                    move |slide, _, _| {
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(pt(slide.x))
                            .w(pt(room))
                            .opacity(slide.opacity)
                            .child(lane)
                            .child(plus)
                            .into_any_element()
                    },
                    window,
                    cx,
                )))
                .child(div().flex().items_center().pl(pt(PILL_GAP)).child(end_pill(model, says.words, &theme, window, cx))),
        )
        .into_any_element()
}

/// What a drag changes about where the tabs are drawn.
struct Drawn<'a> {
    /// Each tab's place, by ID.
    slots: &'a HashMap<String, Slot>,
    drag: Option<&'a StripDrag>,
    /// Out of the tabs whole: drawn, faded, where it was.
    lifted: Option<&'a StripItem>,
    /// The item on the joined shape.
    joined_key: Option<&'a str>,
    floating: bool,
    /// How far the joined item has sunk into the toolbar.
    sink: f32,
    /// The colours it and the toolbar have over a new tab page.
    page: Option<PageColours>,
    /// Across the strip, the tabs drawn: the rest are scrolled far out of view.
    shown: (f32, f32),
    /// Where the tabs are going while they glide.
    settled: &'a StripLayout,
    glide: Option<&'a Glide>,
}

/// A tab that has just closed, shrinking away where it was: only what it
/// looked like, with nothing to press.
fn closing_tab(model: &Entity<WindowModel>, closing: &Closing, shows: f32, theme: &Theme, cx: &App) -> AnyElement {
    let title = tab_title(&closing.tab, "New Tab");
    let named = !closing.tab.pinned && closing.width >= geometry::STRIP_TAB_TITLE_MIN;
    div()
        .absolute()
        .top(pt(ROW_TOP))
        .h(pt(geometry::STRIP_TAB_HEIGHT))
        .left(pt(closing.slot.x))
        .w(pt(closing.slot.width))
        .overflow_hidden()
        .opacity(shows)
        .child(
            div()
                .w(pt(closing.width))
                .h_full()
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(geometry::STRIP_LABEL_GAP))
                .map(|row| if named { row.pl(pt(geometry::STRIP_LABEL_INSET)) } else { row.justify_center() })
                .child(div().flex_none().size(pt(geometry::FAVICON)).child(crate::actions::tab_icon(model, &closing.tab, cx)))
                .when(named, |row| {
                    row.child(text(title, TextVariant::Body, Some(Role::TabText), theme).flex_1().min_w_0().whitespace_nowrap())
                }),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments, reason = "the strip's facts, each read once")]
fn tabs_drawn(
    model: &Entity<WindowModel>,
    layout: &StripLayout,
    drawn: &Drawn<'_>,
    active_id: Option<&str>,
    joined: Option<Slot>,
    chrome: &SiteChrome,
    site: &Theme,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let band = |x: f32, width: f32| div().absolute().top(pt(ROW_TOP)).h(pt(geometry::STRIP_TAB_HEIGHT)).left(pt(x)).w(pt(width));
    let mut layer = div().absolute().inset_0();
    // The pins share one plate. It goes directly over the backdrop: the next
    // tab's concave ear reaches into its bounds and can force a fallback.
    if !layout.pinned.is_empty() && theme.glass.on {
        layer = layer.child(band(0.0, layout.pinned_end).child(control_plate(radius::TAB, GlassState::Rest, None, theme)));
    }
    for chip in layout.chips.iter().filter(|c| drawn.drag.is_none() && c.end > c.x + c.width) {
        let wash = color(theme.colors.get(group_role(chip.group.color)));
        layer = layer.child(band(chip.x, chip.end - chip.x).radius(Radius::Tab).bg(wash).opacity(opacity::GROUP_WASH));
    }
    if let Some(slot) = joined {
        layer = layer.child(sunk(drawn.sink, joined_shape(slot, chrome.bar, drawn.page, theme)));
    }
    if !layout.pinned.is_empty() && !theme.glass.on {
        layer = layer.child(
            band(0.0, layout.pinned_end)
                .radius(Radius::Tab)
                .border(pt(geometry::STRIP_DOCK_STROKE))
                .border_color(color(theme.colors.get(Role::TabDivider)))
                .fill(Role::FillShellGroup, theme),
        );
    }
    for chip in &layout.chips {
        layer = layer.child(group_chip(model, chip, theme, window, cx));
    }
    if let Some(glide) = drawn.glide {
        for closing in &glide.closing {
            layer = layer.child(closing_tab(model, closing, 1.0 - glide.progress, theme, cx));
        }
    }
    for item in layout.pinned.iter().chain(&layout.open).chain(drawn.lifted) {
        let split = item.tabs.len() > 1;
        let holds_active = item.holds(active_id);
        if split
            && !holds_active
            && !item.pinned
            && let Some(slot) = item_slot(item, drawn.slots)
        {
            layer = layer.child(band(slot.x, slot.width).radius(Radius::Tab).fill(Role::SplitChip, theme));
        }
        let dragging = drawn.drag.filter(|d| d.key == item.key);
        // The joined shape sits behind the whole strip: the raised item has an opaque fill of its own.
        let fill = dragging.filter(|d| d.following()).map(|_| {
            if drawn.joined_key == Some(item.key.as_str()) {
                color(chrome.bar)
            } else {
                color(theme.colors.get(Role::SurfaceSolid))
            }
        });
        for (i, tab) in item.tabs.iter().enumerate() {
            let Some(slot) = drawn.slots.get(&tab.id).copied() else { continue };
            let active = active_id == Some(tab.id.as_str());
            if !active && dragging.is_none() && (slot.x + slot.width < drawn.shown.0 || slot.x > drawn.shown.1) {
                continue;
            }
            // Only the joined tab has the toolbar's colours behind it.
            let on_joined = holds_active && !item.pinned && !drawn.floating;
            let look = if on_joined { site } else { theme };
            let marks = Marks {
                key: &item.key,
                pinned: item.pinned,
                split_side: split && i > 0,
                drag_fill: fill,
                reordering: drawn.drag.is_some_and(StripDrag::following),
                lifted: dragging.is_some_and(|d| d.out && d.tab_id == tab.id),
                pill: drawn.floating && active,
                settled: drawn.settled.slots.get(&tab.id).map_or(slot.width, |slot| slot.width),
                opening: drawn.glide.filter(|glide| glide.opening.contains(&tab.id)).map(|glide| glide.progress),
            };
            let tab = strip_tab(model, tab, slot, active, &marks, look, window, cx);
            layer = layer.child(if on_joined { sunk(drawn.sink, tab) } else { tab });
        }
    }
    layer.into_any_element()
}

/// `part` of the joined tab, `sink` lower than the strip.
fn sunk(sink: f32, part: AnyElement) -> AnyElement {
    if sink <= 0.0 {
        return part;
    }
    div().absolute().size_full().left_0().top(pt(sink)).child(part).into_any_element()
}

/// The active tab's outline, in the toolbar's colour, joined to the toolbar
/// with a concave ear at each bottom corner, so tab and toolbar read as one
/// piece. It reaches a point below the strip to cover the card's top edge.
fn joined_shape(slot: Slot, bar: Rgba, page: Option<PageColours>, theme: &Theme) -> AnyElement {
    let glass = theme.glass.on;
    let rim_color = color(if glass { glass_tab_edges(theme.dark())[0] } else { theme.colors.get(Role::StripTabRim) });
    let top = geometry::STRIP - geometry::JOINED_TAB;
    let height = geometry::JOINED_TAB + geometry::HAIRLINE;
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let k = 0.552_284_8_f32;
            let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            let rim = geometry::STRIP_TAB_RIM_WIDTH;
            let (l, rr, t, b) = (ox + rim, ox + f32::from(bounds.size.width) - rim, oy + rim, oy + f32::from(bounds.size.height));
            // A tab that is only just opening has no room for whole corners.
            let r = radius::TAB.min((rr - l).max(0.0) / 2.0);
            let e = EAR;
            let p = |x: f32, y: f32| point(pt(x), pt(y));
            let mut shape = PathBuilder::fill();
            shape.move_to(p(l - e, b));
            shape.cubic_bezier_to(p(l, b - e), p(l - e + k * e, b), p(l, b - e + k * e));
            shape.line_to(p(l, t + r));
            shape.cubic_bezier_to(p(l + r, t), p(l, t + r - k * r), p(l + r - k * r, t));
            shape.line_to(p(rr - r, t));
            shape.cubic_bezier_to(p(rr, t + r), p(rr - r + k * r, t), p(rr, t + r - k * r));
            shape.line_to(p(rr, b - e));
            shape.cubic_bezier_to(p(rr + e, b), p(rr, b - e + k * e), p(rr + e - k * e, b));
            shape.close();
            if let Ok(path) = shape.build() {
                let whole = Bounds::from_corners(p(l - e, t), p(rr + e, b));
                let fill = page.map_or_else(|| color(bar).into(), |page| page.along(bar, whole, window));
                window.paint_path(path, fill);
            }
            // A fine rim along the top, as on a folder's tab.
            let (sl, sr, st) = (ox + rim / 2.0, ox + f32::from(bounds.size.width) - rim / 2.0, oy + rim / 2.0);
            let mut edge = PathBuilder::stroke(pt(rim));
            let side = if glass { b - e } else { st + r };
            edge.move_to(p(sl, side));
            if glass {
                edge.line_to(p(sl, st + r));
            }
            edge.cubic_bezier_to(p(sl + r, st), p(sl, st + r - k * r), p(sl + r - k * r, st));
            edge.line_to(p(sr - r, st));
            edge.cubic_bezier_to(p(sr, st + r), p(sr - r + k * r, st), p(sr, st + r - k * r));
            if glass {
                edge.line_to(p(sr, side));
            }
            if let Ok(path) = edge.build() {
                if glass {
                    window.paint_path(
                        path,
                        linear_gradient(180.0, linear_color_stop(rim_color, 0.0), linear_color_stop(rim_color.opacity(0.0), 1.0)),
                    );
                } else {
                    window.paint_path(path, rim_color);
                }
            }
        },
    )
    .absolute()
    .left(pt(slot.x))
    .top(pt(top))
    .w(pt(slot.width))
    .h(pt(height))
    .into_any_element()
}

/// A group's chip: its dot and name; pressing it folds the group.
fn group_chip(model: &Entity<WindowModel>, chip: &Chip, theme: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let group = &chip.group;
    let id = ElementId::from(SharedString::from(format!("strip-group-{}", group.id)));
    let interaction = Interaction::of(&id, window, cx);
    let hovered = interaction.hovered(cx);
    let name = group_title(group).to_owned();
    let (toggle, group_id) = (model.clone(), group.id.clone());
    let button = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(format!("{name} group"))
        .aria_expanded(!group.collapsed)
        .w_full()
        .h(pt(geometry::CONTROL))
        .radius(Radius::Control)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(pt(space::XS + space::HAIR))
        .when(!group.title.is_empty(), |chip| chip.pad_x(Space::Sm))
        .fill(if hovered { Role::TabHoverInset } else { Role::FillTransparent }, theme)
        .child(div().flex_none().size(pt(geometry::DOT)).radius(Radius::Pill).fill(group_role(group.color), theme))
        .when(!group.title.is_empty(), |chip| {
            chip.child(
                text(group.title.clone(), TextVariant::Label, Some(Role::TabText), theme)
                    .weight(Weight::Semibold)
                    .min_w_0()
                    .truncate(),
            )
        })
        .on_click(move |_, _, cx| {
            toggle.update(cx, |model, cx| {
                model.toggle_group(group_id.clone(), cx);
            });
        });
    let (menu_model, menu_group) = (model.clone(), group.id.clone());
    let button = context_menu(interaction.wire(button, true), move |_, cx| {
        menu_model.update(cx, |model, cx| model.group_menu(menu_group.clone(), cx));
    });
    div()
        .absolute()
        .left(pt(chip.x))
        .w(pt(chip.width))
        .top(pt(ROW_TOP))
        .h(pt(geometry::STRIP_TAB_HEIGHT))
        .flex()
        .items_center()
        .child(button)
        .into_any_element()
}

/// One tab: its icon and title, its × when the pointer is on it (always on
/// the active tab), and its sound. Pinned and crowded tabs show only their
/// icons. A tab comes forward as soon as it is pressed, like a folder tab.
/// How a strip tab sits in its item and in a drag.
struct Marks<'a> {
    /// Its item's key: a split's two tabs drag as one.
    key: &'a str,
    pinned: bool,
    /// The second side of a split.
    split_side: bool,
    /// Followed along the strip: raised, with a fill of its own.
    drag_fill: Option<gpui::Hsla>,
    /// Other cells slide aside while one follows the pointer.
    reordering: bool,
    /// Pulled out of the tabs: it fades while the page shows where it can go.
    lifted: bool,
    /// The active tab drawn as a white pill, when there is no toolbar for it to join.
    pill: bool,
    /// How wide it will be once the tabs have stopped gliding: what it has room to show.
    settled: f32,
    /// How much of a tab that has just opened shows.
    opening: Option<f32>,
}

/// A narrow tab with both sound and close actions can have less than a
/// letter's width left. Keep the buttons and drop the title in that case.
fn title_fits(width: f32, trailing: f32) -> bool {
    let start = geometry::STRIP_LABEL_INSET + geometry::FAVICON + geometry::STRIP_LABEL_GAP;
    width >= geometry::STRIP_TAB_TITLE_MIN && width - start - trailing >= geometry::STRIP_TITLE_FADE_MIN * 2.0
}

#[allow(clippy::too_many_arguments, reason = "a tab's facts, each read once")]
fn strip_tab(
    model: &Entity<WindowModel>,
    tab: &Arc<Tab>,
    slot: Slot,
    active: bool,
    marks: &Marks<'_>,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (pinned, split_side) = (marks.pinned, marks.split_side);
    let dragging = marks.drag_fill.is_some();
    let id = ElementId::from(SharedString::from(format!("strip-tab-{}", tab.id)));
    let interaction = Interaction::of(&id, window, cx);
    let (hovered, pressed) = (interaction.hovered(cx), interaction.pressed(cx));
    let reduce = theme.reduce_motion;
    // Lit and cleared at once, as in the sidebar.
    let lit = !active && hovered && !dragging;
    // On selection, pinning and resize, use exactly the same geometry for
    // the content, hit area, dock and joined outline on every frame.
    let snap = reduce || dragging || !marks.reordering;
    let x = use_spring((id.clone(), "x"), spring::slide(), f64::from(slot.x), snap, window, cx) as f32;
    let there = use_presence((id.clone(), "there"), !marks.lifted, presence::FADE, reduce, window, cx).unwrap_or(0.0);
    let there = there * f64::from(marks.opening.unwrap_or(1.0));
    // A link on its way to it brings its icon and its title.
    let (arrival, spot) = model.read(cx).arrival(&tab.id);
    // A new tab is uncovered as it grows, its content already in place.
    let width = if marks.opening.is_some() { marks.settled } else { slot.width };
    let title = tab_title(tab, "New Tab");
    let icon_only = pinned || (!active && marks.settled < geometry::STRIP_TAB_TITLE_MIN);
    let close_on = !pinned
        && !dragging
        && !marks.lifted
        && (active || marks.settled >= geometry::STRIP_TAB_CLOSE_MIN)
        && (hovered || active);
    let muted = tab.muted == Some(true);
    let show_sound = !pinned && if muted { hovered } else { tab.audible };
    let trailing = geometry::STRIP_CLOSE_INSET + (usize::from(show_sound) + usize::from(close_on)) as f32 * geometry::ICON_BUTTON;
    let show_title = !icon_only && title_fits(marks.settled, trailing);
    let favicon = crate::actions::tab_icon(model, tab, cx);
    let dip = if dragging || marks.lifted { 1.0 } else { interaction.scale(press_scale::FAVICON, window, cx) };
    let face = |inset: f32| {
        div().absolute().top(pt(inset)).bottom(pt(inset)).left(pt(inset)).right(pt(inset)).rounded(pt(radius::TAB - inset))
    };
    let face_inset = if pinned { geometry::STRIP_PIN_INSET } else { 0.0 };
    let (pick, tab_id, was_active) = (model.clone(), tab.id.clone(), active);
    let body = div()
        .size_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(geometry::STRIP_LABEL_GAP))
        .map(|row| {
            if show_title {
                row.pl(pt(geometry::STRIP_LABEL_INSET)).pr(pt(trailing))
            } else if close_on || show_sound {
                row.pr(pt(trailing)).justify_center()
            } else {
                row.justify_center()
            }
        })
        .child(
            div()
                .flex_none()
                .size(pt(geometry::FAVICON))
                .flex()
                .items_center()
                .justify_center()
                .scale(dip)
                .opacity(arrival.icon)
                .child(favicon.busy(tab.loading && !active).badges(true).card(1.0))
                .children(spot),
        )
        .when(show_title, |row| {
            row.child(
                div()
                    .relative()
                    .left(pt(arrival.title_shift()))
                    .opacity(arrival.title)
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .when(tab.discarded == Some(true), |title| title.opacity(opacity::SLEEPING * arrival.title))
                    .type_style(TextVariant::Body)
                    .when(active, |title| title.weight(Weight::Medium))
                    .tone(if active { Role::TabTextActive } else { Role::TabText }, theme)
                    .child(
                        merlin_ui::fade::fade_text(title.clone())
                            .scaled(geometry::STRIP_TITLE_FADE_MIN, geometry::STRIP_TITLE_FADE_MAX),
                    ),
            )
        });
    let sound_button = show_sound.then(|| {
        let (press, tab_id) = (model.clone(), tab.id.clone());
        let (label, tip, symbol) =
            if muted { ("Unmute", "Unmute tab", "speaker.slash.fill") } else { ("Mute", "Mute tab", "speaker.wave.2.fill") };
        IconButton::new(SharedString::from(format!("strip-sound-{}", tab.id)), format!("{label} {title}"), symbol)
            .size(IconButtonSize::Small)
            .tone(Role::IconSecondary)
            .tip(Some(TooltipSpec::new(tip)))
            .on_click(move |_, _, cx| {
                press.update(cx, |model, cx| {
                    model.mute_tab(tab_id.clone(), !muted, cx);
                })
            })
    });
    let close_button = close_on.then(|| {
        let (press, tab_id) = (model.clone(), tab.id.clone());
        IconButton::new(SharedString::from(format!("strip-close-{}", tab.id)), format!("Close {title}"), "xmark")
            .size(IconButtonSize::Small)
            .tip(Some(TooltipSpec::new("Close tab").keys(["⌘", "W"])))
            .on_click(move |_, _, cx| {
                press.update(cx, |model, cx| {
                    model.close_hover_card(cx);
                    model.close_tab(tab_id.clone(), cx);
                })
            })
    });
    let tab_view = div()
        .id(id)
        .role(gpui::Role::Tab)
        .aria_label(tab_label(tab, &title))
        .aria_selected(active)
        .relative()
        .size_full()
        .opacity(there as f32)
        .when_some(marks.drag_fill, |view, fill| view.child(face(face_inset).bg(fill)))
        .when(marks.pill && !pinned && !dragging, |view| {
            if theme.glass.on {
                return view.child(
                    face(0.0)
                        .fill(Role::SurfaceSolid, theme)
                        .border(pt(geometry::STRIP_TAB_RIM_WIDTH))
                        .border_color(color(glass_tab_edges(theme.dark())[1])),
                );
            }
            view.child(
                Panel::new()
                    .fill(Role::TabActive)
                    .radius(Radius::Tab)
                    .elevation(Elevation::Tab)
                    .border(Some(Role::TabActiveBorder))
                    .absolute()
                    .inset_0(),
            )
        })
        .map(|view| {
            if pinned && !dragging && (active || (theme.glass.on && (hovered || pressed))) {
                let glow = crate::prefs::get(cx).selected_tab_glow;
                view.child(face(face_inset).bottom(pt(face_inset + geometry::HAIRLINE)).child(PinLayout::Strip.face(
                    active.then_some(tab.as_ref()),
                    hovered,
                    pressed,
                    glow,
                    theme,
                )))
            } else if pinned && theme.glass.on {
                view
            } else {
                let lit = lit || (pressed && !dragging && !active);
                view.when(lit, |view| view.child(face(face_inset).bg(color(tab_wash(theme, pressed, true)))))
            }
        })
        // The second side of a split is parted from the first by a hairline.
        .when(split_side, |view| {
            view.child(
                div()
                    .absolute()
                    .left(pt(-(METRICS.gap + geometry::HAIRLINE) / 2.0))
                    .top(pt((geometry::STRIP_TAB_HEIGHT - geometry::ICON_SMALL) / 2.0))
                    .w(pt(geometry::HAIRLINE))
                    .h(pt(geometry::ICON_SMALL))
                    .fill(Role::TabDivider, theme),
            )
        })
        .child(body)
        .when(close_on || show_sound, |view| {
            view.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right(pt(geometry::STRIP_CLOSE_INSET))
                    .flex()
                    .flex_row()
                    .items_center()
                    .children(sound_button)
                    .children(close_button),
            )
        });
    let (menu_model, menu_tab) = (model.clone(), tab.id.clone());
    // After the press wiring, which keeps a press from reaching the window's
    // drag region beneath, so this handler runs first.
    let key = marks.key.to_owned();
    let tab_view = tab_view.children(crate::sidebar::focus_ring(&interaction, window, cx));
    let tab_view =
        crate::sidebar::wire_tab(tab_view, &interaction, model, &tab.id).on_mouse_down(MouseButton::Left, move |event, _, cx| {
            pick.update(cx, |model, cx| {
                // Held and moved, it is dragged (`strip_drag`); drawn again so that follows from here.
                model.press_strip_tab(key.clone(), tab_id.clone(), f32::from(event.position.x), f32::from(event.position.y));
                cx.notify();
                model.close_hover_card(cx);
                if !was_active {
                    model.activate_tab(tab_id.clone(), cx);
                }
            });
        });
    let tab_view = context_menu(tab_view, move |_, cx| {
        menu_model.update(cx, |model, cx| {
            model.tab_menu(menu_tab.clone(), cx);
        });
    });
    let scoped = merlin_ui::style::ThemeScope::new(theme.clone(), tab_view);
    // The card sits under the strip, not just under the pill.
    let placed = with_hover_card(scoped.into_any_element(), model, &tab.id, CardSide::Below, ROW_TOP, window, cx)
        .absolute()
        .left(pt(x))
        .top(pt(ROW_TOP + arrival.dip))
        .w(pt(width))
        .h(pt(geometry::STRIP_TAB_HEIGHT));
    if marks.opening.is_some() {
        return div()
            .absolute()
            .left(pt(x))
            .top(pt(ROW_TOP))
            .w(pt(slot.width))
            .h(pt(geometry::STRIP_TAB_HEIGHT))
            .overflow_hidden()
            .child(placed.left_0().top_0())
            .into_any_element();
    }
    if dragging { gpui::deferred(placed).with_priority(1).into_any_element() } else { placed.into_any_element() }
}

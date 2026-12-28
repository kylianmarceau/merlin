//! The page card's navigation row (`window/Toolbar.tsx`), with the address
//! and extensions when the address isn't in the sidebar. Empty space drags
//! the window.

use gpui::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div,
};
use merlin_state::store::{AnchorName, PopoverName};
use merlin_theme::chrome::SiteChrome;
use merlin_theme::motion::{GLYPH_AWAY, GLYPH_TURN, NUDGE_REACH, duration, spring};
use merlin_theme::tokens::space;
use merlin_ui::button::{Becoming, IconButton, IconButtonSize};
use merlin_ui::gesture::drag_region;
use merlin_ui::glyph::use_swap;
use merlin_ui::menu::context_menu;
use merlin_ui::motion::{use_kick, use_since};
use merlin_ui::stir::Stir;
use merlin_ui::style::{Space, ThemeScope, Tokens, pt, theme};
use merlin_ui::tooltip::TooltipSpec;

use crate::actions::Direction;
use crate::model::WindowModel;
use crate::nudges::Nudged;

/// A control's tooltip as Dia writes it, its name and its shortcut as keys,
/// with Merlin's Normal-mode keys on a second line while modal browsing is
/// on (`window/shortcuts.ts`).
pub fn shortcut(model: &WindowModel, tip: &str, keys: &[&str], normal: Option<&str>) -> TooltipSpec {
    let modal = model.snapshot().is_none_or(|s| s.modal.modal_browsing != Some(false));
    let spec =
        TooltipSpec::new(SharedString::from(tip.to_owned())).keys(keys.iter().map(|k| SharedString::from((*k).to_owned())));
    match normal.filter(|_| modal) {
        Some(normal) => spec.detail(format!("Normal mode: {normal}")),
        None => spec,
    }
}

pub struct ToolbarLayout {
    pub height: f32,
    pub compact: bool,
    /// How strongly the address and Extensions show, 0 to 1. With the
    /// address in the sidebar they aren't here at all.
    pub trailing: f32,
    /// How much of the buttons beside the address is seen, 0 to 1: its
    /// panel opens over them.
    pub uncovered: f32,
}

/// The toolbar's controls; the card they are on paints its colour.
pub fn toolbar(
    model: &Entity<WindowModel>,
    layout: ToolbarLayout,
    chrome: &SiteChrome,
    address: Option<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let base = theme(cx);
    let scoped = base.with_roles(&chrome.roles);
    let state = model.read(cx);
    let snapshot = state.snapshot().cloned();
    let tab = state.active_tab().cloned();
    let hidden = snapshot.as_ref().is_some_and(|s| s.modal.sidebar_hidden == Some(true));
    let top = snapshot.as_ref().is_some_and(|s| s.modal.tab_layout == Some(merlin_protocol::TabLayout::Top));
    let size = if layout.compact { IconButtonSize::Compact } else { IconButtonSize::Regular };
    let what = if top { "tabs" } else { "sidebar" };
    let away = if crate::rail::folds(state, cx) { "Fold" } else { "Hide" };
    let toggle_tip = shortcut(state, &format!("{} {what}", if hidden { "Show" } else { away }), &["⌘", "S"], Some("gs"));
    let extensions_selected = crate::pinned::list_is_open(state);

    let on = |model: &Entity<WindowModel>, act: fn(&mut WindowModel, &mut gpui::Context<WindowModel>)| {
        let model = model.clone();
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| model.update(cx, act)
    };
    let toggle = IconButton::new(
        "toolbar-sidebar",
        toggle_tip.text.clone(),
        if top { "rectangle.topthird.inset.filled" } else { "sidebar.left" },
    )
    .tip(Some(toggle_tip))
    .size(size)
    .on_click(on(model, |model, cx| {
        model.command("sidebar", cx);
    }));

    let mut row = div()
        .relative()
        .h(pt(layout.height))
        .flex()
        .flex_row()
        .items_center()
        .gap_t(Space::Hair)
        .pad_x(Space::Sm)
        .child(drag_region("toolbar-drag").absolute().inset_0())
        .child(toggle)
        .children(navigation_buttons(model, size, layout.uncovered, window, cx));
    if layout.trailing > 0.0 {
        let field = div().flex_1().min_w_0().flex().flex_row().margin_x(Space::Sm).children(address);
        // The toggle, three for the page, Extensions, and the address.
        let width = model.read(cx).state().anchors.get(&AnchorName::Page).map_or(0.0, |page| page.width as f32);
        let taken = 5.0 * (size.side() + space::HAIR) + 4.0 * space::SM + crate::pinned::ADDRESS_ROOM;
        let pins = crate::pinned::pinned_extensions(model, size, width - taken, space::HAIR, window, cx);
        row = row
            .child(field.opacity(layout.trailing))
            .children(pins.map(|pins| div().opacity(layout.trailing * layout.uncovered).child(pins)))
            .child(
                div().opacity(layout.trailing * layout.uncovered).child(
                    IconButton::new("toolbar-extensions", "Extensions", "shippingbox")
                        .tip(Some(TooltipSpec::new("Extensions")))
                        .disabled(tab.is_none())
                        .size(size)
                        .selected(extensions_selected)
                        .on_frame(crate::footer::anchor(model, AnchorName::Extensions))
                        .on_click(on(model, |model, cx| model.toggle_popover(PopoverName::Extensions, cx))),
                ),
            );
    }
    ThemeScope::new(scoped, row).into_any_element()
}

#[derive(Default)]
struct HistoryHold {
    pending: Option<gpui::Task<()>>,
    opened: bool,
}

/// Back, forward and reload (stop while loading). Holding or right-clicking Back or
/// Forward lists the pages that way, as in Safari and Dia. The address
/// field's panel covers the last of them.
fn navigation_buttons(
    model: &Entity<WindowModel>,
    size: IconButtonSize,
    uncovered: f32,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let tab = model.read(cx).active_tab().cloned();
    let reduce = theme(cx).reduce_motion;
    // Reload's arrow turns away into Stop as it is clicked, and turns back
    // once the page is ready. It goes the whole way even for a page that is
    // ready sooner, so a click always shows.
    let nudged = |button: Nudged, cx: &mut App| model.update(cx, |model, cx| model.nudged(button, cx));
    let reloads = nudged(Nudged::Reload, cx);
    let clicked = use_since("toolbar-reload-clicked", reloads, true, window, cx);
    let leaving = !reduce && clicked.is_some_and(|since| since < duration::BASE);
    if leaving {
        window.request_animation_frame();
    }
    let loading = tab.as_ref().is_some_and(|t| t.loading);
    let stop = use_swap("toolbar-reload-stop", loading || leaving, reduce, window, cx);
    let turn = stop * if loading || leaving { GLYPH_AWAY } else { GLYPH_TURN };
    let state = model.read(cx);
    // A WebKit tab's history is WebKit's own; it has no list here.
    let history = tab.as_ref().is_some_and(|t| t.engine.is_none());
    let back_tip = shortcut(state, "Back", &["⌘", "["], Some("H"));
    let forward_tip = shortcut(state, "Forward", &["⌘", "]"], Some("L"));
    let reload_tip = if loading {
        shortcut(state, "Stop loading", &["⌘", "."], None)
    } else {
        shortcut(state, "Reload", &["⌘", "R"], Some("r"))
    };
    let mut history_button = |id: &'static str, direction: Direction, tip: TooltipSpec, symbol: &'static str, enabled: bool| {
        let hold = window.use_keyed_state((gpui::ElementId::from(id), "hold"), cx, |_, _| HistoryHold::default());
        let release = hold.clone();
        let tip = if history && enabled { tip.detail("Hold to see history") } else { tip };
        // The arrow sets off the way it points, then settles back.
        let (arrow, reach) = match direction {
            Direction::Back => (Nudged::Back, -NUDGE_REACH),
            Direction::Forward => (Nudged::Forward, NUDGE_REACH),
        };
        let count = nudged(arrow, cx);
        let shift = use_kick((gpui::ElementId::from(id), "nudge"), count, reach, spring::nudge(), reduce, window, cx);
        let pressed = model.clone();
        let button = IconButton::new(id, tip.text.clone(), symbol)
            .tip(Some(tip))
            .size(size)
            .shift(shift as f32)
            .disabled(!enabled)
            .on_click(move |event, _, cx| {
                if history && matches!(event, gpui::ClickEvent::Mouse(_)) && release.read(cx).opened {
                    return;
                }
                pressed.update(cx, |model, cx| {
                    model.nudge(arrow, cx);
                    match direction {
                        Direction::Back => model.back(cx),
                        Direction::Forward => model.forward(cx),
                    };
                });
            });
        let menu = model.clone();
        let wrapper = div().id(SharedString::from(format!("{id}-menu"))).child(button);
        if history && enabled {
            // Capture before the inner button consumes the press. Dropping
            // the task on release or pointer exit cancels a short hold.
            let (up, out, leave) = (hold.clone(), hold.clone(), hold.clone());
            let held_model = model.clone();
            let tab_id = tab.as_ref().map(|t| t.id.clone());
            let wrapper = wrapper
                .capture_any_mouse_down(move |event, window, cx| {
                    if event.button != MouseButton::Left || event.modifiers.control {
                        return;
                    }
                    let model = held_model.clone();
                    let tab_id = tab_id.clone();
                    let state = hold.downgrade();
                    let pending = window.spawn(cx, async move |cx| {
                        cx.background_executor().timer(merlin_theme::motion::duration::HOLD_MENU).await;
                        let _ = cx.update(|window, cx| {
                            let Some(state) = state.upgrade() else { return };
                            if model.read(cx).active_tab().map(|t| &t.id) != tab_id.as_ref() {
                                return;
                            }
                            state.update(cx, |state, _| state.opened = true);
                            merlin_ui::tooltip::dismiss_tooltip(window, cx);
                            model.update(cx, |model, cx| model.history_menu(direction, cx));
                        });
                    });
                    hold.update(cx, |state, _| *state = HistoryHold { pending: Some(pending), opened: false });
                })
                .capture_any_mouse_up(move |_, _, cx| up.update(cx, |state, _| state.pending = None))
                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| out.update(cx, |state, _| state.pending = None))
                .on_hover(move |over, _, cx| {
                    if !over {
                        leave.update(cx, |state, _| state.pending = None);
                    }
                });
            context_menu(wrapper, move |_, cx| menu.update(cx, |model, cx| model.history_menu(direction, cx))).into_any_element()
        } else {
            wrapper.into_any_element()
        }
    };
    let (reload, reload_id) = (model.clone(), tab.as_ref().map(|t| t.id.clone()));
    vec![
        history_button("toolbar-back", Direction::Back, back_tip, "chevron.left", tab.as_ref().is_some_and(|t| t.can_go_back)),
        history_button(
            "toolbar-forward",
            Direction::Forward,
            forward_tip,
            "chevron.right",
            tab.as_ref().is_some_and(|t| t.can_go_forward),
        ),
        div()
            .opacity(uncovered)
            .child(
                IconButton::new("toolbar-reload", reload_tip.text.clone(), "arrow.clockwise")
                    .tip(Some(reload_tip))
                    .size(size)
                    .turn(turn as f32)
                    .becoming((stop > 0.0).then(|| Becoming::Symbol { symbol: "xmark".into(), shown: stop }))
                    .disabled(tab.is_none())
                    .on_click(move |event, _, cx| {
                        // It does what its icon says, but a double click only
                        // reloads: its second click doesn't stop the page.
                        if loading && event.click_count() > 1 {
                            return;
                        }
                        if loading {
                            reload.update(cx, |model, cx| {
                                model.reload_or_stop(cx);
                            });
                        } else if let Some(id) = &reload_id {
                            reload.update(cx, |model, cx| {
                                model.nudge(Nudged::Reload, cx);
                                model.reload_tab(id.clone(), cx);
                            });
                        }
                    }),
            )
            .into_any_element(),
    ]
}

/// The New Tab plus as its shortcut leaves it: a quarter turn and a swell,
/// settling back.
pub fn plus_nudge(model: &Entity<WindowModel>, id: &'static str, window: &mut Window, cx: &mut App) -> Stir {
    let reduce = theme(cx).reduce_motion;
    let count = model.update(cx, |model, cx| model.nudged(Nudged::NewTab, cx));
    let left = use_kick((gpui::ElementId::from(id), "nudge"), count, 1.0, spring::nudge(), reduce, window, cx) as f32;
    Stir { turn: -0.25 * left, shift: (0.0, 0.0), grow: 0.15 * left }
}

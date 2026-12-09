//! The page card's navigation row (`window/Toolbar.tsx`), with the address
//! and extensions when the address isn't in the sidebar. Empty space drags
//! the window.

use gpui::{AnyElement, App, Entity, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, Window, div};
use merlin_state::store::PopoverName;
use merlin_theme::chrome::SiteChrome;
use merlin_ui::button::{IconButton, IconButtonSize};
use merlin_ui::gesture::drag_region;
use merlin_ui::menu::context_menu;
use merlin_ui::style::{Space, ThemeScope, Tokens, color, pt, theme};
use merlin_ui::tooltip::TooltipSpec;

use crate::actions::Direction;
use crate::model::WindowModel;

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
    /// The address is in the sidebar: only the navigation buttons show.
    pub navigation_only: bool,
}

pub fn toolbar(
    model: &Entity<WindowModel>,
    layout: ToolbarLayout,
    chrome: &SiteChrome,
    address: AnyElement,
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
    let toggle_tip = shortcut(state, &format!("{} {what}", if hidden { "Show" } else { "Hide" }), &["⌘", "S"], Some("gs"));
    let extensions_selected =
        state.state().popover == Some(PopoverName::Extensions) || snapshot.as_ref().is_some_and(|s| s.extension_popup.is_some());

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
        model.end_peek(cx);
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
        .bg(color(chrome.bar))
        .child(drag_region("toolbar-drag").absolute().inset_0())
        .child(toggle)
        .children(navigation_buttons(model, size, window, cx));
    if !layout.navigation_only {
        row = row.child(div().flex_1().flex().flex_row().margin_x(Space::Sm).child(address)).child(
            IconButton::new("toolbar-extensions", "Extensions", "shippingbox")
                .tip(Some(TooltipSpec::new("Extensions")))
                .disabled(tab.is_none())
                .size(size)
                .selected(extensions_selected)
                .on_click(on(model, |model, cx| model.toggle_popover(PopoverName::Extensions, cx))),
        );
    }
    let _ = window;
    ThemeScope::new(scoped, row).into_any_element()
}

/// Back, forward and reload (stop while loading). Right-clicking Back or
/// Forward lists the pages that way, as in Safari and Dia.
fn navigation_buttons(model: &Entity<WindowModel>, size: IconButtonSize, _window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let state = model.read(cx);
    let tab = state.active_tab().cloned();
    let loading = tab.as_ref().is_some_and(|t| t.loading);
    // A WebKit tab's history is WebKit's own; it has no list here.
    let history = tab.as_ref().is_none_or(|t| t.engine.is_none());
    let hold = |spec: TooltipSpec| if history { spec.detail("Hold to see history") } else { spec };
    let back_tip = hold(shortcut(state, "Back", &["⌘", "["], Some("H")));
    let forward_tip = hold(shortcut(state, "Forward", &["⌘", "]"], Some("L")));
    let reload_tip = if loading {
        shortcut(state, "Stop loading", &["⌘", "."], None)
    } else {
        shortcut(state, "Reload", &["⌘", "R"], Some("r"))
    };
    let history_button = |id: &'static str, direction: Direction, tip: TooltipSpec, symbol: &'static str, enabled: bool| {
        let pressed = model.clone();
        let button = IconButton::new(id, tip.text.clone(), symbol).tip(Some(tip)).size(size).disabled(!enabled).on_click(
            move |_, _, cx| {
                pressed.update(cx, |model, cx| {
                    match direction {
                        Direction::Back => model.back(cx),
                        Direction::Forward => model.forward(cx),
                    };
                });
            },
        );
        let menu = model.clone();
        let wrapper = div().id(SharedString::from(format!("{id}-menu"))).child(button);
        if history && enabled {
            context_menu(wrapper, move |_, cx| menu.update(cx, |model, cx| model.history_menu(direction, cx))).into_any_element()
        } else {
            wrapper.into_any_element()
        }
    };
    let reload = model.clone();
    vec![
        history_button("toolbar-back", Direction::Back, back_tip, "chevron.left", tab.as_ref().is_some_and(|t| t.can_go_back)),
        history_button(
            "toolbar-forward",
            Direction::Forward,
            forward_tip,
            "chevron.right",
            tab.as_ref().is_some_and(|t| t.can_go_forward),
        ),
        IconButton::new("toolbar-reload", reload_tip.text.clone(), if loading { "xmark" } else { "arrow.clockwise" })
            .tip(Some(reload_tip))
            .size(size)
            .disabled(tab.is_none())
            .on_click(move |_, _, cx| {
                reload.update(cx, |model, cx| {
                    model.reload_or_stop(cx);
                });
            })
            .into_any_element(),
    ]
}

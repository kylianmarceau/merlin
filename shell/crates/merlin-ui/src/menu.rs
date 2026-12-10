//! Native menus, shown by the platform (`showMenu` in the React shell).

use gpui::{App, Global, SharedString, Window};

/// One entry of a native menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Action {
        id: SharedString,
        title: SharedString,
        enabled: bool,
        checked: bool,
        destructive: bool,
        symbol: Option<SharedString>,
    },
    Submenu {
        title: SharedString,
        children: Vec<MenuItem>,
        enabled: bool,
        symbol: Option<SharedString>,
    },
    Separator,
}

impl MenuItem {
    /// An enabled, unchecked action.
    pub fn action(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self::Action { id: id.into(), title: title.into(), enabled: true, checked: false, destructive: false, symbol: None }
    }

    /// The same item ticked, or not.
    pub fn checked(self, on: bool) -> Self {
        match self {
            Self::Action { id, title, enabled, destructive, symbol, .. } => {
                Self::Action { id, title, enabled, checked: on, destructive, symbol }
            }
            other => other,
        }
    }

    /// The same item, greyed when `on` is false.
    pub fn enabled(self, on: bool) -> Self {
        match self {
            Self::Action { id, title, checked, destructive, symbol, .. } => {
                Self::Action { id, title, enabled: on, checked, destructive, symbol }
            }
            Self::Submenu { title, children, symbol, .. } => Self::Submenu { title, children, enabled: on, symbol },
            Self::Separator => Self::Separator,
        }
    }

    /// The same item with an SF Symbol.
    pub fn symbol(self, name: impl Into<SharedString>) -> Self {
        let name = Some(name.into());
        match self {
            Self::Action { id, title, enabled, checked, destructive, .. } => {
                Self::Action { id, title, enabled, checked, destructive, symbol: name }
            }
            Self::Submenu { title, children, enabled, .. } => Self::Submenu { title, children, enabled, symbol: name },
            Self::Separator => Self::Separator,
        }
    }
}

/// What to do with the chosen item's id (`None` when the menu was dismissed).
pub type MenuDone = Box<dyn FnOnce(Option<SharedString>, &mut App)>;

/// Shows a menu at the pointer; the platform supplies it.
pub type ShowMenu = fn(Vec<MenuItem>, MenuDone, &mut App);

struct Menus(ShowMenu);

impl Global for Menus {}

/// Lets the interface show native menus with `show`.
pub fn install_menus(show: ShowMenu, cx: &mut App) {
    cx.set_global(Menus(show));
}

/// Shows `items` at the pointer, then calls `done` with the chosen id.
/// Without a platform, it is dismissed at once.
pub fn show_menu(items: Vec<MenuItem>, done: impl FnOnce(Option<SharedString>, &mut App) + 'static, cx: &mut App) {
    match cx.try_global::<Menus>().map(|m| m.0) {
        Some(show) => show(items, Box::new(done), cx),
        None => done(None, cx),
    }
}

/// Turns a right click or Control-click inside `element` into `on_open`,
/// for a native menu of what was clicked (`ContextMenu` in `Native.tsx`).
pub fn context_menu(
    element: gpui::Stateful<gpui::Div>,
    on_open: impl Fn(&mut Window, &mut App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    use gpui::{InteractiveElement, MouseButton};
    let on_open = std::rc::Rc::new(on_open);
    let control_click = on_open.clone();
    element
        .on_mouse_down(MouseButton::Right, move |_, window, cx| {
            cx.stop_propagation();
            on_open(window, cx);
        })
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            if event.modifiers.control {
                cx.stop_propagation();
                control_click(window, cx);
            }
        })
}

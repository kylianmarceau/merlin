//! Native pop-up menus (`ShellInteraction.swift`'s `MenuChoice`): the
//! shell's context menus and pop-up buttons are `NSMenu`s.
//!
//! [`pop_up`] runs AppKit's menu tracking loop, so it must not be called
//! from inside GPUI's event handling: run it from a task on the main queue,
//! and read the choice with [`take_choice`] on a later turn, after AppKit
//! has sent the chosen item's action.

use std::cell::{Cell, RefCell};

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, NSObject, Sel};
use objc2::{ClassType, class, msg_send, sel};
use objc2_foundation::{NSPoint, NSString};

/// One entry of a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Action { id: String, title: String, enabled: bool, checked: bool, destructive: bool, symbol: Option<String> },
    Submenu { title: String, children: Vec<MenuItem>, enabled: bool, symbol: Option<String> },
    Separator,
}

impl MenuItem {
    /// An enabled, unchecked action.
    pub fn action(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self::Action { id: id.into(), title: title.into(), enabled: true, checked: false, destructive: false, symbol: None }
    }
}

thread_local! {
    static CHOSEN: RefCell<Option<String>> = const { RefCell::new(None) };
    static OPEN: Cell<bool> = const { Cell::new(false) };
}

extern "C" fn choose(_: &AnyObject, _: Sel, item: *mut AnyObject) {
    if item.is_null() {
        return;
    }
    // SAFETY: AppKit sends a menu item; its represented object is the
    // NSString id set in `build`, or nil.
    let id: *mut NSString = unsafe { msg_send![item, representedObject] };
    // SAFETY: Null or a live NSString.
    if let Some(id) = unsafe { id.as_ref() } {
        CHOSEN.with_borrow_mut(|chosen| *chosen = Some(id.to_string()));
    }
}

/// The target every menu item sends `merlinChoose:` to.
fn target_class() -> &'static AnyClass {
    static CLASS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let address = *CLASS.get_or_init(|| {
        let class = match ClassBuilder::new(c"MerlinMenuTarget", NSObject::class()) {
            Some(mut builder) => {
                // SAFETY: `choose` has the signature of `-(void)merlinChoose:(id)`.
                unsafe { builder.add_method(sel!(merlinChoose:), choose as extern "C" fn(_, _, _)) };
                builder.register()
            }
            None => AnyClass::get(c"MerlinMenuTarget").expect("MerlinMenuTarget is registered"),
        };
        class as *const AnyClass as usize
    });
    // SAFETY: A registered class, never freed.
    unsafe { &*(address as *const AnyClass) }
}

fn ns(text: &str) -> Retained<NSString> {
    NSString::from_str(text)
}

/// Builds the `NSMenu` for `items`, sending choices to `target`.
fn build(items: &[MenuItem], target: &AnyObject) -> Retained<AnyObject> {
    // SAFETY: Plain AppKit calls on objects made here, with live arguments
    // of the types each selector takes.
    unsafe {
        let menu: Retained<AnyObject> = msg_send![class!(NSMenu), new];
        let _: () = msg_send![&*menu, setAutoenablesItems: Bool::NO];
        for item in items {
            let entry: Retained<AnyObject> = match item {
                MenuItem::Separator => msg_send![class!(NSMenuItem), separatorItem],
                MenuItem::Action { id, title, enabled, checked, destructive, symbol } => {
                    let entry = new_item(title, *enabled, symbol.as_deref());
                    let _: () = msg_send![&*entry, setState: if *checked { 1isize } else { 0isize }];
                    if *destructive {
                        let red: *mut AnyObject = msg_send![class!(NSColor), systemRedColor];
                        let key: &NSString = &ns("NSColor");
                        let attributes: Retained<AnyObject> =
                            msg_send![class!(NSDictionary), dictionaryWithObject: red, forKey: key];
                        let alloc: Allocated<AnyObject> = msg_send![class!(NSAttributedString), alloc];
                        let titled: Retained<AnyObject> = msg_send![alloc, initWithString: &*ns(title), attributes: &*attributes];
                        let _: () = msg_send![&*entry, setAttributedTitle: &*titled];
                    }
                    let _: () = msg_send![&*entry, setRepresentedObject: &*ns(id)];
                    let _: () = msg_send![&*entry, setTarget: target];
                    let _: () = msg_send![&*entry, setAction: sel!(merlinChoose:)];
                    entry
                }
                MenuItem::Submenu { title, children, enabled, symbol } => {
                    let entry = new_item(title, *enabled, symbol.as_deref());
                    let submenu = build(children, target);
                    let _: () = msg_send![&*entry, setSubmenu: &*submenu];
                    entry
                }
            };
            let _: () = msg_send![&*menu, addItem: &*entry];
        }
        menu
    }
}

/// A plain menu item with a title, its enabled state and an SF Symbol.
///
/// # Safety
/// Main thread only, as all AppKit.
unsafe fn new_item(title: &str, enabled: bool, symbol: Option<&str>) -> Retained<AnyObject> {
    // SAFETY: As in `build`.
    unsafe {
        let alloc: Allocated<AnyObject> = msg_send![class!(NSMenuItem), alloc];
        let entry: Retained<AnyObject> = msg_send![
            alloc,
            initWithTitle: &*ns(title),
            action: None::<Sel>,
            keyEquivalent: &*ns("")
        ];
        let _: () = msg_send![&*entry, setEnabled: Bool::new(enabled)];
        if let Some(symbol) = symbol {
            let image: *mut AnyObject = msg_send![
                class!(NSImage),
                imageWithSystemSymbolName: &*ns(symbol),
                accessibilityDescription: std::ptr::null::<NSString>()
            ];
            if !image.is_null() {
                let _: () = msg_send![&*entry, setImage: image];
                // macOS 27 hides menu images unless asked; Merlin's menus
                // carry a symbol on every item, as Ardia's do.
                let visible = sel!(setPreferredImageVisibility:);
                let responds: Bool = msg_send![&*entry, respondsToSelector: visible];
                if responds.as_bool() {
                    let _: () = msg_send![&*entry, setPreferredImageVisibility: 1isize];
                }
            }
        }
        entry
    }
}

/// Shows `items` as a pop-up menu at the pointer and returns when it
/// closes. See the module documentation for when to call it.
pub fn pop_up(items: &[MenuItem]) {
    CHOSEN.with_borrow_mut(|chosen| *chosen = None);
    // SAFETY: A new instance of a registered NSObject subclass.
    let target: Retained<AnyObject> = unsafe { msg_send![target_class(), new] };
    let menu = build(items, &target);
    // SAFETY: Main thread; `menu` is a live NSMenu and the location is in
    // screen coordinates, as `inView: nil` takes.
    unsafe {
        let location: NSPoint = msg_send![class!(NSEvent), mouseLocation];
        OPEN.set(true);
        let _: Bool = msg_send![
            &*menu,
            popUpMenuPositioningItem: std::ptr::null::<AnyObject>(),
            atLocation: location,
            inView: std::ptr::null::<AnyObject>()
        ];
        OPEN.set(false);
    }
}

/// Whether a menu [`pop_up`] showed is still open.
pub fn is_open() -> bool {
    OPEN.get()
}

/// The id of the item chosen from the last menu, once.
pub fn take_choice() -> Option<String> {
    CHOSEN.with_borrow_mut(Option::take)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_items_separators_and_submenus() {
        let items = vec![
            MenuItem::action("copy", "Copy"),
            MenuItem::Separator,
            MenuItem::Submenu { title: "More".into(), children: vec![MenuItem::action("x", "X")], enabled: true, symbol: None },
        ];
        // SAFETY: A new instance of a registered class.
        let target: Retained<AnyObject> = unsafe { msg_send![target_class(), new] };
        let menu = build(&items, &target);
        // SAFETY: `menu` is a live NSMenu.
        let count: isize = unsafe { msg_send![&*menu, numberOfItems] };
        assert_eq!(count, 3);
    }

    #[test]
    fn a_chosen_item_is_taken_once() {
        // SAFETY: A new instance of a registered class.
        let target: Retained<AnyObject> = unsafe { msg_send![target_class(), new] };
        let menu = build(&[MenuItem::action("reload", "Reload")], &target);
        // SAFETY: `menu` has one item; sending its action is what AppKit does.
        unsafe {
            let item: *mut AnyObject = msg_send![&*menu, itemAtIndex: 0isize];
            let _: () = msg_send![&*target, merlinChoose: item];
        }
        assert_eq!(take_choice().as_deref(), Some("reload"));
        assert_eq!(take_choice(), None);
    }
}

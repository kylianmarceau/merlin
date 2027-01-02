//! Quitting, and the app menu's "Warn Before Quitting".

use std::cell::{OnceCell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, NSObject, Sel};
use objc2::{ClassType, class, msg_send, sel};

/// Quits, as the app menu's own item does, once whatever is running now has
/// returned: closing the windows comes back to the shell.
pub fn quit() {
    // SAFETY: NSApplication's own action, sent from the run loop.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let nothing: *mut AnyObject = std::ptr::null_mut();
        let () = msg_send![app, performSelector: sel!(terminate:), withObject: nothing, afterDelay: 0.0f64];
    }
}

/// What the app menu's switch says, and what pressing it does.
struct Switch {
    is_on: Box<dyn Fn() -> bool>,
    flip: Box<dyn Fn()>,
}

thread_local! {
    static SWITCH: RefCell<Option<Switch>> = const { RefCell::new(None) };
    /// Menu items don't keep their target.
    static TARGET: OnceCell<Retained<AnyObject>> = const { OnceCell::new() };
}

extern "C" fn flip(_: &AnyObject, _: Sel, _: *mut AnyObject) {
    SWITCH.with_borrow(|switch| {
        if let Some(switch) = switch
            && std::panic::catch_unwind(std::panic::AssertUnwindSafe(&switch.flip)).is_err()
        {
            log::error!("switching the warning before quitting panicked");
        }
    });
}

/// AppKit asks as the menu opens whether the item can be pressed; it gets
/// its tick then.
extern "C" fn validate(_: &AnyObject, _: Sel, item: *mut AnyObject) -> Bool {
    SWITCH.with_borrow(|switch| {
        let on = switch
            .as_ref()
            .is_some_and(|switch| std::panic::catch_unwind(std::panic::AssertUnwindSafe(&switch.is_on)).unwrap_or(false));
        if !item.is_null() {
            // SAFETY: The menu item AppKit asks about.
            unsafe { msg_send![item, setState: isize::from(on)] }
        }
        Bool::YES
    })
}

fn target_class() -> &'static AnyClass {
    match ClassBuilder::new(c"MerlinQuitSwitch", NSObject::class()) {
        Some(mut builder) => {
            // SAFETY: The functions have the signatures of
            // `-(void)merlinWarnBeforeQuitting:(id)` and
            // `-(BOOL)validateMenuItem:(NSMenuItem*)`.
            unsafe {
                builder.add_method(sel!(merlinWarnBeforeQuitting:), flip as extern "C" fn(_, _, _));
                builder.add_method(sel!(validateMenuItem:), validate as extern "C" fn(_, _, _) -> Bool);
            }
            builder.register()
        }
        None => AnyClass::get(c"MerlinQuitSwitch").expect("MerlinQuitSwitch is registered"),
    }
}

/// Makes the app menu's "Warn Before Quitting" say and switch what Merlin
/// does. It was Chromium's, whose own warning is off from now on: true if it
/// was on.
pub fn adopt_switch(is_on: impl Fn() -> bool + 'static, flip: impl Fn() + 'static) -> bool {
    let theirs = sel!(toggleConfirmToQuit:);
    // SAFETY: Plain AppKit calls on the app's own menu, on the main thread.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let bar: *mut AnyObject = msg_send![app, mainMenu];
        if bar.is_null() || {
            let count: isize = msg_send![bar, numberOfItems];
            count
        } == 0
        {
            return false;
        }
        let first: *mut AnyObject = msg_send![bar, itemAtIndex: 0isize];
        let menu: *mut AnyObject = msg_send![first, submenu];
        if menu.is_null() {
            return false;
        }
        let count: isize = msg_send![menu, numberOfItems];
        let item = (0..count).map(|index| -> *mut AnyObject { msg_send![menu, itemAtIndex: index] }).find(|item| {
            let action: Option<Sel> = msg_send![*item, action];
            action == Some(theirs)
        });
        let Some(item) = item else {
            log::warn!("the app menu has no warning before quitting");
            return false;
        };
        let owner: *mut AnyObject = msg_send![item, target];
        // Their check gives the item its name, and a tick when theirs is on.
        let checked = || -> bool {
            let _: Bool = msg_send![owner, validateUserInterfaceItem: item];
            let state: isize = msg_send![item, state];
            state == 1
        };
        let answers: Bool =
            if owner.is_null() { Bool::NO } else { msg_send![owner, respondsToSelector: sel!(validateUserInterfaceItem:)] };
        let was_on = answers.as_bool() && checked();
        if was_on {
            let () = msg_send![owner, toggleConfirmToQuit: item];
            if checked() {
                // It is managed for this Mac: theirs asks, as it has to.
                return false;
            }
        }
        SWITCH.with_borrow_mut(|switch| *switch = Some(Switch { is_on: Box::new(is_on), flip: Box::new(flip) }));
        TARGET.with(|target| {
            let target = target.get_or_init(|| msg_send![target_class(), new]);
            let () = msg_send![item, setTarget: &**target];
            let () = msg_send![item, setAction: sel!(merlinWarnBeforeQuitting:)];
        });
        was_on
    }
}

//! What becomes of a panic in a handler.
//!
//! The platform calls into GPUI from C functions, which a panic can't cross:
//! it ends the process. An app that would rather carry on installs
//! [`on_handler_panic`]. Input and tasks on that thread then stop at the
//! panic, what they had taken out of the [`App`](crate::App) is put back, and
//! the handler is given the panic to recover from.

use std::{
    any::Any,
    cell::RefCell,
    panic::{AssertUnwindSafe, catch_unwind},
    rc::Rc,
};

type PanicHandler = Rc<dyn Fn(Box<dyn Any + Send>)>;

thread_local! {
    static ON_PANIC: RefCell<Option<PanicHandler>> = const { RefCell::new(None) };
}

/// Gives this thread's panics in input handlers and tasks to `handler`
/// instead of ending the process. The app isn't borrowed when it is called.
pub fn on_handler_panic(handler: impl Fn(Box<dyn Any + Send>) + 'static) {
    ON_PANIC.with_borrow_mut(|slot| *slot = Some(Rc::new(handler)));
}

/// Runs `work`, giving a panic in it to the handler [`on_handler_panic`]
/// installed and returning `None`. Without one the panic carries on.
///
/// Call it with the app not borrowed: the next borrow is what puts an
/// interrupted update right.
pub fn contain_panic<R>(work: impl FnOnce() -> R) -> Option<R> {
    let handler = ON_PANIC.try_with(|slot| slot.borrow().clone()).ok().flatten();
    let Some(handler) = handler else {
        return Some(work());
    };
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(result) => Some(result),
        Err(payload) => {
            handler(payload);
            None
        }
    }
}

//! The first-run film (`WelcomeFilmView`, through `shell/native`): the
//! falcon's flight, its score, and the keys that move on from it.

use std::ffi::{CStr, c_char, c_void};
use std::ptr::NonNull;

type OnEvent = extern "C" fn(*mut c_void, *const c_char);

unsafe extern "C" {
    fn merlin_film_new(context: *mut c_void, event: OnEvent) -> *mut c_void;
    fn merlin_film_set(film: *mut c_void, in_view: bool, sound: bool);
    fn merlin_film_release(film: *mut c_void);
}

/// What the film says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilmEvent {
    /// It played to its end (or a key ended it).
    Finished,
    /// Escape, Space, Down or Page Down: on to setup.
    Continue,
    /// M: the score on or off.
    ToggleMute,
}

type Handler = Box<dyn Fn(FilmEvent)>;

extern "C" fn heard(context: *mut c_void, name: *const c_char) {
    // SAFETY: `context` is the handler `Film::new` boxed, alive until the
    // film is released (which silences these first); `name` lives for the call.
    let (handler, name) = unsafe { (&*context.cast::<Handler>(), CStr::from_ptr(name).to_string_lossy()) };
    let event = match name.as_ref() {
        "finished" => FilmEvent::Finished,
        "continue" => FilmEvent::Continue,
        "toggleMute" => FilmEvent::ToggleMute,
        _ => return,
    };
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handler(event)));
}

/// A film view, hosted in a GPUI window with [`Film::native_view`].
pub struct Film {
    view: NonNull<c_void>,
    handler: *mut Handler,
}

impl std::fmt::Debug for Film {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Film").finish_non_exhaustive()
    }
}

impl Film {
    /// A film whose events go to `on_event`, on the main thread.
    pub fn new(on_event: impl Fn(FilmEvent) + 'static) -> Self {
        let handler: *mut Handler = Box::into_raw(Box::new(Box::new(on_event)));
        // SAFETY: Returns a retained NSView, released in `drop`; `heard`
        // matches the callback type and `handler` outlives the view's events.
        let view = unsafe { merlin_film_new(handler.cast(), heard) };
        Self { view: NonNull::new(view).expect("a film view"), handler }
    }

    /// Plays while it shows; the score sounds when `sound`.
    pub fn set(&self, in_view: bool, sound: bool) {
        // SAFETY: The view is alive while `self` is.
        unsafe { merlin_film_set(self.view.as_ptr(), in_view, sound) };
    }

    /// The film in a GPUI window, beneath its content; GPUI decides its frame.
    pub fn native_view(&self, window: &mut gpui::Window, cx: &mut gpui::App) -> anyhow::Result<gpui::NativeView> {
        // SAFETY: A live NSView in no other hierarchy yet: only this call
        // places it, once, for the window that owns `self`.
        unsafe { gpui::NativeView::new(self.view, window, cx) }
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        // SAFETY: Silences the view's events, then balances the retain
        // `merlin_film_new` handed over; no event reaches `handler` after.
        unsafe { merlin_film_release(self.view.as_ptr()) };
        // SAFETY: Made by `Box::into_raw` in `new`, freed once, here.
        drop(unsafe { Box::from_raw(self.handler) });
    }
}

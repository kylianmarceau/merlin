//! Own the private, local WebKit view used only during first run.
use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr::NonNull;

type Listener = Box<dyn Fn(&str)>;

unsafe extern "C" {
    fn merlin_onboarding_new(context: *mut c_void, listener: extern "C" fn(*mut c_void, *const c_char)) -> *mut c_void;
    fn merlin_onboarding_reply(view: *mut c_void, json: *const c_char);
    fn merlin_onboarding_close(view: *mut c_void);
}

extern "C" fn heard(context: *mut c_void, json: *const c_char) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // SAFETY: SetupBridge invokes this synchronously on the main thread with
        // a valid C string and our boxed callback, disabled before it is freed.
        let (listener, body) = unsafe { (&*context.cast::<Listener>(), CStr::from_ptr(json)) };
        if let Ok(body) = body.to_str() {
            listener(body);
        }
    }));
}

pub struct Onboarding {
    view: NonNull<c_void>,
    // The thin pointer passed to Swift must stay stable even when Self moves.
    _listener: Box<Listener>,
}

impl std::fmt::Debug for Onboarding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Onboarding").field("view", &self.view).finish_non_exhaustive()
    }
}

impl Onboarding {
    pub fn new(
        window: &mut gpui::Window,
        cx: &mut gpui::App,
        listen: impl Fn(&str) + 'static,
    ) -> anyhow::Result<(Self, gpui::NativeView)> {
        let listener: Box<Listener> = Box::new(Box::new(listen));
        let context = std::ptr::from_ref::<Listener>(&listener).cast_mut().cast();
        // SAFETY: The callback outlives the retained view until close in Drop.
        let view = unsafe { merlin_onboarding_new(context, heard) };
        let view = NonNull::new(view).ok_or_else(|| anyhow::anyhow!("Missing onboarding resources"))?;
        let owner = Self { view, _listener: listener };
        // SAFETY: A retained NSView, attached once to this window.
        let native = unsafe { gpui::NativeView::new(view, window, cx) }?;
        Ok((owner, native))
    }

    pub fn reply(&self, value: &serde_json::Value) {
        if let Ok(body) = CString::new(value.to_string()) {
            // SAFETY: Both the view and JSON string outlive the call.
            unsafe { merlin_onboarding_reply(self.view.as_ptr(), body.as_ptr()) };
        }
    }
}

impl Drop for Onboarding {
    fn drop(&mut self) {
        // SAFETY: Disable the listener and balance the single retain from new.
        unsafe { merlin_onboarding_close(self.view.as_ptr()) };
    }
}

//! One window's client of the engine (`protocol.ts`, `EngineClient`).
//!
//! Calls are answered at once. Requests are acknowledged at once and settle
//! when a `reply` event with their request ID arrives, or fail after their
//! timeout; the owner feeds events to [`EngineClient::receive`] and calls
//! [`EngineClient::expire`] when [`EngineClient::next_deadline`] passes.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::calls::{Call, Request};
use crate::events::EngineEvent;
use crate::validate::{Answer, ProtocolError, decode_call_reply, decode_reply, decode_request_value};

/// How the client reaches Chromium: `MerlinEngineAPI.call`.
pub trait Transport {
    /// Chromium's reply, as JSON.
    fn call(&self, window_id: &str, method: &str, args: &str) -> Result<String, ProtocolError>;
}

/// Windows share one bridge.
impl<T: Transport + ?Sized> Transport for std::rc::Rc<T> {
    fn call(&self, window_id: &str, method: &str, args: &str) -> Result<String, ProtocolError> {
        (**self).call(window_id, method, args)
    }
}

/// What a request's caller hears once.
pub type Settle = Box<dyn FnOnce(Result<Answer, ProtocolError>)>;

struct Pending {
    method: String,
    deadline: Instant,
    settle: Settle,
}

/// How long a request waits for its reply by default.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// How long Chromium may take to delete a space's data (`spaces.deleteData`).
pub const DELETE_DATA_TIMEOUT: Duration = Duration::from_secs(600);

/// Fetching a filter list somebody added by its address, and reading it.
pub const ADD_LIST_TIMEOUT: Duration = Duration::from_secs(60);
/// A system picker (the downloads folder) stays open until the person chooses.
pub const PICKER_TIMEOUT: Duration = Duration::from_secs(600);
/// Clearing browsing data from Chromium and WebKit together.
pub const CLEAR_DATA_TIMEOUT: Duration = Duration::from_secs(300);

static REQUESTS: AtomicU64 = AtomicU64::new(0);

/// `r<milliseconds>-<counter>`, both base 36, as the React shell made them.
fn request_id() -> String {
    fn base36(mut n: u64) -> String {
        let mut digits = Vec::new();
        loop {
            digits.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
            n /= 36;
            if n == 0 {
                break;
            }
        }
        digits.reverse();
        String::from_utf8(digits).unwrap_or_default()
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    format!("r{}-{}", base36(now), base36(REQUESTS.fetch_add(1, Ordering::Relaxed) + 1))
}

/// A window's calls and pending requests.
pub struct EngineClient<T: Transport> {
    window_id: String,
    transport: T,
    pending: RefCell<HashMap<String, Pending>>,
    sent: Cell<u64>,
}

impl<T: Transport> fmt::Debug for EngineClient<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EngineClient").field("window_id", &self.window_id).field("pending", &self.pending.borrow().len()).finish()
    }
}

impl<T: Transport> EngineClient<T> {
    /// A client for `window_id`, which the native host must supply.
    pub fn new(window_id: impl Into<String>, transport: T) -> Self {
        let window_id = window_id.into();
        assert!(!window_id.is_empty(), "The native host must supply a window ID");
        Self { window_id, transport, pending: RefCell::default(), sent: Cell::new(0) }
    }

    /// The window this client speaks for.
    pub fn window_id(&self) -> &str {
        &self.window_id
    }

    /// The transport, for tests.
    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// How many calls and requests this client has sent.
    pub fn sent(&self) -> u64 {
        self.sent.get()
    }

    /// Makes a call and checks its answer.
    pub fn call(&self, call: &Call) -> Result<Answer, ProtocolError> {
        let (method, args) = call.encode();
        self.sent.set(self.sent.get() + 1);
        let raw = self.transport.call(&self.window_id, &method, &args)?;
        decode_call_reply(&method, &raw, &self.window_id)
    }

    /// Makes a call whose answer is only an acknowledgement, logging a failure.
    pub fn send(&self, call: Call) {
        if let Err(error) = self.call(&call) {
            log::warn!("{}: {error}", call.method());
        }
    }

    /// Sends a request; `settle` hears its answer once. Returns its ID.
    pub fn request(&self, request: &Request, timeout: Duration, now: Instant, settle: Settle) -> String {
        let id = request_id();
        let (method, args) = request.encode(&id);
        self.pending.borrow_mut().insert(id.clone(), Pending { method: method.clone(), deadline: now + timeout, settle });
        self.sent.set(self.sent.get() + 1);
        let acknowledged = self.transport.call(&self.window_id, &method, &args).and_then(|raw| decode_reply(&raw));
        if let Err(error) = acknowledged {
            self.finish(&id, Err(error));
        }
        id
    }

    fn finish(&self, id: &str, result: Result<Answer, ProtocolError>) {
        // Settling may make another request, so the table isn't borrowed then.
        let pending = self.pending.borrow_mut().remove(id);
        if let Some(pending) = pending {
            (pending.settle)(result);
        }
    }

    /// Settles the request a reply answers. True when the event was a reply
    /// for this window, which ordinary subscribers never see.
    pub fn receive(&self, event: &EngineEvent) -> bool {
        let EngineEvent::Reply { window_id, request_id, ok, value, error } = event else { return false };
        if window_id != &self.window_id {
            return true;
        }
        let method = match self.pending.borrow().get(request_id) {
            Some(pending) => pending.method.clone(),
            None => return true,
        };
        let result = if *ok {
            decode_request_value(&method, value.clone().unwrap_or(serde_json::Value::Null))
        } else {
            Err(ProtocolError(error.clone().filter(|e| !e.is_empty()).unwrap_or_else(|| "Browser operation failed".into())))
        };
        self.finish(request_id, result);
        true
    }

    /// Fails every request whose time is up.
    pub fn expire(&self, now: Instant) {
        let late: Vec<String> =
            self.pending.borrow().iter().filter(|(_, pending)| pending.deadline <= now).map(|(id, _)| id.clone()).collect();
        for id in late {
            self.finish(&id, Err(ProtocolError("The browser did not answer in time".into())));
        }
    }

    /// When the next request times out.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.pending.borrow().values().map(|pending| pending.deadline).min()
    }

    /// How many requests wait for replies.
    pub fn pending(&self) -> usize {
        self.pending.borrow().len()
    }
}

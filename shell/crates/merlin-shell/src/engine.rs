//! A window's line to Chromium: calls answered at once, and requests that
//! settle as futures when their reply event arrives or their time runs out
//! (`platform/engine.ts`).

#![allow(dead_code, reason = "the window's views call the rest as phase 3 ports them")]

use std::cell::RefCell;
use std::future::Future;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use gpui::{App, Task};
use merlin_protocol::validate::{Answer, ProtocolError};
use merlin_protocol::{Call, EngineClient, EngineEvent, Request, Transport};

/// `MerlinEngineAPI.call`, through the ABI.
#[derive(Clone, Copy, Debug, Default)]
pub struct AbiTransport;

impl Transport for AbiTransport {
    fn call(&self, window_id: &str, method: &str, args: &str) -> Result<String, ProtocolError> {
        let engine = merlin_abi::engine().ok_or_else(|| ProtocolError("The browser engine isn't running".into()))?;
        engine.call(window_id, method, args).map_err(|error| ProtocolError(error.to_string()))
    }
}

/// One window's engine client.
pub struct Engine {
    client: EngineClient<AbiTransport>,
    /// Wakes when the next request's time is up.
    expiry: RefCell<Option<(Instant, Task<()>)>>,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine").field("client", &self.client).finish_non_exhaustive()
    }
}

impl Engine {
    pub fn new(window_id: impl Into<String>) -> Rc<Self> {
        Rc::new(Self { client: EngineClient::new(window_id, AbiTransport), expiry: RefCell::default() })
    }

    pub fn window_id(&self) -> &str {
        self.client.window_id()
    }

    /// Makes a call and returns its checked answer.
    pub fn call(&self, call: &Call) -> Result<Answer, ProtocolError> {
        self.client.call(call)
    }

    /// Makes a call whose answer is only an acknowledgement, logging a failure.
    pub fn send(&self, call: Call) {
        self.client.send(call);
    }

    /// Sends a request with the default 30-second timeout.
    pub fn request(
        self: &Rc<Self>,
        request: &Request,
        cx: &mut App,
    ) -> impl Future<Output = Result<Answer, ProtocolError>> + use<> {
        self.request_within(request, merlin_protocol::client::REQUEST_TIMEOUT, cx)
    }

    /// Sends a request that fails after `timeout` without a reply.
    pub fn request_within(
        self: &Rc<Self>,
        request: &Request,
        timeout: Duration,
        cx: &mut App,
    ) -> impl Future<Output = Result<Answer, ProtocolError>> + use<> {
        let (settle, settled) = futures::channel::oneshot::channel();
        self.client.request(
            request,
            timeout,
            Instant::now(),
            Box::new(move |result| {
                let _ = settle.send(result);
            }),
        );
        self.watch_deadline(cx);
        async move { settled.await.unwrap_or_else(|_| Err(ProtocolError("The window closed before the browser answered".into()))) }
    }

    /// Settles the request a reply answers. True when the event was a reply
    /// for this window, which ordinary handlers never see.
    pub fn receive(&self, event: &EngineEvent) -> bool {
        self.client.receive(event)
    }

    /// Keeps a timer for the earliest pending deadline.
    fn watch_deadline(self: &Rc<Self>, cx: &mut App) {
        let Some(deadline) = self.client.next_deadline() else {
            self.expiry.borrow_mut().take();
            return;
        };
        if self.expiry.borrow().as_ref().is_some_and(|(at, _)| *at <= deadline) {
            return;
        }
        let engine: Weak<Self> = Rc::downgrade(self);
        let wait = deadline.saturating_duration_since(Instant::now());
        let task = cx.spawn(async move |cx| {
            cx.background_executor().timer(wait).await;
            let Some(engine) = engine.upgrade() else { return };
            engine.expiry.borrow_mut().take();
            engine.client.expire(Instant::now());
            cx.update(|cx| engine.watch_deadline(cx));
        });
        *self.expiry.borrow_mut() = Some((deadline, task));
    }
}

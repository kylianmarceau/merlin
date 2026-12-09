//! The engine bridge's types: snapshots, events, calls and requests, and the
//! generated vocabulary. A port of `packages/engine/src/protocol.ts`.

pub mod calls;
pub mod client;
pub mod events;
pub mod types;
pub mod validate;
pub mod vocabulary;

pub use calls::{Call, Request};
pub use client::{EngineClient, Transport};
pub use events::EngineEvent;
pub use types::*;
pub use validate::{Answer, ProtocolError};

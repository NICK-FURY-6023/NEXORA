//! Node event subsystem: wire payloads, broadcasting, and lifecycle hooks.

pub mod dispatcher;
pub mod handler;
pub mod types;

pub use dispatcher::EventDispatcher;
pub use handler::{EventHandler, PluginEventHandler};
pub use types::{EventPayload, OutboundEvent, TrackEndReason, EVENT_CHANNEL_CAPACITY};

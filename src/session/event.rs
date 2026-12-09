//! Session-facing view of the node event subsystem.
//!
//! The canonical definitions live in [`crate::events`]; this module re-exports
//! them so session-scoped code can refer to them by their session path.

pub use crate::events::{
    EventDispatcher, EventPayload, OutboundEvent, TrackEndReason, EVENT_CHANNEL_CAPACITY,
};

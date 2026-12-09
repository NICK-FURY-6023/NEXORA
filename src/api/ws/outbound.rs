//! Outbound WebSocket frames.

use serde::Serialize;

use crate::{
    manager::stats::{StatsPayload, StatsSnapshot},
    session::event::OutboundEvent,
};

/// Ready frame sent after identification.
#[derive(Debug, Clone, Serialize)]
pub struct ReadyFrame {
    /// Operation name.
    pub op: &'static str,
    /// Whether an existing session was resumed.
    pub resumed: bool,
    /// Session identifier.
    #[serde(rename = "sessionId")]
    pub session_id: String,
}

/// Periodic statistics frame.
#[derive(Debug, Clone, Serialize)]
pub struct StatsFrame {
    /// Operation name.
    pub op: &'static str,
    /// Statistics payload.
    #[serde(flatten)]
    pub stats: StatsPayload,
}

/// Serialize a ready frame.
#[must_use]
pub fn ready(session_id: impl Into<String>, resumed: bool) -> ReadyFrame {
    ReadyFrame {
        op: "ready",
        resumed,
        session_id: session_id.into(),
    }
}

/// Serialize a stats frame.
#[must_use]
pub fn stats(stats: StatsSnapshot) -> StatsFrame {
    StatsFrame {
        op: "stats",
        stats: stats.payload(),
    }
}

/// Convert an internal event into its wire JSON.
///
/// # Errors
///
/// Returns an error when the event cannot be serialized.
pub fn serialize_event(event: &OutboundEvent) -> serde_json::Result<String> {
    serde_json::to_string(event)
}

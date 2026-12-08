//! Outbound Lavalink event protocol and broadcasting.

use std::sync::Arc;

use serde::Serialize;
use tokio::sync::broadcast;

use super::{
    filters::Filters,
    player::PlayerState,
    track::Track,
};

/// Maximum number of queued events per WebSocket client.
pub const EVENT_CHANNEL_CAPACITY: usize = 512;

/// Track end reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TrackEndReason {
    /// Track reached its natural end.
    Finished,
    /// Track failed to load.
    LoadFailed,
    /// Playback was stopped by a client.
    Stopped,
    /// Track was replaced by another.
    Replaced,
    /// Player was destroyed.
    Cleanup,
}

/// Event payload discriminated by `type`.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum EventPayload {
    /// A track started playing.
    TrackStartEvent {
        /// Guild identifier.
        guild_id: u64,
        /// Track that started.
        track: Track,
    },
    /// A track stopped playing.
    TrackEndEvent {
        /// Guild identifier.
        guild_id: u64,
        /// End reason.
        reason: TrackEndReason,
    },
    /// A track could not be played.
    TrackExceptionEvent {
        /// Guild identifier.
        guild_id: u64,
        /// Track that failed.
        track: Track,
        /// Exception details.
        exception: crate::util::LavalinkException,
    },
    /// A track stopped making progress.
    TrackStuckEvent {
        /// Guild identifier.
        guild_id: u64,
        /// Stall threshold in milliseconds.
        threshold_ms: u64,
    },
    /// Discord's voice WebSocket closed.
    WebSocketClosedEvent {
        /// Guild identifier.
        guild_id: u64,
        /// WebSocket close code.
        code: u16,
        /// Close reason.
        reason: String,
        /// Whether the remote peer initiated the close.
        by_remote: bool,
    },
    /// A player was destroyed.
    PlayerKillEvent {
        /// Guild identifier.
        guild_id: u64,
    },
    /// Player state changed.
    PlayerUpdate {
        /// Guild identifier.
        guild_id: u64,
        /// Current player state.
        state: PlayerState,
        /// Current filters.
        filters: Filters,
    },
}

/// A complete outbound event frame.
#[derive(Debug, Clone)]
pub struct OutboundEvent {
    /// Event payload.
    pub payload: EventPayload,
}

impl OutboundEvent {
    /// Wrap an event payload.
    #[must_use]
    pub fn new(payload: EventPayload) -> Self {
        Self { payload }
    }
}

impl Serialize for OutboundEvent {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(None)?;
        match &self.payload {
            EventPayload::TrackStartEvent {
                guild_id,
                track,
            } => {
                map.serialize_entry("op", "event")?;
                map.serialize_entry("type", "TrackStartEvent")?;
                map.serialize_entry("guildId", guild_id)?;
                map.serialize_entry("track", track)?;
            }
            EventPayload::TrackEndEvent { guild_id, reason } => {
                map.serialize_entry("op", "event")?;
                map.serialize_entry("type", "TrackEndEvent")?;
                map.serialize_entry("guildId", guild_id)?;
                map.serialize_entry("reason", reason)?;
            }
            EventPayload::TrackExceptionEvent {
                guild_id,
                track,
                exception,
            } => {
                map.serialize_entry("op", "event")?;
                map.serialize_entry("type", "TrackExceptionEvent")?;
                map.serialize_entry("guildId", guild_id)?;
                map.serialize_entry("track", track)?;
                map.serialize_entry("exception", exception)?;
            }
            EventPayload::TrackStuckEvent {
                guild_id,
                threshold_ms,
            } => {
                map.serialize_entry("op", "event")?;
                map.serialize_entry("type", "TrackStuckEvent")?;
                map.serialize_entry("guildId", guild_id)?;
                map.serialize_entry("thresholdMs", threshold_ms)?;
            }
            EventPayload::WebSocketClosedEvent {
                guild_id,
                code,
                reason,
                by_remote,
            } => {
                map.serialize_entry("op", "event")?;
                map.serialize_entry("type", "WebSocketClosedEvent")?;
                map.serialize_entry("guildId", guild_id)?;
                map.serialize_entry("code", code)?;
                map.serialize_entry("reason", reason)?;
                map.serialize_entry("byRemote", by_remote)?;
            }
            EventPayload::PlayerKillEvent { guild_id } => {
                map.serialize_entry("op", "event")?;
                map.serialize_entry("type", "PlayerKillEvent")?;
                map.serialize_entry("guildId", guild_id)?;
            }
            EventPayload::PlayerUpdate {
                guild_id,
                state,
                filters,
            } => {
                map.serialize_entry("op", "playerUpdate")?;
                map.serialize_entry("guildId", guild_id)?;
                map.serialize_entry("state", state)?;
                map.serialize_entry("filters", filters)?;
            }
        }
        map.end()
    }
}

/// Broadcasts events to connected clients.
#[derive(Debug, Clone)]
pub struct EventDispatcher {
    sender: broadcast::Sender<Arc<OutboundEvent>>,
}

impl EventDispatcher {
    /// Create a dispatcher.
    #[must_use]
    pub fn new() -> Self {
        let (sender, _) = broadcast::channel(EVENT_CHANNEL_CAPACITY);
        Self { sender }
    }

    /// Publish an event.
    pub fn publish(&self, payload: EventPayload) {
        let _ = self.sender.send(Arc::new(OutboundEvent::new(payload)));
    }

    /// Subscribe to events.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<Arc<OutboundEvent>> {
        self.sender.subscribe()
    }

    /// Number of connected event receivers.
    #[must_use]
    pub fn receiver_count(&self) -> usize {
        self.sender.receiver_count()
    }
}

impl Default for EventDispatcher {
    fn default() -> Self {
        Self::new()
    }
}


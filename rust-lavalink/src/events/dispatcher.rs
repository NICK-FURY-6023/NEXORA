//! Event dispatcher: broadcast events to WebSocket clients.

use crate::error::Result;
use dashmap::DashMap;
use std::sync::Arc;
use tokio::sync::broadcast;
use tokio::sync::RwLock;

/// Event dispatcher manages broadcast channels for events.
#[derive(Debug, Clone)]
pub struct EventDispatcher {
    channels: Arc<DashMap<String, broadcast::Sender<serde_json::Value>>>,
}

impl EventDispatcher {
    /// Create a new event dispatcher.
    pub fn new() -> Self {
        Self {
            channels: Arc::new(DashMap::new()),
        }
    }

    /// Subscribe to events for a guild.
    pub fn subscribe(&self, guild_id: &str) -> broadcast::Receiver<serde_json::Value> {
        let channel = self
            .channels
            .entry(guild_id.to_string())
            .or_insert_with(|| broadcast::channel(1000).0);
        channel.subscribe()
    }

    /// Dispatch an event to a guild's subscribers.
    pub fn dispatch(&self, guild_id: &str, event: serde_json::Value) -> Result<usize> {
        if let Some(channel) = self.channels.get(guild_id) {
            let _ = channel.send(event);
            return Ok(1);
        }
        Ok(0)
    }

    /// Dispatch a TrackStartEvent.
    pub fn dispatch_track_start(
        &self,
        guild_id: &str,
        track: serde_json::Value,
    ) -> Result<usize> {
        let event = crate::events::types::TrackStartEvent { track };
        let value = serde_json::to_value(&event).unwrap();
        self.dispatch(guild_id, value)
    }

    /// Dispatch a TrackEndEvent.
    pub fn dispatch_track_end(
        &self,
        guild_id: &str,
        track: serde_json::Value,
        reason: crate::events::types::TrackEndReason,
    ) -> Result<usize> {
        let event = crate::events::types::TrackEndEvent { track, reason };
        let value = serde_json::to_value(&event).unwrap();
        self.dispatch(guild_id, value)
    }

    /// Dispatch a TrackExceptionEvent.
    pub fn dispatch_track_exception(
        &self,
        guild_id: &str,
        track: serde_json::Value,
        message: String,
        severity: crate::events::types::ExceptionSeverity,
    ) -> Result<usize> {
        let event = crate::events::types::TrackExceptionEvent {
            track,
            exception: crate::events::types::ExceptionDetail {
                message,
                severity,
            },
        };
        let value = serde_json::to_value(&event).unwrap();
        self.dispatch(guild_id, value)
    }

    /// Dispatch a TrackStuckEvent.
    pub fn dispatch_track_stuck(&self, guild_id: &str, threshold_ms: u32) -> Result<usize> {
        let event = crate::events::types::TrackStuckEvent { threshold_ms };
        let value = serde_json::to_value(&event).unwrap();
        self.dispatch(guild_id, value)
    }

    /// Dispatch a WebSocketClosedEvent.
    pub fn dispatch_websocket_closed(
        &self,
        guild_id: &str,
        code: u32,
        reason: String,
        by_remote: bool,
    ) -> Result<usize> {
        let event = crate::events::types::WebSocketClosedEvent {
            code,
            reason,
            by_remote,
        };
        let value = serde_json::to_value(&event).unwrap();
        self.dispatch(guild_id, value)
    }

    /// Dispatch a PlayerKillEvent.
    pub fn dispatch_player_kill(&self, guild_id: &str) -> Result<usize> {
        let event = crate::events::types::PlayerKillEvent {};
        let value = serde_json::to_value(&event).unwrap();
        self.dispatch(guild_id, value)
    }

    /// Remove a guild channel.
    pub fn remove_guild(&self, guild_id: &str) {
        self.channels.remove(guild_id);
    }
}

impl Default for EventDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dispatcher_create() {
        let dispatcher = EventDispatcher::new();
        let _rx = dispatcher.subscribe("guild1");
    }

    #[test]
    fn test_dispatch_track_start() {
        let dispatcher = EventDispatcher::new();
        let _rx = dispatcher.subscribe("guild1");

        let result = dispatcher.dispatch_track_start(
            "guild1",
            serde_json::json!({"encoded": "abc"}),
        );
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 1); // One subscriber
    }

    #[test]
    fn test_dispatch_to_no_subscribers() {
        let dispatcher = EventDispatcher::new();
        let result = dispatcher.dispatch_track_start("nonexistent", serde_json::json!({}));
        assert_eq!(result.unwrap(), 0);
    }

    #[test]
    fn test_multiple_subscribers() {
        let dispatcher = EventDispatcher::new();
        let _rx1 = dispatcher.subscribe("guild1");
        let _rx2 = dispatcher.subscribe("guild1");

        let result = dispatcher.dispatch_track_start("guild1", serde_json::json!({}));
        assert_eq!(result.unwrap(), 2);
    }
}
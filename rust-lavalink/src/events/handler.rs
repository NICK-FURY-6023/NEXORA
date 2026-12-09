//! Event handlers: track_end, track_start, track_exception, track_stuck, etc.

use crate::events::types::*;
use crate::error::Result;

/// Event handler trait.
#[async_trait::async_trait]
pub trait EventHandler: Send + Sync {
    /// Handle a track start event.
    async fn on_track_start(&self, event: &TrackStartEvent) -> Result<()>;

    /// Handle a track end event.
    async fn on_track_end(&self, event: &TrackEndEvent) -> Result<()>;

    /// Handle a track exception event.
    async fn on_track_exception(&self, event: &TrackExceptionEvent) -> Result<()>;

    /// Handle a track stuck event.
    async fn on_track_stuck(&self, event: &TrackStuckEvent) -> Result<()>;

    /// Handle a WebSocket closed event.
    async fn on_websocket_closed(&self, event: &WebSocketClosedEvent) -> Result<()>;

    /// Handle a player kill event.
    async fn on_player_kill(&self, event: &PlayerKillEvent) -> Result<()>;
}

/// Default event handler that does nothing.
pub struct DefaultEventHandler;

#[async_trait::async_trait]
impl EventHandler for DefaultEventHandler {
    async fn on_track_start(&self, _event: &TrackStartEvent) -> Result<()> {
        Ok(())
    }

    async fn on_track_end(&self, _event: &TrackEndEvent) -> Result<()> {
        Ok(())
    }

    async fn on_track_exception(&self, _event: &TrackExceptionEvent) -> Result<()> {
        Ok(())
    }

    async fn on_track_stuck(&self, _event: &TrackStuckEvent) -> Result<()> {
        Ok(())
    }

    async fn on_websocket_closed(&self, _event: &WebSocketClosedEvent) -> Result<()> {
        Ok(())
    }

    async fn on_player_kill(&self, _event: &PlayerKillEvent) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_default_handler() {
        let handler = DefaultEventHandler;

        handler
            .on_track_start(&TrackStartEvent {
                track: serde_json::json!({}),
            })
            .await
            .unwrap();

        handler
            .on_track_end(&TrackEndEvent {
                track: serde_json::json!({}),
                reason: TrackEndReason::Finished,
            })
            .await
            .unwrap();

        handler
            .on_track_exception(&TrackExceptionEvent {
                track: serde_json::json!({}),
                exception: ExceptionDetail {
                    message: "test".to_string(),
                    severity: ExceptionSeverity::Common,
                },
            })
            .await
            .unwrap();

        handler
            .on_track_stuck(&TrackStuckEvent { threshold_ms: 2000 })
            .await
            .unwrap();

        handler
            .on_websocket_closed(&WebSocketClosedEvent {
                code: 4015,
                reason: "test".to_string(),
                by_remote: true,
            })
            .await
            .unwrap();

        handler
            .on_player_kill(&PlayerKillEvent {})
            .await
            .unwrap();
    }
}
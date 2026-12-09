//! Node lifecycle event handlers.
//!
//! Handlers observe the events the node publishes. The built-in handler
//! forwards them to the plugin system so plugins can react to track and player
//! lifecycle transitions without polling the node.

use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    plugin::api::{PluginEvent, PluginManager},
    session::{player::PlayerState, track::Track},
    util::LavalinkException,
};

use super::types::{EventPayload, OutboundEvent, TrackEndReason};

/// Receives node lifecycle events.
///
/// Every hook has a default no-op implementation so handlers only override
/// what they care about.
#[async_trait]
pub trait EventHandler: Send + Sync {
    /// The node finished starting up.
    async fn on_server_started(&self) -> anyhow::Result<()> {
        Ok(())
    }

    /// The node is shutting down.
    async fn on_server_stopped(&self) -> anyhow::Result<()> {
        Ok(())
    }

    /// A track started playing.
    async fn on_track_start(&self, _guild_id: u64, _track: &Track) -> anyhow::Result<()> {
        Ok(())
    }

    /// A track stopped playing.
    async fn on_track_end(
        &self,
        _guild_id: u64,
        _track: &Track,
        _reason: TrackEndReason,
    ) -> anyhow::Result<()> {
        Ok(())
    }

    /// A track could not be played.
    async fn on_track_exception(
        &self,
        _guild_id: u64,
        _track: &Track,
        _exception: &LavalinkException,
    ) -> anyhow::Result<()> {
        Ok(())
    }

    /// A track stopped making progress.
    async fn on_track_stuck(
        &self,
        _guild_id: u64,
        _track: &Track,
        _threshold_ms: u64,
    ) -> anyhow::Result<()> {
        Ok(())
    }

    /// A player's state changed.
    async fn on_player_update(&self, _guild_id: u64, _state: &PlayerState) -> anyhow::Result<()> {
        Ok(())
    }

    /// A player was destroyed.
    async fn on_player_destroyed(&self, _guild_id: u64) -> anyhow::Result<()> {
        Ok(())
    }

    /// The Discord voice gateway for a guild disconnected.
    async fn on_voice_disconnected(
        &self,
        _guild_id: u64,
        _code: u16,
        _reason: &str,
    ) -> anyhow::Result<()> {
        Ok(())
    }

    /// Route an event to the matching lifecycle hook.
    async fn handle(&self, event: &OutboundEvent) -> anyhow::Result<()> {
        match &event.payload {
            EventPayload::TrackStartEvent { guild_id, track } => {
                self.on_track_start(*guild_id, track).await
            }
            EventPayload::TrackEndEvent {
                guild_id,
                track,
                reason,
            } => self.on_track_end(*guild_id, track, *reason).await,
            EventPayload::TrackExceptionEvent {
                guild_id,
                track,
                exception,
            } => self.on_track_exception(*guild_id, track, exception).await,
            EventPayload::TrackStuckEvent {
                guild_id,
                track,
                threshold_ms,
            } => self.on_track_stuck(*guild_id, track, *threshold_ms).await,
            EventPayload::PlayerUpdate { guild_id, state } => {
                self.on_player_update(*guild_id, state).await
            }
            EventPayload::PlayerKillEvent { guild_id } => self.on_player_destroyed(*guild_id).await,
            EventPayload::WebSocketClosedEvent {
                guild_id,
                code,
                reason,
                ..
            } => self.on_voice_disconnected(*guild_id, *code, reason).await,
        }
    }
}

/// Forwards node events to every plugin with the `events` capability.
pub struct PluginEventHandler {
    plugins: Arc<PluginManager>,
}

impl PluginEventHandler {
    /// Create a handler that dispatches to the given plugin manager.
    #[must_use]
    pub fn new(plugins: Arc<PluginManager>) -> Self {
        Self { plugins }
    }

    async fn dispatch(&self, kind: &str, payload: EventPayload) -> anyhow::Result<()> {
        self.plugins
            .dispatch(&PluginEvent {
                kind: kind.to_owned(),
                payload,
            })
            .await
    }
}

#[async_trait]
impl EventHandler for PluginEventHandler {
    async fn on_track_start(&self, guild_id: u64, track: &Track) -> anyhow::Result<()> {
        self.dispatch(
            "TrackStartEvent",
            EventPayload::TrackStartEvent {
                guild_id,
                track: Box::new(track.clone()),
            },
        )
        .await
    }

    async fn on_track_end(
        &self,
        guild_id: u64,
        track: &Track,
        reason: TrackEndReason,
    ) -> anyhow::Result<()> {
        self.dispatch(
            "TrackEndEvent",
            EventPayload::TrackEndEvent {
                guild_id,
                track: Box::new(track.clone()),
                reason,
            },
        )
        .await
    }

    async fn on_track_exception(
        &self,
        guild_id: u64,
        track: &Track,
        exception: &LavalinkException,
    ) -> anyhow::Result<()> {
        self.dispatch(
            "TrackExceptionEvent",
            EventPayload::TrackExceptionEvent {
                guild_id,
                track: Box::new(track.clone()),
                exception: Box::new(exception.clone()),
            },
        )
        .await
    }

    async fn on_track_stuck(
        &self,
        guild_id: u64,
        track: &Track,
        threshold_ms: u64,
    ) -> anyhow::Result<()> {
        self.dispatch(
            "TrackStuckEvent",
            EventPayload::TrackStuckEvent {
                guild_id,
                track: Box::new(track.clone()),
                threshold_ms,
            },
        )
        .await
    }

    async fn on_player_update(&self, guild_id: u64, state: &PlayerState) -> anyhow::Result<()> {
        self.dispatch(
            "PlayerUpdate",
            EventPayload::PlayerUpdate {
                guild_id,
                state: Box::new(state.clone()),
            },
        )
        .await
    }

    async fn on_player_destroyed(&self, guild_id: u64) -> anyhow::Result<()> {
        self.dispatch(
            "PlayerKillEvent",
            EventPayload::PlayerKillEvent { guild_id },
        )
        .await
    }

    async fn on_voice_disconnected(
        &self,
        guild_id: u64,
        code: u16,
        reason: &str,
    ) -> anyhow::Result<()> {
        self.dispatch(
            "WebSocketClosedEvent",
            EventPayload::WebSocketClosedEvent {
                guild_id,
                code,
                reason: reason.to_owned(),
                by_remote: true,
            },
        )
        .await
    }
}

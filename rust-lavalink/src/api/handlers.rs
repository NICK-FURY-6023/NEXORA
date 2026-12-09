//! API handlers - player operations, session management.

use axum::extract::Path;
use axum::Json;
use crate::api::models::*;
use crate::api::middleware::AuthState;
use crate::error::{LavalinkError, Result};
use crate::session::SessionManager;
use crate::source::SourceManager;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Handlers for all API endpoints.
pub struct Handlers;

impl Handlers {
    /// GET /v4/sessions/{sessionId} - Get session info.
    pub async fn get_session(
        session_manager: Arc<SessionManager>,
        Path(session_id): Path<String>,
    ) -> Result<Json<SessionResponse>> {
        let session = session_manager.get(&session_id).await?;
        let s = session.read();
        let stats = session_manager.session_stats(&session_id).await?;
        Ok(Json(SessionResponse {
            session_id: stats.session_id,
            created_at: stats.created_at,
            player_count: stats.player_count as u32,
        }))
    }

    /// GET /v4/sessions/{sessionId}/stats - Get session stats.
    pub async fn get_session_stats(
        session_manager: Arc<SessionManager>,
        Path(session_id): Path<String>,
    ) -> Result<Json<SessionStatsResponse>> {
        let stats = session_manager.session_stats(&session_id).await?;
        Ok(Json(SessionStatsResponse {
            session_id: stats.session_id,
            player_count: stats.player_count as u32,
            playing_count: stats.playing_count as u32,
            created_at: stats.created_at,
        }))
    }

    /// GET /v4/sessions/{sessionId}/players - List all players.
    pub async fn list_players(
        session_manager: Arc<SessionManager>,
        Path(session_id): Path<String>,
    ) -> Result<Json<Vec<PlayerResponse>>> {
        let players = session_manager.list_players(&session_id).await?;
        let mut result = Vec::new();
        for player in players {
            let p = player.read().await;
            let stats = p.stats().await;
            result.push(PlayerResponse {
                guild_id: stats.guild_id,
                connected: stats.connected,
                playing: stats.playing,
                paused: stats.paused,
                position: stats.position,
                volume: stats.volume as u32,
                track: p.current_track().await,
            });
        }
        Ok(Json(result))
    }

    /// GET /v4/sessions/{sessionId}/players/{guildId} - Get specific player.
    pub async fn get_player(
        session_manager: Arc<SessionManager>,
        Path((session_id, guild_id)): Path<(String, String)>,
    ) -> Result<Json<PlayerResponse>> {
        let player = session_manager.get_player(&session_id, &guild_id).await?;
        let p = player.read().await;
        let stats = p.stats().await;
        Ok(Json(PlayerResponse {
            guild_id: stats.guild_id,
            connected: stats.connected,
            playing: stats.playing,
            paused: stats.paused,
            position: stats.position,
            volume: stats.volume as u32,
            track: p.current_track().await,
        }))
    }

    /// PATCH /v4/sessions/{sessionId}/players/{guildId} - Update player.
    pub async fn update_player(
        session_manager: Arc<SessionManager>,
        Path((session_id, guild_id)): Path<(String, String)>,
        Json(request): Json<PlayerUpdateRequest>,
    ) -> Result<Json<PlayerResponse>> {
        let player = session_manager.get_player(&session_id, &guild_id).await?;

        if let Some(volume) = request.volume {
            player.read().await.set_volume(volume as u64);
        }

        if let Some(filters) = request.filters {
            let mut p = player.write().await;
            *p.filters.write().await = filters.clone();
            let filter_chain = crate::audio::FilterChain::from_player_filters(&filters);
            *p.filter_chain.write().await = Some(filter_chain);
        }

        if let Some(voice) = request.voice {
            let voice_state = crate::session::VoiceState {
                channel_id: Some(voice.channel_id),
                session_id: Some(voice.session_id),
                token: Some(voice.token),
                connected: true,
                ..Default::default()
            };
            player.read().await.connect(voice_state).await?;
        }

        let p = player.read().await;
        let stats = p.stats().await;
        Ok(Json(PlayerResponse {
            guild_id: stats.guild_id,
            connected: stats.connected,
            playing: stats.playing,
            paused: stats.paused,
            position: stats.position,
            volume: stats.volume as u32,
            track: p.current_track().await,
        }))
    }

    /// POST /v4/sessions/{sessionId}/players/{guildId}/connect - Connect to voice.
    pub async fn connect_player(
        session_manager: Arc<SessionManager>,
        Path((session_id, guild_id)): Path<(String, String)>,
        Json(request): Json<ConnectRequest>,
    ) -> Result<Json<serde_json::Value>> {
        let player = session_manager.get_player(&session_id, &guild_id).await?;
        let voice_state = crate::session::VoiceState {
            channel_id: Some(request.channel_id),
            session_id: Some(request.session_id),
            token: Some(request.token),
            connected: true,
            ..Default::default()
        };
        player.read().await.connect(voice_state).await?;
        Ok(Json(serde_json::json!({"status": "connected"})))
    }

    /// POST /v4/sessions/{sessionId}/players/{guildId}/disconnect - Disconnect from voice.
    pub async fn disconnect_player(
        session_manager: Arc<SessionManager>,
        Path((session_id, guild_id)): Path<(String, String)>,
    ) -> Result<Json<serde_json::Value>> {
        let player = session_manager.get_player(&session_id, &guild_id).await?;
        player.read().await.disconnect().await?;
        Ok(Json(serde_json::json!({"status": "disconnected"})))
    }

    /// POST /v4/sessions/{sessionId}/players/{guildId}/destroy - Destroy player.
    pub async fn destroy_player(
        session_manager: Arc<SessionManager>,
        Path((session_id, guild_id)): Path<(String, String)>,
    ) -> Result<Json<serde_json::Value>> {
        session_manager.destroy_player(&session_id, &guild_id).await?;
        Ok(Json(serde_json::json!({"status": "destroyed"})))
    }

    /// POST /v4/sessions/{sessionId}/players/{guildId}/stop - Stop playback.
    pub async fn stop_player(
        session_manager: Arc<SessionManager>,
        Path((session_id, guild_id)): Path<(String, String)>,
    ) -> Result<Json<serde_json::Value>> {
        let player = session_manager.get_player(&session_id, &guild_id).await?;
        player.read().await.stop().await?;
        Ok(Json(serde_json::json!({"status": "stopped"})))
    }

    /// POST /v4/sessions/{sessionId}/players/{guildId}/pause - Pause playback.
    pub async fn pause_player(
        session_manager: Arc<SessionManager>,
        Path((session_id, guild_id)): Path<(String, String)>,
        Json(request): Json<PauseRequest>,
    ) -> Result<Json<serde_json::Value>> {
        let player = session_manager.get_player(&session_id, &guild_id).await?;
        if request.paused {
            player.read().await.pause().await?;
        } else {
            player.read().await.resume().await?;
        }
        Ok(Json(serde_json::json!({"status": if request.paused { "paused" } else { "resumed" } })))
    }

    /// POST /v4/sessions/{sessionId}/players/{guildId}/resume - Resume playback.
    pub async fn resume_player(
        session_manager: Arc<SessionManager>,
        Path((session_id, guild_id)): Path<(String, String)>,
    ) -> Result<Json<serde_json::Value>> {
        let player = session_manager.get_player(&session_id, &guild_id).await?;
        player.read().await.resume().await?;
        Ok(Json(serde_json::json!({"status": "resumed"})))
    }

    /// POST /v4/sessions/{sessionId}/players/{guildId}/seek - Seek to position.
    pub async fn seek_player(
        session_manager: Arc<SessionManager>,
        Path((session_id, guild_id)): Path<(String, String)>,
        Json(request): Json<SeekRequest>,
    ) -> Result<Json<serde_json::Value>> {
        let player = session_manager.get_player(&session_id, &guild_id).await?;
        player.read().await.seek(request.position).await?;
        Ok(Json(serde_json::json!({"status": "seeked"})))
    }

    /// POST /v4/sessions/{sessionId}/players/{guildId}/volume - Update volume.
    pub async fn set_volume(
        session_manager: Arc<SessionManager>,
        Path((session_id, guild_id)): Path<(String, String)>,
        Json(request): Json<VolumeRequest>,
    ) -> Result<Json<PlayerResponse>> {
        let player = session_manager.get_player(&session_id, &guild_id).await?;
        player.read().await.set_volume(request.volume as u64);
        let p = player.read().await;
        let stats = p.stats().await;
        Ok(Json(PlayerResponse {
            guild_id: stats.guild_id,
            connected: stats.connected,
            playing: stats.playing,
            paused: stats.paused,
            position: stats.position,
            volume: stats.volume as u32,
            track: p.current_track().await,
        }))
    }

    /// POST /v4/sessions/{sessionId}/players/{guildId}/filters - Update filters.
    pub async fn set_filters(
        session_manager: Arc<SessionManager>,
        Path((session_id, guild_id)): Path<(String, String)>,
        Json(request): Json<FiltersRequest>,
    ) -> Result<Json<PlayerResponse>> {
        let player = session_manager.get_player(&session_id, &guild_id).await?;
        let filters = request.filters.clone();
        let mut p = player.write().await;
        *p.filters.write().await = filters.clone();
        let filter_chain = crate::audio::FilterChain::from_player_filters(&filters);
        *p.filter_chain.write().await = Some(filter_chain);
        let stats = p.stats().await;
        Ok(Json(PlayerResponse {
            guild_id: stats.guild_id,
            connected: stats.connected,
            playing: stats.playing,
            paused: stats.paused,
            position: stats.position,
            volume: stats.volume as u32,
            track: p.current_track().await,
        }))
    }

    /// POST /v4/loadtracks - Load tracks.
    pub async fn load_tracks(
        session_manager: Arc<SessionManager>,
        source_manager: Arc<SourceManager>,
        query: std::collections::HashMap<String, String>,
    ) -> Result<Json<crate::session::LoadResult>> {
        let identifier = query.get("identifier").ok_or_else(|| {
            LavalinkError::InvalidInput("Missing identifier parameter".to_string())
        })?;

        let info = source_manager.resolve(identifier).await?;
        let stream_url = source_manager.get_stream_url(&info).await?;

        let track = crate::session::Track::with_uri(
            crate::util::crypto::generate_session_id(),
            identifier.clone(),
            stream_url,
            "Unknown".to_string(),
            identifier.clone(),
            0,
            match info.source_type {
                crate::source::SourceType::YouTube => "youtube".to_string(),
                crate::source::SourceType::SoundCloud => "soundcloud".to_string(),
                crate::source::SourceType::Twitch => "twitch".to_string(),
                crate::source::SourceType::Http => "http".to_string(),
                crate::source::SourceType::Local => "local".to_string(),
            },
        );

        Ok(Json(crate::session::LoadResult {
            load_type: crate::session::LoadType::TrackLoaded,
            playlist_info: None,
            tracks: vec![track],
        }))
    }

    /// GET /version - Version info.
    pub async fn get_version() -> Result<Json<VersionResponse>> {
        Ok(Json(VersionResponse {
            version: env!("CARGO_PKG_VERSION").to_string(),
            build: None,
        }))
    }

    /// GET /v4/info - Node info.
    pub async fn get_info() -> Result<Json<ServerInfo>> {
        Ok(Json(ServerInfo {
            version: env!("CARGO_PKG_VERSION").to_string(),
            resumable: true,
            resumption_timeout: 60,
            git: None,
            build_time: None,
            jvm: false,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pause_player_response_logic() {
        let paused = true;
        let status = if paused { "paused" } else { "resumed" };
        assert_eq!(status, "paused");

        let paused = false;
        let status = if paused { "paused" } else { "resumed" };
        assert_eq!(status, "resumed");
    }
}
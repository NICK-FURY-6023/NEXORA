//! Lavalink v4-compatible REST handlers.

use std::{sync::Arc, time::Instant};

use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};

use crate::{
    api::{
        rest::models::{
            ConnectRequest, DecodeTrackQuery, DecodeTrackRequest, DecodeTracksRequest,
            DecodeTracksResponse, FiltersRequest, GitInfo, LoadTracksQuery, LoadTracksRequest,
            NodeInfo, PauseRequest, PlayRequest, PlayerResponse, PlayerStats, PluginInfo,
            SeekRequest, SessionInfo, UpdatePlayerRequest, UpdateSessionRequest, VersionInfo,
            VolumeRequest,
        },
        AppState,
    },
    manager::stats::StatsPayload,
    session::{
        event::{EventPayload, TrackEndReason},
        player::{Player, PlayerState, VoiceState},
        track::{LoadResult, Track},
    },
    util::{
        error::ApiError,
        validation::{validate_session_id, validate_snowflake},
    },
    VERSION,
};

/// Return the node version.
///
/// Responds with the version object (`semver`, `major`, `minor`, `patch`)
/// rather than the bare string used by older nodes.
pub async fn version() -> Json<VersionInfo> {
    Json(version_info())
}

/// Return global node statistics.
pub async fn node_stats(State(state): State<Arc<AppState>>) -> Json<StatsPayload> {
    let snapshot = state.stats.snapshot(
        state.sessions.playing_player_count(),
        state.sessions.player_count(),
    );
    Json(snapshot.payload())
}

/// Return node capabilities and build information.
pub async fn node_info(State(state): State<Arc<AppState>>) -> Json<NodeInfo> {
    Json(NodeInfo {
        version: version_info(),
        build_time: chrono::Utc::now().timestamp_millis(),
        git: git_info(),
        jvm: false,
        lavaplayer: "lavalink-rs".to_owned(),
        source_managers: state.sources.names(),
        filters: crate::session::filters::ENABLED_FILTERS
            .iter()
            .map(|filter| (*filter).to_owned())
            .collect(),
        plugins: state
            .plugins
            .manifests()
            .into_iter()
            .map(|manifest| PluginInfo {
                name: manifest.name,
                version: manifest.version,
            })
            .collect(),
    })
}

/// Load a track using a query string.
pub async fn load_tracks_get(
    State(state): State<Arc<AppState>>,
    Query(query): Query<LoadTracksQuery>,
) -> Result<Json<LoadResult>, ApiError> {
    load_identifier(&state, query.identifier).await
}

/// Load a track using a JSON request.
pub async fn load_tracks_post(
    State(state): State<Arc<AppState>>,
    Json(request): Json<LoadTracksRequest>,
) -> Result<Json<LoadResult>, ApiError> {
    load_identifier(&state, request.identifier).await
}

/// Decode one encoded track using a query string.
pub async fn decode_track_get(
    Query(query): Query<DecodeTrackQuery>,
) -> Result<Json<Track>, ApiError> {
    Ok(Json(Track::decode(&query.encoded_track)?))
}

/// Decode one encoded track using a JSON request.
pub async fn decode_track_post(
    Json(request): Json<DecodeTrackRequest>,
) -> Result<Json<Track>, ApiError> {
    Ok(Json(Track::decode(&request.encoded_track)?))
}

/// Decode a batch of encoded tracks.
pub async fn decode_tracks_post(
    Json(request): Json<DecodeTracksRequest>,
) -> Result<Json<DecodeTracksResponse>, ApiError> {
    let tracks = request
        .into_iter()
        .map(|encoded| Track::decode(&encoded))
        .collect::<Result<Vec<_>, ApiError>>()?;
    Ok(Json(tracks))
}

/// Return information about a session.
pub async fn session_info(
    State(state): State<Arc<AppState>>,
    Path(session_id): Path<String>,
) -> Result<Json<SessionInfo>, ApiError> {
    validate_session_id(&session_id)?;
    let session = state
        .sessions
        .get(&session_id)
        .ok_or_else(|| ApiError::NotFound(format!("session {session_id} was not found")))?;
    Ok(Json(SessionInfo {
        resuming: session.is_resuming(),
        timeout: session.timeout().as_secs().max(1),
    }))
}

/// Update resumability settings for a session.
pub async fn update_session(
    State(state): State<Arc<AppState>>,
    Path(session_id): Path<String>,
    Json(request): Json<UpdateSessionRequest>,
) -> Result<Json<SessionInfo>, ApiError> {
    validate_session_id(&session_id)?;
    let session = state.sessions.get_or_create(&session_id);
    if let Some(resuming) = request.resuming {
        session.set_resuming(resuming);
    }
    if let Some(timeout) = request.timeout {
        session.set_timeout(std::time::Duration::from_millis(timeout.max(1)));
    }
    Ok(Json(SessionInfo {
        resuming: session.is_resuming(),
        timeout: session.timeout().as_secs().max(1),
    }))
}

/// Destroy a session and all of its players.
pub async fn destroy_session(
    State(state): State<Arc<AppState>>,
    Path(session_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    validate_session_id(&session_id)?;
    let players = state
        .sessions
        .get(&session_id)
        .map(|session| {
            session
                .players
                .iter()
                .map(|entry| *entry.key())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    for guild_id in players {
        state.playback.cancel(guild_id);
        state.voice.disconnect(guild_id);
    }
    if !state.sessions.destroy(&session_id) {
        return Err(ApiError::NotFound(format!(
            "session {session_id} was not found"
        )));
    }
    state.refresh_metrics();
    Ok(StatusCode::NO_CONTENT)
}

/// Return aggregate statistics for one session.
pub async fn session_stats(
    State(state): State<Arc<AppState>>,
    Path(session_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    validate_session_id(&session_id)?;
    let session = state
        .sessions
        .get(&session_id)
        .ok_or_else(|| ApiError::NotFound(format!("session {session_id} was not found")))?;
    let players = session.player_states();
    let playing_players = players
        .iter()
        .map(|player| player.connected)
        .filter(|connected| *connected)
        .count();
    let snapshot = state.stats.snapshot(playing_players, players.len());
    Ok(Json(json!({
        "sessionId": session.id,
        "players": players,
        "playingPlayers": playing_players,
        "totalPlayers": players.len(),
        "uptime": snapshot.uptime_ms,
        "framesSent": snapshot.frames_sent,
        "framesDeferred": snapshot.frames_deferred,
    })))
}

/// List all players in a session.
pub async fn list_players(
    State(state): State<Arc<AppState>>,
    Path(session_id): Path<String>,
) -> Result<Json<Vec<PlayerResponse>>, ApiError> {
    validate_session_id(&session_id)?;
    let session = state
        .sessions
        .get(&session_id)
        .ok_or_else(|| ApiError::NotFound(format!("session {session_id} was not found")))?;
    let mut players = session
        .players
        .iter()
        .map(|entry| {
            let player = entry.value().lock();
            player_response(&player)
        })
        .collect::<Vec<_>>();
    players.sort_by_key(|player| player.guild_id.clone());
    Ok(Json(players))
}

/// Return one player.
pub async fn get_player(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
) -> Result<Json<PlayerResponse>, ApiError> {
    validate_session_id(&session_id)?;
    validate_snowflake(guild_id)?;
    let player = state
        .sessions
        .get_player(&session_id, guild_id)
        .ok_or_else(|| ApiError::NotFound(format!("player {guild_id} was not found")))?;
    let player = player.lock();
    Ok(Json(player_response(&player)))
}

/// Update player state.
pub async fn update_player(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
    Json(request): Json<UpdatePlayerRequest>,
) -> Result<Json<PlayerResponse>, ApiError> {
    validate_session_id(&session_id)?;
    validate_snowflake(guild_id)?;
    let player = state.sessions.get_or_create_player(&session_id, guild_id);
    let mut player = player.lock();
    player.refresh_position();

    if let Some(volume) = request.volume {
        if volume > 1_000 {
            return Err(ApiError::BadRequest(
                "volume must be between 0 and 1000".to_owned(),
            ));
        }
        player.volume = volume;
    }
    if let Some(filters) = request.filters {
        player.filters = filters;
    }
    if let Some(paused) = request.paused {
        player.set_paused(paused);
    }
    if let Some(position) = request.position {
        player.seek(position);
    }
    if let Some(track) = request.track {
        player.track = Some(parse_track(track)?);
        player.set_playing(!player.paused);
    }
    if request.user_data.is_some() {
        player.track = player.track.take().map(|mut track| {
            track.user_data = request
                .user_data
                .clone()
                .unwrap_or_else(|| serde_json::json!({}));
            track
        });
    }

    let response = player_response(&player);
    let state_snapshot = player.state();
    drop(player);
    publish_player_update(&state, &session_id, guild_id, state_snapshot);
    Ok(Json(response))
}

/// Delete one player.
pub async fn delete_player(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
) -> Result<StatusCode, ApiError> {
    validate_session_id(&session_id)?;
    validate_snowflake(guild_id)?;
    state.playback.cancel(guild_id);
    if !state.sessions.remove_player(&session_id, guild_id) {
        return Err(ApiError::NotFound(format!(
            "player {guild_id} was not found"
        )));
    }
    state.voice.disconnect(guild_id);
    state
        .events
        .publish_for(&session_id, EventPayload::PlayerKillEvent { guild_id });
    state.refresh_metrics();
    Ok(StatusCode::NO_CONTENT)
}

/// Return statistics for one player.
pub async fn player_stats(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
) -> Result<Json<PlayerStats>, ApiError> {
    validate_session_id(&session_id)?;
    validate_snowflake(guild_id)?;
    let player = state
        .sessions
        .get_player(&session_id, guild_id)
        .ok_or_else(|| ApiError::NotFound(format!("player {guild_id} was not found")))?;
    let player = player.lock();
    let snapshot = state.stats.snapshot(1, 1);
    Ok(Json(PlayerStats {
        frames_sent: snapshot.frames_sent,
        frames_deferred: snapshot.frames_deferred,
        cpu_usage: 0.0,
        memory_usage: 0,
        position: player.position,
    }))
}

/// Connect a player to a voice channel.
pub async fn connect_player(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
    Json(request): Json<ConnectRequest>,
) -> Result<Json<PlayerResponse>, ApiError> {
    validate_session_id(&session_id)?;
    validate_snowflake(guild_id)?;
    validate_snowflake(request.channel_id)?;
    let player = state.sessions.get_or_create_player(&session_id, guild_id);
    let mut player = player.lock();
    let mut voice = player.voice.take().unwrap_or(VoiceState {
        channel_id: request.channel_id,
        session_id: String::new(),
        token: String::new(),
        endpoint: String::new(),
        user_id: None,
        self_mute: false,
        self_deaf: false,
    });
    voice.channel_id = request.channel_id;
    if let Some(endpoint) = request.options.endpoint {
        voice.endpoint = endpoint;
    }
    if let Some(discord_session_id) = request.options.session_id {
        voice.session_id = discord_session_id;
    }
    if let Some(token) = request.options.token {
        voice.token = token;
    }
    if let Some(self_mute) = request.options.self_mute {
        voice.self_mute = self_mute;
    }
    if let Some(self_deaf) = request.options.self_deaf {
        voice.self_deaf = self_deaf;
    }
    if let Some(user_id) = request.options.user_id {
        voice.user_id = Some(user_id);
    }
    player.voice = Some(voice);
    player.connected = true;
    let voice = player.voice.clone();
    let response = player_response(&player);
    let state_snapshot = player.state();
    drop(player);
    if let Some(voice) = voice {
        if let Err(error) = state.voice.connect(guild_id, &voice) {
            tracing::warn!(%guild_id, %error, "failed to establish Discord voice connection");
        }
    }
    state.playback.start_current(&session_id, guild_id);
    publish_player_update(&state, &session_id, guild_id, state_snapshot);
    Ok(Json(response))
}

/// Disconnect a player from its voice channel.
pub async fn disconnect_player(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
) -> Result<Json<PlayerResponse>, ApiError> {
    validate_session_id(&session_id)?;
    validate_snowflake(guild_id)?;
    let player = state
        .sessions
        .get_player(&session_id, guild_id)
        .ok_or_else(|| ApiError::NotFound(format!("player {guild_id} was not found")))?;
    let mut player = player.lock();
    player.connected = false;
    player.voice = None;
    player.set_playing(false);
    let response = player_response(&player);
    let state_snapshot = player.state();
    drop(player);
    state.playback.cancel_session(&session_id, guild_id);
    state.voice.disconnect(guild_id);
    publish_player_update(&state, &session_id, guild_id, state_snapshot);
    Ok(Json(response))
}

/// Destroy a player and emit a kill event.
pub async fn destroy_player(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
) -> Result<StatusCode, ApiError> {
    delete_player(State(state), Path((session_id, guild_id))).await
}

/// Stop playback and clear the queue.
pub async fn stop_player(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
) -> Result<Json<PlayerResponse>, ApiError> {
    validate_session_id(&session_id)?;
    validate_snowflake(guild_id)?;
    let player = state
        .sessions
        .get_player(&session_id, guild_id)
        .ok_or_else(|| ApiError::NotFound(format!("player {guild_id} was not found")))?;
    let mut player = player.lock();
    player.refresh_position();
    let track = player.track.clone();
    player.track = None;
    player.queue.clear();
    player.set_playing(false);
    player.position = 0;
    let response = player_response(&player);
    drop(player);
    state.playback.cancel_session(&session_id, guild_id);
    if let Some(track) = track {
        state.events.publish_for(
            &session_id,
            EventPayload::TrackEndEvent {
                guild_id,
                track: Box::new(track),
                reason: TrackEndReason::Stopped,
            },
        );
    }
    Ok(Json(response))
}

/// Pause or resume a player.
pub async fn pause_player(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
    body: Option<Json<PauseRequest>>,
) -> Result<Json<PlayerResponse>, ApiError> {
    set_paused(
        &state,
        &session_id,
        guild_id,
        body.map(|Json(body)| body.paused).unwrap_or(true),
    )
    .await
}

/// Resume a player.
pub async fn resume_player(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
) -> Result<Json<PlayerResponse>, ApiError> {
    set_paused(&state, &session_id, guild_id, false).await
}

/// Seek a player.
pub async fn seek_player(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
    Json(request): Json<SeekRequest>,
) -> Result<Json<PlayerResponse>, ApiError> {
    validate_session_id(&session_id)?;
    validate_snowflake(guild_id)?;
    let player = state.sessions.get_or_create_player(&session_id, guild_id);
    let mut player = player.lock();
    player.seek(request.position);
    let response = player_response(&player);
    let state_snapshot = player.state();
    drop(player);
    publish_player_update(&state, &session_id, guild_id, state_snapshot);
    Ok(Json(response))
}

/// Change player volume.
pub async fn set_volume(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
    Json(request): Json<VolumeRequest>,
) -> Result<Json<PlayerResponse>, ApiError> {
    validate_session_id(&session_id)?;
    validate_snowflake(guild_id)?;
    if request.volume > 1_000 {
        return Err(ApiError::BadRequest(
            "volume must be between 0 and 1000".to_owned(),
        ));
    }
    let player = state.sessions.get_or_create_player(&session_id, guild_id);
    let mut player = player.lock();
    player.volume = request.volume;
    let response = player_response(&player);
    let state_snapshot = player.state();
    drop(player);
    publish_player_update(&state, &session_id, guild_id, state_snapshot);
    Ok(Json(response))
}

/// Replace the player filter chain.
pub async fn set_filters(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
    Json(request): Json<FiltersRequest>,
) -> Result<Json<PlayerResponse>, ApiError> {
    validate_session_id(&session_id)?;
    validate_snowflake(guild_id)?;
    let player = state.sessions.get_or_create_player(&session_id, guild_id);
    let mut player = player.lock();
    player.filters = request.filters;
    let response = player_response(&player);
    let state_snapshot = player.state();
    drop(player);
    publish_player_update(&state, &session_id, guild_id, state_snapshot);
    Ok(Json(response))
}

/// Lavalink v3-compatible volume-slider alias.
pub async fn change_slider(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
    Json(request): Json<VolumeRequest>,
) -> Result<Json<PlayerResponse>, ApiError> {
    set_volume(State(state), Path((session_id, guild_id)), Json(request)).await
}

/// Start a track through the REST compatibility surface.
pub async fn play_track(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, u64)>,
    Json(request): Json<PlayRequest>,
) -> Result<Json<PlayerResponse>, ApiError> {
    validate_session_id(&session_id)?;
    validate_snowflake(guild_id)?;
    let mut track = parse_track(request.track)?;
    track.user_data = request.user_data.unwrap_or_else(|| serde_json::json!({}));
    let player = state.sessions.get_or_create_player(&session_id, guild_id);
    let mut player = player.lock();
    player.refresh_position();
    if let Some(volume) = request.volume {
        if volume > 1_000 {
            return Err(ApiError::BadRequest(
                "volume must be between 0 and 1000".to_owned(),
            ));
        }
        player.volume = volume;
    }
    player.track = Some(track.clone());
    player.position = request.position.unwrap_or(0);
    player.position_updated_at = std::time::Instant::now();
    player.set_paused(request.paused.unwrap_or(false));
    let connected = player.connected;
    let response = player_response(&player);
    let state_snapshot = player.state();
    drop(player);
    if connected {
        state.playback.start(
            &session_id,
            guild_id,
            track.clone(),
            request.position.unwrap_or(0),
        );
    }
    state.events.publish_for(
        &session_id,
        EventPayload::TrackStartEvent {
            guild_id,
            track: Box::new(track),
        },
    );
    publish_player_update(&state, &session_id, guild_id, state_snapshot);
    Ok(Json(response))
}

/// Return node health.
pub async fn health(State(state): State<Arc<AppState>>) -> Json<Value> {
    let snapshot = state
        .stats
        .snapshot(state.sessions.player_count(), state.sessions.player_count());
    Json(json!({
        "status": "ok",
        "version": VERSION,
        "uptime": snapshot.uptime_ms,
        "sessions": state.sessions.len(),
        "players": state.sessions.player_count(),
    }))
}

/// Return Prometheus metrics.
pub async fn metrics(State(state): State<Arc<AppState>>) -> Result<Response, ApiError> {
    if !state.config.metrics.enabled || !state.config.metrics.prometheus.enabled {
        return Err(ApiError::NotFound(
            "metrics endpoint is disabled".to_owned(),
        ));
    }
    let body = state.metrics.encode()?;
    Ok((
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        body,
    )
        .into_response())
}

async fn load_identifier(
    state: &Arc<AppState>,
    identifier: String,
) -> Result<Json<LoadResult>, ApiError> {
    let identifier = identifier.trim().to_owned();
    if identifier.is_empty() {
        return Err(ApiError::BadRequest(
            "track identifier must not be empty".to_owned(),
        ));
    }
    if identifier.len() > 2_048 {
        return Err(ApiError::BadRequest(
            "track identifier is too long".to_owned(),
        ));
    }
    let started = Instant::now();
    let result = match state.sources.load(&identifier).await {
        Ok(result) => result,
        Err(error) => {
            state.stats.error();
            state.metrics.record_error("source_load");
            let detail = error.to_string();
            LoadResult::error(
                format!("failed to load track: {detail}"),
                crate::util::error::Severity::Common,
                detail,
            )
        }
    };
    let elapsed = started.elapsed();
    state.stats.track_loaded(elapsed);
    state.metrics.observe_track_load(elapsed.as_secs_f64());
    Ok(Json(result))
}

fn parse_track(value: Value) -> Result<Track, ApiError> {
    if let Some(encoded) = value.as_str() {
        return Track::decode(encoded);
    }
    if let Some(encoded) = value.get("encoded").and_then(Value::as_str) {
        return Track::decode(encoded);
    }
    serde_json::from_value(value)
        .map_err(|error| ApiError::BadRequest(format!("invalid track payload: {error}")))
}

fn player_response(player: &Player) -> PlayerResponse {
    PlayerResponse {
        guild_id: player.guild_id.to_string(),
        track: player.track.clone(),
        volume: player.volume,
        paused: player.paused,
        state: player.state(),
        voice: player.voice.clone(),
        filters: player.filters.clone(),
    }
}

fn publish_player_update(
    state: &Arc<AppState>,
    session_id: &str,
    guild_id: u64,
    player_state: PlayerState,
) {
    state.events.publish_for(
        session_id,
        EventPayload::PlayerUpdate {
            guild_id,
            state: Box::new(player_state),
        },
    );
    state.refresh_metrics();
}

async fn set_paused(
    state: &Arc<AppState>,
    session_id: &str,
    guild_id: u64,
    paused: bool,
) -> Result<Json<PlayerResponse>, ApiError> {
    validate_session_id(session_id)?;
    validate_snowflake(guild_id)?;
    let player = state.sessions.get_or_create_player(session_id, guild_id);
    let mut player = player.lock();
    player.set_paused(paused);
    let response = player_response(&player);
    let state_snapshot = player.state();
    drop(player);
    publish_player_update(state, session_id, guild_id, state_snapshot);
    Ok(Json(response))
}

fn version_info() -> VersionInfo {
    let core = VERSION.split(['-', '+']).next().unwrap_or(VERSION);
    let mut pieces = core.split('.');
    let major = pieces
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let minor = pieces
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let patch = pieces
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let pre_release = VERSION
        .split_once('-')
        .map(|(_, suffix)| suffix.split('+').next().unwrap_or(suffix).to_owned());
    VersionInfo {
        semver: VERSION.to_owned(),
        major,
        minor,
        patch,
        pre_release,
    }
}

fn git_info() -> GitInfo {
    let commit_time = std::env::var("LAVALINK_GIT_COMMIT_TIME")
        .ok()
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(0);
    GitInfo {
        commit: std::env::var("LAVALINK_GIT_COMMIT").unwrap_or_else(|_| "unknown".to_owned()),
        branch: std::env::var("LAVALINK_GIT_BRANCH").unwrap_or_else(|_| "main".to_owned()),
        commit_time,
    }
}

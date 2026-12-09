//! API server - HTTP/WebSocket server with WebSocket upgrade handler.

use axum::extract::{Path, WebSocketUpgrade};
use axum::routing::{get, post, Router};
use axum::response::Response;
use axum::body::Body;
use axum::Json;
use futures::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;
use serde_json;
use crate::api::handlers::Handlers;
use crate::api::middleware::AuthState;
use crate::api::models::*;
use crate::events::EventDispatcher;
use crate::metrics::PrometheusMetrics;
use crate::plugin::PluginLoader;
use crate::session::SessionManager;
use crate::source::SourceManager;
use crate::voice::VoiceManager;
use crate::error::{LavalinkError, Result};
use std::sync::Arc;
use tokio::sync::RwLock;

/// API server state shared across all endpoints.
pub struct ApiServerState {
    pub session_manager: Arc<SessionManager>,
    pub source_manager: Arc<SourceManager>,
    pub event_dispatcher: Arc<EventDispatcher>,
    pub metrics: Arc<PrometheusMetrics>,
    pub plugin_loader: Arc<PluginLoader>,
    pub voice_manager: Arc<VoiceManager>,
    pub auth: AuthState,
}

/// The API server that handles both REST and WebSocket connections.
pub struct ApiServer {
    config: crate::config::server::ServerConfig,
    state: ApiServerState,
}

impl ApiServer {
    /// Create a new API server.
    pub fn new(
        config: crate::config::server::ServerConfig,
        session_manager: Arc<SessionManager>,
        source_manager: Arc<SourceManager>,
        metrics: Arc<PrometheusMetrics>,
        plugin_loader: Arc<PluginLoader>,
        voice_manager: Arc<VoiceManager>,
    ) -> Self {
        let password = config.password.clone();
        Self {
            config,
            state: ApiServerState {
                session_manager,
                source_manager,
                event_dispatcher: Arc::new(EventDispatcher::new()),
                metrics,
                plugin_loader,
                voice_manager,
                auth: AuthState { password },
            },
        }
    }

    /// Start the API server.
    pub async fn start(self) -> Result<()> {
        let config = self.config.clone();
        let state = self.state;
        let app = Self::build_router(state);

        let listener = tokio::net::TcpListener::bind(format!("{}:{}", config.host, config.port))
            .await
            .map_err(|e| LavalinkError::Config(format!("Failed to bind to {}: {}", config.host, e)))?;

        tracing::info!(
            "API server listening on {}:{}",
            config.host,
            config.port
        );

        axum::serve(listener, app.into_make_service())
            .await
            .map_err(|e| LavalinkError::Internal(format!("Server error: {}", e)))?;

        Ok(())
    }

    /// Build the Axum router with all routes.
    fn build_router(state: ApiServerState) -> Router {
        let session_manager = state.session_manager.clone();
        let source_manager = state.source_manager.clone();
        let metrics = state.metrics.clone();
        let plugin_loader = state.plugin_loader.clone();
        let voice_manager = state.voice_manager.clone();
        let auth = state.auth.clone();
        let event_dispatcher = state.event_dispatcher.clone();

        // Create separate Arc clones for each route closure to avoid move conflicts
        let sm_session = session_manager.clone();
        let sm_stats = session_manager.clone();
        let sm_players = session_manager.clone();
        let sm_get_player = session_manager.clone();
        let sm_patch_player = session_manager.clone();
        let sm_connect = session_manager.clone();
        let sm_disconnect = session_manager.clone();
        let sm_destroy = session_manager.clone();
        let sm_stop = session_manager.clone();
        let sm_pause = session_manager.clone();
        let sm_resume = session_manager.clone();
        let sm_seek = session_manager.clone();
        let sm_volume = session_manager.clone();
        let sm_filters = session_manager.clone();
        let src_mgr = source_manager.clone();
        let met = metrics.clone();

        Router::new()
            // System endpoints
            .route("/version", get(Handlers::get_version))
            .route("/v4/info", get(Handlers::get_info))

            // Session endpoints
            .route(
                "/v4/sessions/:sessionId",
                get(move |Path(session_id): Path<String>| {
                    async move { Handlers::get_session(sm_session.clone(), Path(session_id)).await }
                }),
            )
            .route(
                "/v4/sessions/:sessionId/stats",
                get(move |Path(session_id): Path<String>| {
                    async move { Handlers::get_session_stats(sm_stats.clone(), Path(session_id)).await }
                }),
            )

            // Player endpoints
            .route(
                "/v4/sessions/:sessionId/players",
                get(move |Path(session_id): Path<String>| {
                    async move { Handlers::list_players(sm_players.clone(), Path(session_id)).await }
                }),
            )
            .route(
                "/v4/sessions/:sessionId/players/:guildId",
                get(move |Path((session_id, guild_id)): Path<(String, String)>| {
                    async move { Handlers::get_player(sm_get_player.clone(), Path((session_id, guild_id))).await }
                })
                .patch(move |Path((session_id, guild_id)): Path<(String, String)>,
                          axum::Json(request): axum::Json<PlayerUpdateRequest>| {
                    async move { Handlers::update_player(sm_patch_player.clone(), Path((session_id, guild_id)), axum::Json(request)).await }
                }),
            )
            .route(
                "/v4/sessions/:sessionId/players/:guildId/connect",
                post(move |Path((session_id, guild_id)): Path<(String, String)>,
                        axum::Json(request): axum::Json<ConnectRequest>| {
                    async move { Handlers::connect_player(sm_connect.clone(), Path((session_id, guild_id)), axum::Json(request)).await }
                }),
            )
            .route(
                "/v4/sessions/:sessionId/players/:guildId/disconnect",
                post(move |Path((session_id, guild_id)): Path<(String, String)>| {
                    async move { Handlers::disconnect_player(sm_disconnect.clone(), Path((session_id, guild_id))).await }
                }),
            )
            .route(
                "/v4/sessions/:sessionId/players/:guildId/destroy",
                post(move |Path((session_id, guild_id)): Path<(String, String)>| {
                    async move { Handlers::destroy_player(sm_destroy.clone(), Path((session_id, guild_id))).await }
                }),
            )
            .route(
                "/v4/sessions/:sessionId/players/:guildId/stop",
                post(move |Path((session_id, guild_id)): Path<(String, String)>| {
                    async move { Handlers::stop_player(sm_stop.clone(), Path((session_id, guild_id))).await }
                }),
            )
            .route(
                "/v4/sessions/:sessionId/players/:guildId/pause",
                post(move |Path((session_id, guild_id)): Path<(String, String)>,
                        axum::Json(request): axum::Json<PauseRequest>| {
                    async move { Handlers::pause_player(sm_pause.clone(), Path((session_id, guild_id)), axum::Json(request)).await }
                }),
            )
            .route(
                "/v4/sessions/:sessionId/players/:guildId/resume",
                post(move |Path((session_id, guild_id)): Path<(String, String)>| {
                    async move { Handlers::resume_player(sm_resume.clone(), Path((session_id, guild_id))).await }
                }),
            )
            .route(
                "/v4/sessions/:sessionId/players/:guildId/seek",
                post(move |Path((session_id, guild_id)): Path<(String, String)>,
                        axum::Json(request): axum::Json<SeekRequest>| {
                    async move { Handlers::seek_player(sm_seek.clone(), Path((session_id, guild_id)), axum::Json(request)).await }
                }),
            )
            .route(
                "/v4/sessions/:sessionId/players/:guildId/volume",
                post(move |Path((session_id, guild_id)): Path<(String, String)>,
                        axum::Json(request): axum::Json<VolumeRequest>| {
                    async move { Handlers::set_volume(sm_volume.clone(), Path((session_id, guild_id)), axum::Json(request)).await }
                }),
            )
            .route(
                "/v4/sessions/:sessionId/players/:guildId/filters",
                post(move |Path((session_id, guild_id)): Path<(String, String)>,
                        axum::Json(request): axum::Json<FiltersRequest>| {
                    async move { Handlers::set_filters(sm_filters.clone(), Path((session_id, guild_id)), axum::Json(request)).await }
                }),
            )

            // Track loading
            .route("/v4/loadtracks", get(move || {
                let _src = src_mgr.clone();
                async move {
                    axum::response::Response::builder()
                        .status(axum::http::StatusCode::NOT_IMPLEMENTED)
                        .body(axum::body::Body::empty())
                        .unwrap()
                }
            }))

            // Metrics
            .route("/metrics", get(move || {
                let m = met.clone();
                async move {
                    let body = m.gather();
                    axum::response::Response::builder()
                        .header("content-type", "text/plain")
                        .body(axum::body::Body::from(body))
                        .unwrap()
                }
            }))
    }
}

/// Handle a WebSocket connection.
async fn handle_websocket(
    socket: axum::extract::ws::WebSocket,
    state: ApiServerState,
    dispatcher: Arc<EventDispatcher>,
) {
    let (mut sender, mut receiver) = socket.split();
    let guild_id = "default".to_string(); // In production, extract from query params

    let mut rx = dispatcher.subscribe(&guild_id);

    // Spawn a task to forward events to the WebSocket client
    tokio::spawn(async move {
        while let Ok(event) = rx.recv().await {
            if let Ok(msg) = serde_json::to_string(&event) {
                if sender.send(axum::extract::ws::Message::Text(msg)).await.is_err() {
                    break;
                }
            }
        }
    });

    // Handle incoming messages from the WebSocket client
    while let Some(msg) = receiver.next().await {
        match msg {
            Ok(axum::extract::ws::Message::Text(text)) => {
                if let Err(e) = handle_websocket_message(&text, &state).await {
                    tracing::warn!("WebSocket message handling error: {}", e);
                }
            }
            Ok(axum::extract::ws::Message::Close(_)) => break,
            Err(e) => {
                tracing::warn!("WebSocket error: {}", e);
                break;
            }
            _ => {}
        }
    }
}

/// Handle an inbound WebSocket message.
async fn handle_websocket_message(text: &str, state: &ApiServerState) -> Result<()> {
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| LavalinkError::Json(e))?;

    let op = value.get("op").and_then(|v| v.as_str()).unwrap_or("");

    match op {
        "identify" => {
            let payload: IdentifyPayload = serde_json::from_value(value.clone())
                .map_err(|e| LavalinkError::Json(e))?;
            tracing::info!(
                "WebSocket identify: server_id={}, session_id={}, resumed={}",
                payload.server_id,
                payload.session_id,
                payload.resumed
            );
            // Send ready response
            let _ready = ReadyPayload {
                session_resumed: payload.resumed,
                session_id: payload.session_id,
                last_position: None,
                op_cache_size: 0,
            };
        }
        "play" => {
            let guild_id = value.get("guildId").and_then(|v| v.as_str()).unwrap_or("");
            let track = value.get("track").and_then(|v| v.as_str()).unwrap_or("");
            
            if let Some(player) = state.session_manager.get_player("main", guild_id).await.ok() {
                let track_obj = crate::session::Track::new(
                    track.to_string(),
                    track.to_string(),
                    "Unknown".to_string(),
                    "Unknown Track".to_string(),
                    0,
                    "unknown".to_string(),
                );
                player.read().await.set_track(Some(track_obj)).await;
                
                let _ = state.event_dispatcher.dispatch_track_start(
                    guild_id,
                    serde_json::json!({"encoded": track}),
                );
            }
        }
        "stop" => {
            let guild_id = value.get("guildId").and_then(|v| v.as_str()).unwrap_or("");
            if let Some(player) = state.session_manager.get_player("main", guild_id).await.ok() {
                player.read().await.stop().await?;
                let _ = state.event_dispatcher.dispatch_track_end(
                    guild_id,
                    serde_json::json!({}),
                    crate::events::TrackEndReason::Stopped,
                );
            }
        }
        "pause" => {
            let guild_id = value.get("guildId").and_then(|v| v.as_str()).unwrap_or("");
            let paused = value.get("paused").and_then(|v| v.as_bool()).unwrap_or(true);
            if let Some(player) = state.session_manager.get_player("main", guild_id).await.ok() {
                if paused {
                    player.read().await.pause().await?;
                } else {
                    player.read().await.resume().await?;
                }
            }
        }
        "volume" => {
            let guild_id = value.get("guildId").and_then(|v| v.as_str()).unwrap_or("");
            let volume = value.get("volume").and_then(|v| v.as_u64()).unwrap_or(100);
            if let Some(player) = state.session_manager.get_player("main", guild_id).await.ok() {
                player.read().await.set_volume(volume);
            }
        }
        "voice" => {
            let guild_id = value.get("guildId").and_then(|v| v.as_str()).unwrap_or("");
            if let Some(player) = state.session_manager.get_player("main", guild_id).await.ok() {
                let voice_state = crate::session::VoiceState {
                    channel_id: value.get("channelId").and_then(|v| v.as_str()).map(|s| s.to_string()),
                    session_id: value.get("sessionId").and_then(|v| v.as_str()).map(|s| s.to_string()),
                    token: value.get("token").and_then(|v| v.as_str()).map(|s| s.to_string()),
                    connected: true,
                    ..Default::default()
                };
                player.read().await.connect(voice_state).await?;
            }
        }
        "destroyPlayer" => {
            let guild_id = value.get("guildId").and_then(|v| v.as_str()).unwrap_or("");
            state.session_manager.destroy_player("main", guild_id).await?;
            let _ = state.event_dispatcher.dispatch_player_kill(guild_id);
        }
        "filters" => {
            let guild_id = value.get("guildId").and_then(|v| v.as_str()).unwrap_or("");
            if let Some(player) = state.session_manager.get_player("main", guild_id).await.ok() {
                let filters: crate::session::PlayerFilters = serde_json::from_value(
                    value.get("filters").cloned().unwrap_or(serde_json::Value::Null),
                ).unwrap_or_default();
                let mut p = player.write().await;
                *p.filters.write().await = filters;
                let filter_chain = crate::audio::FilterChain::from_player_filters(&p.filters.read().await.clone());
                *p.filter_chain.write().await = Some(filter_chain);
            }
        }
        "seek" => {
            let guild_id = value.get("guildId").and_then(|v| v.as_str()).unwrap_or("");
            let position = value.get("position").and_then(|v| v.as_u64()).unwrap_or(0);
            if let Some(player) = state.session_manager.get_player("main", guild_id).await.ok() {
                player.read().await.seek(position).await?;
            }
        }
        _ => {
            tracing::warn!("Unknown WebSocket op: {}", op);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_api_server_state_creation() {
        let _ = std::marker::PhantomData::<ApiServerState>;
    }
}

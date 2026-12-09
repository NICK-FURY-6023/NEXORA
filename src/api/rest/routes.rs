//! Lavalink v4 REST route table.

use std::sync::Arc;

use axum::{
    routing::{get, post},
    Router,
};

use crate::api::{rest::handlers, ws::upgrade::websocket_handler, AppState};

/// Build the complete REST and WebSocket router.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/version", get(handlers::version))
        .route("/health", get(handlers::health))
        .route("/metrics", get(handlers::metrics))
        .route("/v4/info", get(handlers::node_info))
        .route("/v4/stats", get(handlers::node_stats))
        .route(
            "/v4/loadtracks",
            get(handlers::load_tracks_get).post(handlers::load_tracks_post),
        )
        .route(
            "/v4/decodetrack",
            get(handlers::decode_track_get).post(handlers::decode_track_post),
        )
        .route("/v4/decodetracks", post(handlers::decode_tracks_post))
        .route(
            "/v4/sessions/{session_id}",
            get(handlers::session_info)
                .patch(handlers::update_session)
                .delete(handlers::destroy_session),
        )
        .route(
            "/v4/sessions/{session_id}/stats",
            get(handlers::session_stats),
        )
        .route(
            "/v4/sessions/{session_id}/players",
            get(handlers::list_players),
        )
        .route(
            "/v4/sessions/{session_id}/players/{guild_id}",
            get(handlers::get_player)
                .patch(handlers::update_player)
                .delete(handlers::delete_player),
        )
        .route(
            "/v4/sessions/{session_id}/players/{guild_id}/stats",
            get(handlers::player_stats),
        )
        .route(
            "/v4/sessions/{session_id}/players/{guild_id}/play",
            post(handlers::play_track),
        )
        .route(
            "/v4/sessions/{session_id}/players/{guild_id}/connect",
            post(handlers::connect_player),
        )
        .route(
            "/v4/sessions/{session_id}/players/{guild_id}/disconnect",
            post(handlers::disconnect_player),
        )
        .route(
            "/v4/sessions/{session_id}/players/{guild_id}/destroy",
            post(handlers::destroy_player),
        )
        .route(
            "/v4/sessions/{session_id}/players/{guild_id}/stop",
            post(handlers::stop_player),
        )
        .route(
            "/v4/sessions/{session_id}/players/{guild_id}/pause",
            post(handlers::pause_player),
        )
        .route(
            "/v4/sessions/{session_id}/players/{guild_id}/resume",
            post(handlers::resume_player),
        )
        .route(
            "/v4/sessions/{session_id}/players/{guild_id}/seek",
            post(handlers::seek_player),
        )
        .route(
            "/v4/sessions/{session_id}/players/{guild_id}/volume",
            post(handlers::set_volume),
        )
        .route(
            "/v4/sessions/{session_id}/players/{guild_id}/filters",
            post(handlers::set_filters),
        )
        .route(
            "/v4/sessions/{session_id}/players/{guild_id}/changeSlider",
            post(handlers::change_slider),
        )
        .route("/v4/websocket", get(websocket_handler))
        .with_state(state)
}

use std::sync::Arc;

use axum::{
    middleware,
    routing::{get, patch, post},
    Router,
};

use crate::{auth, handlers, headers, state::AppState, ws};

pub fn router(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/version", get(handlers::version))
        .route("/v4/websocket", get(ws::websocket_handler))
        .route("/v4/info", get(handlers::info).head(handlers::info_head))
        .route("/v4/stats", get(handlers::stats))
        .route(
            "/v4/routeplanner/status",
            get(handlers::routeplanner_status),
        )
        .route(
            "/v4/routeplanner/free/all",
            post(handlers::routeplanner_free_all),
        )
        .route(
            "/v4/routeplanner/free/address",
            post(handlers::routeplanner_free_address),
        )
        .route("/v4/loadtracks", get(handlers::loadtracks))
        .route("/v4/decodetrack", get(handlers::decodetrack))
        .route("/v4/decodetracks", post(handlers::decodetracks))
        .route("/v4/sessions/{session_id}", patch(handlers::patch_session))
        .route(
            "/v4/sessions/{session_id}/players",
            get(handlers::get_players),
        )
        .route(
            "/v4/sessions/{session_id}/players/{guild_id}",
            get(handlers::get_player)
                .patch(handlers::patch_player)
                .delete(handlers::destroy_player),
        )
        .route("/", get(handlers::root_stub).head(handlers::root_stub))
        .route(
            "/v3/websocket",
            get(handlers::root_stub).head(handlers::root_stub),
        )
        .fallback(handlers::fallback)
        .method_not_allowed_fallback(handlers::method_not_allowed)
        .layer(middleware::from_fn_with_state(state.clone(), auth::auth))
        .layer(middleware::from_fn(headers::add_api_version))
}

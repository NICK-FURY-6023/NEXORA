//! HTTP and WebSocket server bootstrap.

use std::{net::SocketAddr, sync::Arc, time::Duration};

use anyhow::Context;
use axum::{
    http::{header, HeaderValue},
    middleware as axum_middleware,
};
use tower_http::{
    cors::{AllowOrigin, Any, CorsLayer},
    trace::TraceLayer,
};
use tracing_subscriber::EnvFilter;

use crate::{
    api::{
        rest::{middleware, routes},
        AppState,
    },
    config::Config,
};

/// Build the application router with middleware enabled.
pub fn router(state: Arc<AppState>) -> axum::Router {
    let cors = cors_layer(&state);
    routes::router(Arc::clone(&state))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .layer(axum_middleware::from_fn_with_state(
            state,
            middleware::security_middleware,
        ))
        // Outermost: it must see the error responses produced by the security
        // middleware as well as the ones produced by the handlers.
        .layer(axum_middleware::from_fn(middleware::error_path_middleware))
}

/// Start the Lavalink-compatible node.
///
/// # Errors
///
/// Returns an error when configuration, networking, or server startup fails.
pub async fn run(config: Config) -> anyhow::Result<()> {
    initialize_tracing(&config);
    let address = config.server.socket_address()?;
    let state = AppState::new(config).await?;
    state.plugins.server_started().await?;
    state.events.notify_server_started().await;

    let app = router(Arc::clone(&state));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .with_context(|| format!("failed to bind HTTP server to {address}"))?;
    let local_address = listener.local_addr()?;
    tracing::info!(%local_address, "Lavalink node listening");

    let cleanup_state = Arc::clone(&state);
    let cleanup_task = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(15));
        loop {
            interval.tick().await;
            for (_session_id, guild_id) in cleanup_state.sessions.expired_players() {
                cleanup_state.playback.cancel(guild_id);
                cleanup_state.voice.disconnect(guild_id);
            }
            let expired = cleanup_state.sessions.remove_expired();
            if !expired.is_empty() {
                cleanup_state.refresh_metrics();
            }
            cleanup_state.rate_limiter.cleanup();
        }
    });

    let result = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .context("HTTP server failed");

    cleanup_task.abort();
    state.plugins.server_stopped().await?;
    state.events.notify_server_stopped().await;
    result
}

fn cors_layer(state: &AppState) -> CorsLayer {
    let origins = &state.config.server.cors.allowed_origins;
    let allow_origin = if origins.iter().any(|origin| origin == "*") {
        AllowOrigin::any()
    } else {
        let values = origins
            .iter()
            .filter_map(|origin| HeaderValue::from_str(origin).ok())
            .collect::<Vec<_>>();
        AllowOrigin::list(values)
    };
    CorsLayer::new()
        .allow_origin(allow_origin)
        .allow_methods(Any)
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
}

fn initialize_tracing(config: &Config) {
    let filter =
        EnvFilter::try_new(&config.logging.level).unwrap_or_else(|_| EnvFilter::new("info"));
    let result = if config.logging.json {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .json()
            .try_init()
    } else {
        tracing_subscriber::fmt().with_env_filter(filter).try_init()
    };
    if let Err(error) = result {
        eprintln!("failed to initialize logging: {error}");
    }
}

async fn shutdown_signal() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "failed to install shutdown signal handler");
    }
    tracing::info!("shutdown signal received");
}

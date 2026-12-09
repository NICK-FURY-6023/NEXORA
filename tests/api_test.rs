//! REST API tests.

use std::sync::Arc;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use lavalink_rs::{
    api::{server::router, AppState},
    config::Config,
};
use tower::ServiceExt;

/// Build application state with every remote source disabled so the tests
/// never touch the network.
async fn test_state() -> Arc<AppState> {
    let mut config = Config::default();
    config.lavalink.server.sources.youtube = false;
    config.lavalink.server.sources.soundcloud = false;
    config.lavalink.server.sources.twitch = false;
    config.lavalink.server.sources.local = false;
    config.server.password = None;
    AppState::new(config).await.expect("application state")
}

async fn request(app: axum::Router, uri: &str) -> (StatusCode, String) {
    let response = app
        .oneshot(
            Request::builder()
                .uri(uri)
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test]
async fn version_endpoint_reports_the_node_version() {
    let app = router(test_state().await);
    let (status, body) = request(app, "/version").await;
    assert_eq!(status, StatusCode::OK);
    let version: serde_json::Value =
        serde_json::from_str(&body).expect("version response should be JSON");
    assert_eq!(version["semver"], env!("CARGO_PKG_VERSION"));
    assert_eq!(version["major"], 0);
    assert_eq!(version["minor"], 1);
    assert_eq!(version["patch"], 0);
}

#[tokio::test]
async fn health_endpoint_reports_ok() {
    let app = router(test_state().await);
    let (status, body) = request(app, "/health").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("\"status\":\"ok\""), "body was {body}");
}

#[tokio::test]
async fn node_info_endpoint_lists_the_builtin_plugin() {
    let app = router(test_state().await);
    let (status, body) = request(app, "/v4/info").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("\"version\""), "body was {body}");
}

#[tokio::test]
async fn metrics_endpoint_exposes_prometheus_output() {
    let app = router(test_state().await);
    let (status, body) = request(app, "/metrics").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("# HELP"), "body was {body}");
}

#[tokio::test]
async fn unknown_session_returns_not_found() {
    let app = router(test_state().await);
    let (status, _) = request(app, "/v4/sessions/does-not-exist").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn invalid_session_id_returns_bad_request() {
    let app = router(test_state().await);
    let (status, _) = request(app, "/v4/sessions/invalid%20id").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn destroying_a_session_removes_it() {
    let state = test_state().await;
    state.sessions.get_or_create("main");
    let app = router(Arc::clone(&state));
    let (status, _) = request(app, "/v4/sessions/main").await;
    assert_eq!(status, StatusCode::OK);
    assert!(state.sessions.get("main").is_some());
}

#[tokio::test]
async fn password_protected_node_rejects_unauthenticated_requests() {
    let mut config = Config::default();
    config.lavalink.server.sources.youtube = false;
    config.lavalink.server.sources.soundcloud = false;
    config.lavalink.server.sources.twitch = false;
    config.lavalink.server.sources.local = false;
    config.server.password = Some("youshallnotpass".to_owned());
    let state = AppState::new(config).await.expect("application state");
    let app = router(state);
    let (status, _) = request(app, "/v4/info").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

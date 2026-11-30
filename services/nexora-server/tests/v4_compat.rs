//! Lavalink v4 / NodeLink route replica proof.
//!
//! A Lavalink-compatible client uses `/v4/*` paths. Before this layer those
//! paths returned 404 even though the same handlers were mounted under
//! `/nexora/*`. Each row here is a route that must exist for a real client.

use std::collections::HashMap;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use nexora_server::{AppState, RuntimeMetrics, build_router};
use nexora_session::{NexoraSessionManager, SessionManager};
use nexora_source_framework::SourceRegistry;
use tower::ServiceExt;

const ENCODED: &str = "QAAAYgMAF0RyZXNkZW4sIGRlbiAxNS4wNS4yMDA1ABVQcm9qZWt0bmFtZSBVbmJla2FubnQAAAAAAAAAAAAKMTg2NTk1MjQ0NwAAAAAAD2JhbmRjYW1wLXB1YmxpYwAAAAAAAAAA";

fn test_state() -> AppState {
    AppState {
        sessions: Arc::new(SessionManager::new()),
        nexora_sessions: Arc::new(NexoraSessionManager::new()),
        sources: Arc::new(SourceRegistry::new()),
        password: None,
        metrics: Arc::new(RuntimeMetrics::default()),
        audio: Arc::new(tokio::sync::RwLock::new(HashMap::new())),
        voice_sockets: Arc::new(tokio::sync::RwLock::new(HashMap::new())),
        raw_streaming: false,
        plugins: Arc::new(tokio::sync::RwLock::new(HashMap::new())),
    }
}

async fn call(app: &axum::Router, method: &str, path: &str, body: String) -> (StatusCode, String) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(path)
                .header("Content-Type", "application/json")
                .header("User-Id", "1")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 64 * 1024)
        .await
        .unwrap();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test]
async fn lavalink_v4_rest_routes_are_mounted() {
    let app = build_router(test_state());
    let rows: Vec<(&str, String, String, StatusCode)> = vec![
        ("GET", "/version".to_owned(), String::new(), StatusCode::OK),
        ("GET", "/v4/info".to_owned(), String::new(), StatusCode::OK),
        ("GET", "/v4/stats".to_owned(), String::new(), StatusCode::OK),
        (
            "GET",
            "/v4/loadtracks?identifier=x".to_owned(),
            String::new(),
            StatusCode::OK,
        ),
        (
            "GET",
            "/v4/sourceproviders".to_owned(),
            String::new(),
            StatusCode::OK,
        ),
        (
            "GET",
            "/v4/routeplanner/status".to_owned(),
            String::new(),
            StatusCode::NO_CONTENT,
        ),
        (
            "GET",
            format!("/v4/decodetrack?encodedTrack={ENCODED}"),
            String::new(),
            StatusCode::OK,
        ),
        (
            "POST",
            "/v4/decodetracks".to_owned(),
            format!(r#"{{"tracks":["{ENCODED}"]}}"#),
            StatusCode::OK,
        ),
        (
            "POST",
            "/v4/sessions".to_owned(),
            "{}".to_owned(),
            StatusCode::CREATED,
        ),
    ];
    for (method, path, body, expected) in rows {
        let (actual, text) = call(&app, method, &path, body).await;
        assert_ne!(
            actual,
            StatusCode::NOT_FOUND,
            "{method} {path} must be mounted: {text}"
        );
        assert_eq!(
            actual, expected,
            "{method} {path} returned {actual}: {text}"
        );
    }
}

#[tokio::test]
async fn lavalink_v4_session_routes_are_mounted() {
    let app = build_router(test_state());
    let (status, body) = call(&app, "POST", "/v4/sessions", "{}".into()).await;
    assert_eq!(status, StatusCode::CREATED, "session create: {body}");
    let id = serde_json::from_str::<serde_json::Value>(&body)
        .unwrap()
        .get("sessionId")
        .and_then(|value| value.as_str())
        .unwrap()
        .to_owned();

    let (status, text) = call(&app, "GET", &format!("/v4/sessions/{id}"), String::new()).await;
    assert_eq!(status, StatusCode::OK, "get session: {text}");
    let (status, text) = call(
        &app,
        "GET",
        &format!("/v4/sessions/{id}/players"),
        String::new(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "players list: {text}");
}

#[tokio::test]
async fn lavalink_v4_websocket_route_is_mounted() {
    let app = build_router(test_state());
    let (status, _) = call(&app, "GET", "/v4/websocket", String::new()).await;
    assert_ne!(
        status,
        StatusCode::NOT_FOUND,
        "/v4/websocket must be mounted"
    );
}

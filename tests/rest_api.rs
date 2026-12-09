//! Lavalink v4 REST API integration tests.

mod common;

use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
};
use serde_json::{json, Value};
use tower::ServiceExt;

use common::test_config;
use lavalink_rs::api::{server::router, AppState};

async fn request(
    state: std::sync::Arc<AppState>,
    method: &str,
    uri: &str,
    authorization: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(authorization) = authorization {
        builder = builder.header(header::AUTHORIZATION, authorization);
    }
    let request = if let Some(body) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .expect("request should build")
    } else {
        builder.body(Body::empty()).expect("request should build")
    };

    let response = router(state)
        .oneshot(request)
        .await
        .expect("route should respond");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should read");
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("response should be JSON")
    };
    (status, body)
}

#[tokio::test]
async fn version_is_public_but_info_requires_authentication() {
    let state = AppState::new(test_config(Some("secret")))
        .await
        .expect("state should initialize");

    let (status, body) = request(state.clone(), "GET", "/version", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.get("major").is_some());

    let (status, _) = request(state.clone(), "GET", "/v4/info", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, body) = request(
        state,
        "GET",
        "/v4/info",
        Some("Basic YW55dGhpbmc6c2VjcmV0"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["jvm"], false);
    assert!(body["sourceManagers"].is_array());
}

#[tokio::test]
async fn decodes_tracks_and_manages_player_state() {
    let state = AppState::new(test_config(None))
        .await
        .expect("state should initialize");
    state.sessions.get_or_create_player("main", 123);
    let track = common::test_track();

    let (status, decoded) = request(
        state.clone(),
        "POST",
        "/v4/decodetrack",
        None,
        Some(json!({ "encodedTrack": track.encoded })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(decoded["info"]["identifier"], "test-track");
    assert_eq!(decoded["pluginInfo"]["sourceName"], "test");

    let (status, player) = request(
        state.clone(),
        "GET",
        "/v4/sessions/main/players/123",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(player["guildId"], "123");
    assert_eq!(player["state"]["volume"], 100);
    assert_eq!(player["state"]["paused"], false);
    assert!(player["filters"].is_object());

    let (status, updated) = request(
        state.clone(),
        "PATCH",
        "/v4/sessions/main/players/123",
        None,
        Some(json!({
            "volume": 55,
            "filters": {
                "volume": 0.75,
                "equalizer": [{ "band": 0, "gain": 2.0 }]
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["state"]["volume"], 55);
    assert_eq!(updated["filters"]["volume"], 0.75);

    let (status, players) = request(
        state.clone(),
        "GET",
        "/v4/sessions/main/players",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(players.as_array().map(Vec::len), Some(1));

    let (status, _) = request(state, "DELETE", "/v4/sessions/main/players/123", None, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn rejects_malformed_encoded_tracks() {
    let state = AppState::new(test_config(None))
        .await
        .expect("state should initialize");
    let (status, body) = request(
        state,
        "POST",
        "/v4/decodetrack",
        None,
        Some(json!({ "encodedTrack": "not-base64!" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "Bad Request");
    assert!(
        body["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty()),
        "unexpected message: {body}"
    );
}

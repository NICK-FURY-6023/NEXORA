use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use lavalink_config::{Config, WsConfig, DEFAULT_FILTERS};
use lavalink_server::{app, state::AppState};
use serde_json::Value;
use std::sync::Arc;
use tower::ServiceExt;

fn test_config() -> Config {
    Config {
        bind_addr: "127.0.0.1:0".parse().expect("test address"),
        password: "test-password-123".to_owned(),
        all_sources_disabled: true,
        player_update_interval_secs: 5,
        connect_timeout_ms: 3000,
        filters: DEFAULT_FILTERS
            .iter()
            .map(|value| (*value).to_owned())
            .collect(),
        ws: WsConfig::default(),
    }
}

async fn request(
    method: Method,
    path: &str,
    body: Option<&str>,
    authorization: Option<&str>,
) -> (StatusCode, axum::http::HeaderMap, axum::body::Bytes) {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(authorization) = authorization {
        builder = builder.header(header::AUTHORIZATION, authorization);
    }
    if body.is_some() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }
    let state = Arc::new(AppState::new(test_config()));
    let response = app(state)
        .oneshot(
            builder
                .body(Body::from(body.unwrap_or("").to_owned()))
                .expect("request"),
        )
        .await
        .expect("response");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    (status, headers, bytes)
}

async fn json_request(
    method: Method,
    path: &str,
    body: Option<&str>,
    authorization: Option<&str>,
) -> (StatusCode, axum::http::HeaderMap, Value) {
    let (status, headers, bytes) = request(method, path, body, authorization).await;
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("json body")
    };
    (status, headers, value)
}

#[tokio::test]
async fn version_requires_exact_bearer() {
    let (status, _, body) = request(Method::GET, "/version", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(body.is_empty());

    let (status, _, body) = request(Method::GET, "/version", None, Some("wrong")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(body.is_empty());

    let (status, _, body) = request(
        Method::GET,
        "/version",
        None,
        Some("Bearer test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(body.is_empty());

    let (status, _, body) = request(Method::GET, "/version", None, Some("test-password-123")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(&body[..], b"4.3.0");
}

#[tokio::test]
async fn info_matches_reference_shape() {
    let (status, headers, body) =
        json_request(Method::GET, "/v4/info", None, Some("test-password-123")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(headers.get("lavalink-api-version").unwrap(), "4");

    assert_eq!(body["version"]["semver"], "4.3.0");
    assert_eq!(body["version"]["major"], 4);
    assert_eq!(body["version"]["minor"], 3);
    assert_eq!(body["version"]["patch"], 0);
    assert_eq!(body["version"]["preRelease"], "");
    assert_eq!(body["buildTime"], 1_797_034_288_266i64);
    assert_eq!(body["git"]["branch"], "HEAD");
    assert_eq!(body["git"]["commit"], "cb2b3b4");
    assert_eq!(body["git"]["commitTime"], 1_797_032_839_000i64);
    assert_eq!(body["jvm"], "17.0.21.1");
    assert_eq!(body["lavaplayer"], "2.2.7");
    assert_eq!(body["sourceManagers"], serde_json::json!([]));
    assert_eq!(
        body["filters"],
        serde_json::json!([
            "volume",
            "equalizer",
            "karaoke",
            "timescale",
            "tremolo",
            "vibrato",
            "distortion",
            "rotation",
            "channelMix",
            "lowPass"
        ])
    );
    assert_eq!(body["plugins"], serde_json::json!([]));
}

#[tokio::test]
async fn head_info_has_empty_body() {
    let (status, headers, body) =
        request(Method::HEAD, "/v4/info", None, Some("test-password-123")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert!(body.is_empty());
}

#[tokio::test]
async fn stats_has_reference_shape() {
    let (status, _, body) =
        json_request(Method::GET, "/v4/stats", None, Some("test-password-123")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["frameStats"], Value::Null);
    assert_eq!(body["players"], 0);
    assert_eq!(body["playingPlayers"], 0);
    assert!(body["uptime"].as_u64().is_some());
    assert!(body["cpu"]["cores"].as_u64().unwrap() > 0);
    assert!(body["memory"]["allocated"].as_u64().unwrap() > 0);
    assert!(body["memory"]["free"].as_u64().unwrap() > 0);
    assert!(body["memory"]["used"].as_u64().unwrap() > 0);
    assert!(body["memory"]["reservable"].as_u64().unwrap() > 0);
}

#[tokio::test]
async fn routeplanner_endpoints_match_reference() {
    let (status, _, body) = request(
        Method::GET,
        "/v4/routeplanner/status",
        None,
        Some("test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(body.is_empty());

    let (status, _, body) = request(
        Method::POST,
        "/v4/routeplanner/free/all",
        None,
        Some("test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    let value: Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(value["message"], "Can't access disabled route planner");
    assert_eq!(value["path"], "/v4/routeplanner/free/all");
}

#[tokio::test]
async fn routeplanner_free_address_malformed_is_400() {
    let (status, _, body) = request(
        Method::POST,
        "/v4/routeplanner/free/address",
        Some("{"),
        Some("test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let value: Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(value["status"], 400);
    assert_eq!(value["error"], "Bad Request");
    assert_eq!(value["message"], "Bad Request");
    assert_eq!(value["path"], "/v4/routeplanner/free/address");
}

#[tokio::test]
async fn loadtracks_contract() {
    let (status, _, body) = request(
        Method::GET,
        "/v4/loadtracks",
        None,
        Some("test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let value: Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(
        value["message"],
        "Required parameter 'identifier' is not present."
    );

    let (status, _, body) = request(
        Method::GET,
        "/v4/loadtracks?identifier=ytsearch%3Atest",
        None,
        Some("test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(&body[..], br#"{"loadType":"empty","data":null}"#);

    let (status, _, body) = request(
        Method::GET,
        "/v4/loadtracks?identifier=https%3A%2F%2Fexample.com%2Ftest",
        None,
        Some("test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(&body[..], br#"{"loadType":"empty","data":null}"#);
}

#[tokio::test]
async fn decodetrack_contract() {
    let (status, _, body) = request(
        Method::GET,
        "/v4/decodetrack?encodedTrack=notbase64",
        None,
        Some("test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    let value: Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(
        value["message"],
        "Request processing failed: java.lang.IllegalArgumentException: Last unit does not have enough valid bits"
    );

    let (status, _, body) = request(
        Method::GET,
        "/v4/decodetrack",
        None,
        Some("test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let value: Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(value["message"], "No track to decode provided");
}

#[tokio::test]
async fn decodetracks_contract() {
    let (status, _, body) = request(
        Method::POST,
        "/v4/decodetracks",
        Some("[]"),
        Some("test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let value: Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(value["message"], "No tracks to decode provided");

    let (status, _, body) = request(
        Method::POST,
        "/v4/decodetracks",
        Some("{\"tracks\":\"x\"}"),
        Some("test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let value: Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(value["message"], "Bad Request");

    let (status, _, body) = request(
        Method::POST,
        "/v4/decodetracks",
        Some("{"),
        Some("test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let value: Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(value["message"], "Bad Request");

    let (status, _, body) = request(
        Method::POST,
        "/v4/decodetracks",
        None,
        Some("test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let value: Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(value["message"], "Bad Request");
}

#[tokio::test]
async fn unknown_route_and_method() {
    let (status, _, body) = request(
        Method::GET,
        "/does-not-exist",
        None,
        Some("test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let value: Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(value["message"], "No endpoint GET /does-not-exist.");

    let (status, headers, body) = request(
        Method::PUT,
        "/v4/info",
        Some("{}"),
        Some("test-password-123"),
    )
    .await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(headers.get(header::ALLOW).unwrap(), "GET");
    let value: Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(value["message"], "Method 'PUT' is not supported.");
}

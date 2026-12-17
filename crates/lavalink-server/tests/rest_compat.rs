//! First-slice REST compatibility tests.
//!
//! Expected values are transcribed from the 23334 G1 captures
//! (`captures/normalized/20261215T073027Z/R01..R30`). Volatile fields
//! (timestamp, uptime, memory, CPU) are shape-checked, never value-checked.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use lavalink_config::{Config, WsConfig, DEFAULT_FILTERS};
use lavalink_server::state::AppState;
use serde_json::Value;
use tower::ServiceExt;

const PASSWORD: &str = "test-password";

fn state() -> Arc<AppState> {
    Arc::new(AppState::new(Config {
        bind_addr: "127.0.0.1:0".parse().expect("addr"),
        password: PASSWORD.to_owned(),
        all_sources_disabled: true,
        player_update_interval_secs: 5,
        connect_timeout_ms: 3000,
        filters: DEFAULT_FILTERS
            .iter()
            .map(|value| (*value).to_owned())
            .collect(),
        ws: WsConfig::default(),
    }))
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Reply {
    fn text(&self) -> &str {
        std::str::from_utf8(&self.body).expect("utf-8 capture")
    }

    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).expect("json capture")
    }
}

async fn send(request: Request<Body>) -> Reply {
    let state = state();
    let router = lavalink_server::app(state);
    let response = router.oneshot(request).await.expect("infallible");
    let status = response.status();
    let headers = response.headers().clone();
    let body = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    assert_eq!(
        headers
            .get("lavalink-api-version")
            .and_then(|value| value.to_str().ok()),
        Some("4"),
        "every response carries Lavalink-Api-Version: 4"
    );
    Reply {
        status,
        headers,
        body: body.to_vec(),
    }
}

fn get(path: &str) -> Request<Body> {
    Request::builder()
        .uri(path)
        .header(header::AUTHORIZATION, PASSWORD)
        .body(Body::empty())
        .expect("request")
}

fn post_json(path: &str, body: &str) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(path)
        .header(header::AUTHORIZATION, PASSWORD)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_owned()))
        .expect("request")
}

fn assert_envelope(reply: &Reply, status: u16, error: &str, message: &str, path: &str) {
    assert_eq!(reply.status.as_u16(), status);
    let body = reply.json();
    assert!(body["timestamp"].is_u64(), "timestamp is numeric millis");
    assert_eq!(body["status"], status);
    assert_eq!(body["error"], error);
    assert_eq!(body["message"], message);
    assert_eq!(body["path"], path);
    assert_eq!(body.as_object().expect("object").len(), 5);
}

#[tokio::test]
async fn missing_auth_is_401_empty() {
    let reply = send(
        Request::builder()
            .uri("/version")
            .body(Body::empty())
            .expect("request"),
    )
    .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert!(reply.body.is_empty());
}

#[tokio::test]
async fn wrong_and_bearer_auth_are_403_empty() {
    for value in ["wrong", "", "Bearer test-password"] {
        let reply = send(
            Request::builder()
                .uri("/version")
                .header(header::AUTHORIZATION, value)
                .body(Body::empty())
                .expect("request"),
        )
        .await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "value {value:?}");
        assert!(reply.body.is_empty());
    }
}

#[tokio::test]
async fn version_is_plain_text_latin1() {
    let reply = send(get("/version")).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.text(), "4.3.0");
    assert_eq!(
        reply
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok()),
        Some("text/plain;charset=ISO-8859-1")
    );
}

#[tokio::test]
async fn info_matches_captured_profile() {
    let reply = send(get("/v4/info")).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(
        reply.text(),
        r#"{"version":{"semver":"4.3.0","major":4,"minor":3,"patch":0,"preRelease":""},"buildTime":1797034288266,"git":{"branch":"HEAD","commit":"cb2b3b4","commitTime":1797032839000},"jvm":"17.0.21.1","lavaplayer":"2.2.7","sourceManagers":[],"filters":["volume","equalizer","karaoke","timescale","tremolo","vibrato","distortion","rotation","channelMix","lowPass"],"plugins":[]}"#
    );
}

#[tokio::test]
async fn stats_has_captured_shape() {
    let reply = send(get("/v4/stats")).await;
    assert_eq!(reply.status, StatusCode::OK);
    let body = reply.json();
    assert!(body["frameStats"].is_null());
    assert_eq!(body["players"], 0);
    assert_eq!(body["playingPlayers"], 0);
    assert!(body["uptime"].is_u64());
    for field in ["free", "used", "allocated", "reservable"] {
        assert!(body["memory"][field].is_u64(), "memory.{field}");
    }
    assert!(body["cpu"]["cores"].is_u64());
    assert!(body["cpu"]["systemLoad"].is_f64());
    assert!(body["cpu"]["lavalinkLoad"].is_f64());
}

#[tokio::test]
async fn routeplanner_status_is_204_empty() {
    let reply = send(get("/v4/routeplanner/status")).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert!(reply.body.is_empty());
}

#[tokio::test]
async fn routeplanner_free_all_500() {
    let reply = send(
        Request::builder()
            .method("POST")
            .uri("/v4/routeplanner/free/all")
            .header(header::AUTHORIZATION, PASSWORD)
            .body(Body::empty())
            .expect("request"),
    )
    .await;
    assert_envelope(
        &reply,
        500,
        "Internal Server Error",
        "Can't access disabled route planner",
        "/v4/routeplanner/free/all",
    );
}

#[tokio::test]
async fn routeplanner_free_address_malformed_400() {
    let reply = send(post_json("/v4/routeplanner/free/address", "notjson")).await;
    assert_envelope(
        &reply,
        400,
        "Bad Request",
        "Bad Request",
        "/v4/routeplanner/free/address",
    );
}

#[tokio::test]
async fn loadtracks_disabled_sources_empty() {
    let reply = send(get("/v4/loadtracks?identifier=ytsearch:test")).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.text(), r#"{"loadType":"empty","data":null}"#);
}

#[tokio::test]
async fn loadtracks_missing_identifier_400() {
    let reply = send(get("/v4/loadtracks")).await;
    assert_envelope(
        &reply,
        400,
        "Bad Request",
        "Required parameter 'identifier' is not present.",
        "/v4/loadtracks",
    );
}

#[tokio::test]
async fn decodetrack_missing_400() {
    let reply = send(get("/v4/decodetrack")).await;
    assert_envelope(
        &reply,
        400,
        "Bad Request",
        "No track to decode provided",
        "/v4/decodetrack",
    );
}

#[tokio::test]
async fn decodetrack_invalid_base64_500() {
    let reply = send(get("/v4/decodetrack?encodedTrack=notbase64")).await;
    assert_envelope(
        &reply,
        500,
        "Internal Server Error",
        "Request processing failed: java.lang.IllegalArgumentException: Last unit does not have enough valid bits",
        "/v4/decodetrack",
    );
}

#[tokio::test]
async fn decodetracks_empty_array_400() {
    let reply = send(post_json("/v4/decodetracks", r#"{"tracks":[]}"#)).await;
    assert_envelope(
        &reply,
        400,
        "Bad Request",
        "No tracks to decode provided",
        "/v4/decodetracks",
    );
}

#[tokio::test]
async fn decodetracks_malformed_400() {
    let reply = send(post_json("/v4/decodetracks", "x")).await;
    assert_envelope(
        &reply,
        400,
        "Bad Request",
        "Bad Request",
        "/v4/decodetracks",
    );
}

#[tokio::test]
async fn root_and_old_websocket_are_200_empty() {
    for path in ["/", "/v3/websocket"] {
        let reply = send(get(path)).await;
        assert_eq!(reply.status, StatusCode::OK, "{path}");
        assert!(reply.body.is_empty(), "{path}");
    }
}

#[tokio::test]
async fn disabled_metrics_and_unknown_route_are_404() {
    assert_envelope(
        &send(get("/metrics")).await,
        404,
        "Not Found",
        "No endpoint GET /metrics.",
        "/metrics",
    );
    assert_envelope(
        &send(get("/does-not-exist")).await,
        404,
        "Not Found",
        "No endpoint GET /does-not-exist.",
        "/does-not-exist",
    );
}

#[tokio::test]
async fn wrong_method_is_405_with_allow() {
    let reply = send(
        Request::builder()
            .method("PUT")
            .uri("/v4/info")
            .header(header::AUTHORIZATION, PASSWORD)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .expect("request"),
    )
    .await;
    assert_envelope(
        &reply,
        405,
        "Method Not Allowed",
        "Method 'PUT' is not supported.",
        "/v4/info",
    );
    assert_eq!(
        reply
            .headers
            .get(header::ALLOW)
            .and_then(|value| value.to_str().ok()),
        Some("GET")
    );
}

#[tokio::test]
async fn head_info_is_200_empty_json() {
    let reply = send(
        Request::builder()
            .method("HEAD")
            .uri("/v4/info")
            .header(header::AUTHORIZATION, PASSWORD)
            .body(Body::empty())
            .expect("request"),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK);
    assert!(reply.body.is_empty());
    assert_eq!(
        reply
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok()),
        Some("application/json")
    );
}

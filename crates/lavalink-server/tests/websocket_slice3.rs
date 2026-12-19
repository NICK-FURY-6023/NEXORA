//! WebSocket integration tests (WT-01..WT-15, WT-17..WT-20, WT-22..WT-24a,
//! WT-27, approved hardening). In-process axum server on 127.0.0.1:0.

use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use lavalink_config::{Config, WsConfig, DEFAULT_FILTERS};
use lavalink_protocol::{Track, TrackInfo};
use lavalink_server::{app, state::AppState};
use serde_json::Value;
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::{self, client::IntoClientRequest, Error, Message};
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};
use tower::ServiceExt;
use tracing_subscriber::fmt::writer::MakeWriter;

const PASSWORD: &str = "ws-test-password";

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;
type Headers = Vec<(String, String)>;

struct Ctx {
    state: Arc<AppState>,
    addr: SocketAddr,
    stop_tx: Option<oneshot::Sender<()>>,
    server: Option<tokio::task::JoinHandle<()>>,
}

fn test_config() -> Config {
    Config {
        bind_addr: "127.0.0.1:0".parse().expect("addr"),
        password: PASSWORD.to_owned(),
        all_sources_disabled: true,
        player_update_interval_secs: 1,
        connect_timeout_ms: 3000,
        filters: DEFAULT_FILTERS.iter().map(|v| (*v).to_owned()).collect(),
        ws: WsConfig::default(),
    }
}

async fn start_with(update: impl FnOnce(&mut Config)) -> Ctx {
    let mut config = test_config();
    update(&mut config);
    let state = Arc::new(AppState::new(config));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("local addr");
    let (stop_tx, stop_rx) = oneshot::channel::<()>();
    let serve_state = state.clone();
    let server = tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            app(serve_state).into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            let _ = stop_rx.await;
        })
        .await;
    });
    Ctx {
        state,
        addr,
        stop_tx: Some(stop_tx),
        server: Some(server),
    }
}

async fn start() -> Ctx {
    start_with(|_| {}).await
}

impl Ctx {
    async fn stop(mut self) {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.server.take() {
            let _ = handle.await;
        }
    }

    async fn rest(&self, method: &str, uri: &str, body: &str) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("Authorization", PASSWORD)
            .header("content-type", "application/json")
            .body(Body::from(body.to_owned()))
            .expect("request");
        let response = app(self.state.clone())
            .oneshot(request)
            .await
            .expect("router response");
        let status = response.status();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        let json = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(Value::Null)
        };
        (status, json)
    }
}

fn build_request(addr: SocketAddr, headers: &[(&str, &str)]) -> tungstenite::http::Request<()> {
    let mut request = format!("ws://{addr}/v4/websocket")
        .into_client_request()
        .expect("client request");
    for (name, value) in headers {
        request.headers_mut().insert(
            tungstenite::http::HeaderName::from_bytes(name.as_bytes()).expect("header name"),
            tungstenite::http::HeaderValue::from_str(value).expect("header value"),
        );
    }
    request
}

struct Fail {
    status: u16,
    headers: Headers,
    body: Vec<u8>,
}

fn collect_headers(headers: &tungstenite::http::HeaderMap) -> Headers {
    headers
        .iter()
        .map(|(k, v)| {
            (
                k.as_str().to_owned(),
                v.to_str().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

async fn connect_result(addr: SocketAddr, headers: &[(&str, &str)]) -> Result<(Ws, Headers), Fail> {
    match connect_async(build_request(addr, headers)).await {
        Ok((ws, response)) => Ok((ws, collect_headers(response.headers()))),
        Err(Error::Http(response)) => {
            let status = response.status().as_u16();
            let headers = collect_headers(response.headers());
            let body = response.into_body().unwrap_or_default();
            Err(Fail {
                status,
                headers,
                body,
            })
        }
        Err(other) => panic!("unexpected connect error: {other:?}"),
    }
}

async fn connect_ok(addr: SocketAddr, headers: &[(&str, &str)]) -> (Ws, Headers) {
    connect_result(addr, headers)
        .await
        .unwrap_or_else(|fail| panic!("expected upgrade, got HTTP {}", fail.status))
}

async fn expect_fail(addr: SocketAddr, headers: &[(&str, &str)]) -> Fail {
    match connect_result(addr, headers).await {
        Ok(_) => panic!("expected HTTP error, got 101"),
        Err(fail) => fail,
    }
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

fn auth_headers() -> Vec<(&'static str, &'static str)> {
    vec![("Authorization", PASSWORD), ("User-Id", "123")]
}

fn valid_id(id: &str) -> bool {
    id.len() == 16
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn track(position: u64) -> Track {
    Track {
        encoded: "QAAA".to_owned(),
        info: TrackInfo {
            identifier: "id".to_owned(),
            is_seekable: true,
            author: "a".to_owned(),
            length: 1000,
            is_stream: false,
            position,
            title: "t".to_owned(),
            uri: None,
            source_name: "test".to_owned(),
            artwork_url: None,
            isrc: None,
        },
        plugin_info: Value::Null,
        user_data: Value::Null,
    }
}

#[derive(Clone)]
struct CaptureWriter(Arc<Mutex<Vec<u8>>>);

impl io::Write for CaptureWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl MakeWriter<'_> for CaptureWriter {
    type Writer = Self;

    fn make_writer(&self) -> Self {
        self.clone()
    }
}

async fn next_message(ws: &mut Ws, wait: Duration) -> Option<Result<Message, Error>> {
    let deadline = tokio::time::Instant::now() + wait;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return None;
        }
        match tokio::time::timeout(remaining, ws.next()).await {
            Err(_) => return None,
            Ok(Some(Ok(Message::Ping(_)))) | Ok(Some(Ok(Message::Pong(_)))) => continue,
            Ok(other) => return other,
        }
    }
}

async fn next_json(ws: &mut Ws) -> Value {
    match next_message(ws, Duration::from_secs(3))
        .await
        .expect("frame within timeout")
        .expect("frame ok")
    {
        Message::Text(text) => serde_json::from_str(text.as_str()).expect("json frame"),
        other => panic!("expected text frame, got {other:?}"),
    }
}

async fn expect_close_code(ws: &mut Ws, wait: Duration) -> u16 {
    match next_message(ws, wait)
        .await
        .expect("close within timeout")
        .expect("frame ok")
    {
        Message::Close(Some(frame)) => u16::from(frame.code),
        Message::Close(None) => panic!("close without code"),
        Message::Text(text) => panic!("unexpected text before close: {}", text.as_str()),
        other => panic!("unexpected frame before close: {other:?}"),
    }
}

async fn wait_until(mut cond: impl FnMut() -> bool) {
    for _ in 0..200 {
        if cond() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("condition not met in time");
}

async fn open_ready(ctx: &Ctx, headers: &[(&str, &str)]) -> (Ws, Headers, Value) {
    let (mut ws, resp_headers) = connect_ok(ctx.addr, headers).await;
    let ready = next_json(&mut ws).await;
    assert_eq!(ready["op"], "ready");
    (ws, resp_headers, ready)
}

async fn patch_session(ctx: &Ctx, id: &str, body: &str) -> (StatusCode, Value) {
    ctx.rest("PATCH", &format!("/v4/sessions/{id}"), body).await
}

#[tokio::test]
async fn wt01_missing_password() {
    let ctx = start().await;
    let fail = expect_fail(ctx.addr, &[("User-Id", "1")]).await;
    assert_eq!(fail.status, 401);
    assert!(fail.body.is_empty());
    assert_eq!(header(&fail.headers, "lavalink-api-version"), Some("4"));
    assert_eq!(header(&fail.headers, "session-resumed"), None);
    ctx.stop().await;
}

#[tokio::test]
async fn wt02_wrong_password() {
    let ctx = start().await;
    let fail = expect_fail(ctx.addr, &[("Authorization", "wrong"), ("User-Id", "1")]).await;
    assert_eq!(fail.status, 401);
    assert!(fail.body.is_empty());
    assert_eq!(header(&fail.headers, "session-resumed"), None);
    ctx.stop().await;
}

#[tokio::test]
async fn wt03_wt04_user_id_prechecks() {
    let ctx = start().await;
    let fail = expect_fail(ctx.addr, &[("Authorization", PASSWORD)]).await;
    assert_eq!(fail.status, 400);
    assert!(fail.body.is_empty());
    assert_eq!(header(&fail.headers, "session-resumed"), None);

    let fail = expect_fail(ctx.addr, &[("Authorization", PASSWORD), ("User-Id", "")]).await;
    assert_eq!(fail.status, 400);

    let fail = expect_fail(ctx.addr, &[("Authorization", PASSWORD), ("User-Id", "0")]).await;
    assert_eq!(fail.status, 400);
    assert_eq!(header(&fail.headers, "session-resumed"), None);
    ctx.stop().await;
}

#[tokio::test]
async fn wt05_non_numeric_user_id_closes_1011_without_ready() {
    let ctx = start().await;
    let (mut ws, headers) =
        connect_ok(ctx.addr, &[("Authorization", PASSWORD), ("User-Id", "abc")]).await;
    assert_eq!(header(&headers, "session-resumed"), Some("false"));
    assert_eq!(header(&headers, "lavalink-api-version"), Some("4"));
    assert_eq!(
        expect_close_code(&mut ws, Duration::from_secs(2)).await,
        1011
    );
    assert_eq!(ctx.state.sessions.stats_live().0, 0);
    drop(ws);
    wait_until(|| ctx.state.sessions.stats_live() == (0, 0)).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt06_new_session_ready_first_and_id_shape() {
    let ctx = start().await;
    for _ in 0..100 {
        let (mut ws, headers) = connect_ok(ctx.addr, &auth_headers()).await;
        assert_eq!(header(&headers, "session-resumed"), Some("false"));
        let ready = next_json(&mut ws).await;
        assert_eq!(ready["op"], "ready");
        assert_eq!(ready["resumed"], false);
        let id = ready["sessionId"].as_str().expect("sessionId");
        assert!(valid_id(id), "bad id {id:?}");
        let stats = next_json(&mut ws).await;
        assert_eq!(stats["op"], "stats");
        assert!(stats["frameStats"].is_null());
        let _ = ws.close(None).await;
    }

    let barrier = Arc::new(tokio::sync::Barrier::new(16));
    let mut handles = Vec::new();
    for _ in 0..16 {
        let addr = ctx.addr;
        let barrier = barrier.clone();
        handles.push(tokio::spawn(async move {
            barrier.wait().await;
            let (mut ws, headers) = connect_ok(addr, &auth_headers()).await;
            assert_eq!(header(&headers, "session-resumed"), Some("false"));
            let ready = next_json(&mut ws).await;
            assert_eq!(ready["op"], "ready");
            assert_eq!(ready["resumed"], false);
            assert!(valid_id(ready["sessionId"].as_str().expect("id")));
            let stats = next_json(&mut ws).await;
            assert_eq!(stats["op"], "stats");
            let _ = ws.close(None).await;
        }));
    }
    for handle in handles {
        handle.await.expect("task");
    }
    ctx.stop().await;
}

#[tokio::test]
async fn wt07_wt08_wt09_reconnect_without_valid_resume() {
    let ctx = start().await;
    // WT-07: reconnect without Session-Id.
    let (mut ws, _, ready1) = open_ready(&ctx, &auth_headers()).await;
    let id1 = ready1["sessionId"].as_str().expect("id").to_owned();
    let _ = ws.close(None).await;
    wait_until(|| ctx.state.sessions.get(&id1).is_none()).await;
    let (mut ws, headers, ready2) = open_ready(&ctx, &auth_headers()).await;
    let id2 = ready2["sessionId"].as_str().expect("id").to_owned();
    assert_eq!(header(&headers, "session-resumed"), Some("false"));
    assert!(valid_id(&id2));
    assert_ne!(id2, id1);
    let _ = ws.close(None).await;
    wait_until(|| ctx.state.sessions.get(&id2).is_none()).await;

    // WT-08: reconnect with Session-Id of a non-resumable (removed) session.
    let mut headers = auth_headers();
    headers.push(("Session-Id", &id1));
    let (mut ws, resp_headers, ready) = open_ready(&ctx, &headers).await;
    assert_eq!(header(&resp_headers, "session-resumed"), Some("false"));
    let _ = ws.close(None).await;
    let first = {
        let (mut ws2, h2, ready3) = open_ready(&ctx, &auth_headers()).await;
        let id3 = ready3["sessionId"].as_str().expect("id").to_owned();
        let r = next_json(&mut ws2).await;
        assert_eq!(r["op"], "stats");
        let _ = ws2.close(None).await;
        (h2, id3)
    };
    assert_eq!(header(&first.0, "session-resumed"), Some("false"));
    assert_ne!(ready["sessionId"], first.1.as_str());
    let _ = ws.close(None).await;

    // WT-09: unknown random Session-Id + Resume: true.
    let mut headers = auth_headers();
    headers.push(("Session-Id", "zzzzzzzzzzzzzzzz"));
    headers.push(("Resume", "true"));
    let (mut ws, resp_headers, ready) = open_ready(&ctx, &headers).await;
    assert_eq!(header(&resp_headers, "session-resumed"), Some("false"));
    assert_eq!(ready["resumed"], false);
    assert!(valid_id(ready["sessionId"].as_str().expect("id")));
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt10_wt15_resume_retains_players() {
    let ctx = start().await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    assert!(ctx.state.sessions.seed_player_track(&id, 42, track(123)));
    let (status, _) = ctx
        .rest(
            "PATCH",
            &format!("/v4/sessions/{id}/players/42"),
            r#"{"volume":55}"#,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = patch_session(&ctx, &id, r#"{"resuming":true,"timeout":60}"#).await;
    assert_eq!(status, StatusCode::OK);
    let _ = ws.close(None).await;
    wait_until(|| {
        ctx.state.sessions.get(&id).is_some_and(|e| {
            matches!(
                e.state,
                lavalink_server::session_store::SessionState::Resumable { .. }
            )
        })
    })
    .await;

    let mut headers = auth_headers();
    headers.push(("Session-Id", &id));
    let (mut ws, resp_headers) = connect_ok(ctx.addr, &headers).await;
    assert_eq!(header(&resp_headers, "session-resumed"), Some("true"));
    let ready = next_json(&mut ws).await;
    assert_eq!(ready["op"], "ready");
    assert_eq!(ready["resumed"], true);
    assert_eq!(ready["sessionId"], id.as_str());
    let update = next_json(&mut ws).await;
    assert_eq!(update["op"], "playerUpdate");
    assert_eq!(update["guildId"], "42");
    assert_eq!(update["state"]["position"], 123);

    let (status, players) = ctx
        .rest("GET", &format!("/v4/sessions/{id}/players"), "")
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(players.as_array().expect("players").len(), 1);
    let (status, player) = ctx
        .rest("GET", &format!("/v4/sessions/{id}/players/42"), "")
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(player["volume"], 55);
    assert_eq!(player["guildId"], "42");
    assert_eq!(player["track"]["info"]["position"], 123);
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt11_resume_default_timeout() {
    let ctx = start().await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let (status, json) = patch_session(&ctx, &id, r#"{"resuming":true}"#).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["resuming"], true);
    assert_eq!(json["timeout"], 60);
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt12_resume_timeout_expiry() {
    let ctx = start().await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let (status, _) = patch_session(&ctx, &id, r#"{"resuming":true,"timeout":1}"#).await;
    assert_eq!(status, StatusCode::OK);
    let _ = ws.close(None).await;
    wait_until(|| ctx.state.sessions.get(&id).is_none()).await;

    let mut headers = auth_headers();
    headers.push(("Session-Id", &id));
    let (mut ws, resp_headers, ready) = open_ready(&ctx, &headers).await;
    assert_eq!(header(&resp_headers, "session-resumed"), Some("false"));
    assert_eq!(ready["resumed"], false);
    assert_ne!(ready["sessionId"], id.as_str());
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt13_inbound_text_ignored_and_liveness_via_player_update() {
    let ctx = start().await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let _ = next_json(&mut ws).await; // immediate stats
    assert!(ctx.state.sessions.seed_player_track(&id, 7, track(0)));
    ws.send(Message::Text("hello".into())).await.expect("send");
    ws.send(Message::Text("{not json".into()))
        .await
        .expect("send");

    let mut saw_update = false;
    let deadline = tokio::time::Instant::now() + Duration::from_millis(2500);
    while tokio::time::Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let Some(msg) = next_message(&mut ws, remaining).await else {
            break;
        };
        match msg.expect("frame ok") {
            Message::Text(text) => {
                let value: Value = serde_json::from_str(text.as_str()).expect("valid json");
                match value["op"].as_str() {
                    Some("playerUpdate") => {
                        assert_eq!(value["guildId"], "7");
                        saw_update = true;
                        break;
                    }
                    Some("stats") => {}
                    other => panic!("unexpected op {other:?}"),
                }
            }
            other => panic!("unexpected frame {other:?}"),
        }
    }
    assert!(saw_update, "playerUpdate liveness frame did not arrive");
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt14_non_resumable_close_removes_session() {
    let ctx = start().await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let _ = ws.close(None).await;
    wait_until(|| ctx.state.sessions.get(&id).is_none()).await;
    let (status, json) = ctx
        .rest("GET", &format!("/v4/sessions/{id}/players"), "")
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(json["message"]
        .as_str()
        .is_some_and(|m| m.contains("Session not found")));

    let mut headers = auth_headers();
    headers.push(("Session-Id", &id));
    let (mut ws, resp_headers, ready) = open_ready(&ctx, &headers).await;
    assert_eq!(header(&resp_headers, "session-resumed"), Some("false"));
    assert_ne!(ready["sessionId"], id.as_str());
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt17_concurrent_resume_claim() {
    let ctx = start().await;
    for _round in 0..8 {
        let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
        let id = ready_f["sessionId"].as_str().expect("id").to_owned();
        assert!(ctx.state.sessions.seed_player_track(&id, 3, track(0)));
        let (status, _) = patch_session(&ctx, &id, r#"{"resuming":true,"timeout":60}"#).await;
        assert_eq!(status, StatusCode::OK);
        let _ = ws.close(None).await;
        wait_until(|| {
            ctx.state.sessions.get(&id).is_some_and(|e| {
                matches!(
                    e.state,
                    lavalink_server::session_store::SessionState::Resumable { .. }
                )
            })
        })
        .await;

        let barrier = Arc::new(tokio::sync::Barrier::new(2));
        let mut handles = Vec::new();
        for _ in 0..2 {
            let addr = ctx.addr;
            let id = id.clone();
            let barrier = barrier.clone();
            handles.push(tokio::spawn(async move {
                let mut headers = auth_headers();
                headers.push(("Session-Id", &id));
                barrier.wait().await;
                let (mut ws, resp_headers) = connect_ok(addr, &headers).await;
                let header_value = header(&resp_headers, "session-resumed")
                    .expect("session-resumed")
                    .to_owned();
                let ready = next_json(&mut ws).await;
                (header_value, ready, ws)
            }));
        }
        let mut wins = 0;
        for handle in handles {
            let (header_value, ready, mut ws) = handle.await.expect("task");
            let resumed = ready["resumed"].as_bool().expect("resumed");
            assert_eq!(header_value == "true", resumed, "header must match ready");
            if resumed {
                wins += 1;
                assert_eq!(ready["sessionId"], id.as_str());
            } else {
                assert_ne!(ready["sessionId"], id.as_str());
            }
            let _ = ws.close(None).await;
        }
        assert_eq!(wins, 1, "exactly one claim must win");
        let (_, players) = ctx
            .rest("GET", &format!("/v4/sessions/{id}/players"), "")
            .await;
        assert_eq!(players.as_array().map(|a| a.len()), Some(1));
    }
    ctx.stop().await;
}

#[tokio::test]
async fn wt18_serialized_writes_and_frame_validity() {
    let ctx = start().await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let _ = next_json(&mut ws).await; // stats
    assert!(ctx.state.sessions.seed_player_track(&id, 1, track(0)));
    assert!(ctx.state.sessions.seed_player_track(&id, 2, track(0)));

    let mut ops = Vec::new();
    let deadline = tokio::time::Instant::now() + Duration::from_millis(2400);
    while tokio::time::Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let Some(msg) = next_message(&mut ws, remaining).await else {
            break;
        };
        match msg.expect("frame") {
            Message::Text(text) => {
                let value: Value = serde_json::from_str(text.as_str()).expect("valid json");
                let op = value["op"].as_str().expect("op").to_owned();
                assert!(op == "playerUpdate" || op == "stats");
                if op == "playerUpdate" {
                    let guild = value["guildId"].as_str().expect("guildId");
                    assert!(guild == "1" || guild == "2");
                    assert_eq!(value["state"]["connected"], false);
                    assert_eq!(value["state"]["ping"], -1);
                }
                ops.push(op);
            }
            other => panic!("unexpected frame {other:?}"),
        }
    }
    assert!(
        ops.iter().filter(|op| *op == "playerUpdate").count() >= 2,
        "expected playerUpdate frames, saw {ops:?}"
    );
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt19_player_update_presence_and_resume() {
    let ctx = start().await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let _ = next_json(&mut ws).await; // stats
    assert!(ctx.state.sessions.seed_player_track(&id, 9, track(0)));
    // First playerUpdate arrives (immediate or next interval).
    let mut seen = false;
    for _ in 0..4 {
        let frame = next_json(&mut ws).await;
        if frame["op"] == "playerUpdate" {
            seen = true;
            break;
        }
    }
    assert!(seen, "no playerUpdate while live");
    let (status, _) = patch_session(&ctx, &id, r#"{"resuming":true,"timeout":60}"#).await;
    assert_eq!(status, StatusCode::OK);
    let _ = ws.close(None).await;
    wait_until(|| {
        ctx.state.sessions.get(&id).is_some_and(|e| {
            matches!(
                e.state,
                lavalink_server::session_store::SessionState::Resumable { .. }
            )
        })
    })
    .await;
    // While paused there is no live owner; wait past one interval and confirm
    // the session stays Resumable with its player intact.
    assert!(!ctx.state.sessions.is_live_owned_by(&id, 1));
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(matches!(
        ctx.state.sessions.get(&id).map(|e| e.state),
        Some(lavalink_server::session_store::SessionState::Resumable { .. })
    ));
    assert_eq!(ctx.state.sessions.track_players(&id).len(), 1);

    let mut headers = auth_headers();
    headers.push(("Session-Id", &id));
    let (mut ws, resp_headers, ready) = open_ready(&ctx, &headers).await;
    assert_eq!(header(&resp_headers, "session-resumed"), Some("true"));
    assert_eq!(ready["resumed"], true);
    let mut resumed_update = false;
    for _ in 0..6 {
        let frame = next_json(&mut ws).await;
        if frame["op"] == "playerUpdate" {
            resumed_update = true;
            break;
        }
    }
    assert!(resumed_update, "no playerUpdate after resume");
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt20_graceful_shutdown_closes_1001() {
    let ctx = start().await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let _ = next_json(&mut ws).await; // stats
    assert!(ctx.state.sessions.seed_player_track(&id, 5, track(0)));
    ctx.state.shutdown();
    let code = expect_close_code(&mut ws, Duration::from_secs(2)).await;
    assert_eq!(code, 1001);
    wait_until(|| ctx.state.sessions.get(&id).is_none()).await;
    let (status, _) = ctx
        .rest("GET", &format!("/v4/sessions/{id}/players"), "")
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    ctx.stop().await;
}

#[tokio::test]
async fn wt22_rest_patch_timeout_zero_regression() {
    let ctx = start().await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let (status, json) = patch_session(&ctx, &id, r#"{"timeout":0}"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(json["message"]
        .as_str()
        .is_some_and(|m| m.contains("Timeout must be greater than 0")));
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt23_rest_patch_while_resumable_returns_404_without_rearming() {
    let ctx = start().await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let (status, _) = patch_session(&ctx, &id, r#"{"resuming":true,"timeout":1}"#).await;
    assert_eq!(status, StatusCode::OK);
    let _ = ws.close(None).await;
    wait_until(|| {
        ctx.state.sessions.get(&id).is_some_and(|e| {
            matches!(
                e.state,
                lavalink_server::session_store::SessionState::Resumable { .. }
            )
        })
    })
    .await;

    // Paused sessions are not visible through REST; original 1 s timer remains.
    let (status, json) = patch_session(&ctx, &id, r#"{"timeout":10}"#).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(json["message"]
        .as_str()
        .is_some_and(|m| m.contains("Session not found")));
    wait_until(|| ctx.state.sessions.get(&id).is_none()).await;

    let mut headers = auth_headers();
    headers.push(("Session-Id", &id));
    let (mut ws, resp_headers, ready) = open_ready(&ctx, &headers).await;
    assert_eq!(header(&resp_headers, "session-resumed"), Some("false"));
    assert_eq!(ready["resumed"], false);
    assert_ne!(ready["sessionId"], id.as_str());
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt24_rest_patch_while_resumable_returns_404_and_resume_keeps_players() {
    let ctx = start().await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    assert!(ctx.state.sessions.seed_player_track(&id, 1, track(0)));
    let (status, _) = patch_session(&ctx, &id, r#"{"resuming":true,"timeout":60}"#).await;
    assert_eq!(status, StatusCode::OK);
    let _ = ws.close(None).await;
    wait_until(|| {
        ctx.state.sessions.get(&id).is_some_and(|e| {
            matches!(
                e.state,
                lavalink_server::session_store::SessionState::Resumable { .. }
            )
        })
    })
    .await;

    for body in [r#"{"resuming":true}"#, r#"{"resuming":true,"timeout":0}"#] {
        let (status, json) = patch_session(&ctx, &id, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(json["message"]
            .as_str()
            .is_some_and(|m| m.contains("Session not found")));
    }
    assert!(matches!(
        ctx.state.sessions.get(&id).map(|e| e.state),
        Some(lavalink_server::session_store::SessionState::Resumable { .. })
    ));
    let (status, _) = ctx
        .rest("GET", &format!("/v4/sessions/{id}/players"), "")
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let mut headers = auth_headers();
    headers.push(("Session-Id", &id));
    let (mut ws, resp_headers, ready) = open_ready(&ctx, &headers).await;
    assert_eq!(header(&resp_headers, "session-resumed"), Some("true"));
    assert_eq!(ready["resumed"], true);
    assert_eq!(ready["sessionId"], id.as_str());
    let (_, players) = ctx
        .rest("GET", &format!("/v4/sessions/{id}/players"), "")
        .await;
    assert_eq!(players.as_array().map(|a| a.len()), Some(1));
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt27_live_and_resumable_stats_rest_and_ws() {
    let ctx = start().await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let _ = next_json(&mut ws).await; // stats 0/0
    assert!(ctx.state.sessions.seed_player_track(&id, 1, track(0)));
    let (_, stats) = ctx.rest("GET", "/v4/stats", "").await;
    assert_eq!(stats["players"], 1);
    assert_eq!(stats["playingPlayers"], 1);
    let (status, _) = patch_session(&ctx, &id, r#"{"resuming":true,"timeout":60}"#).await;
    assert_eq!(status, StatusCode::OK);
    let _ = ws.close(None).await;
    wait_until(|| {
        ctx.state.sessions.get(&id).is_some_and(|e| {
            matches!(
                e.state,
                lavalink_server::session_store::SessionState::Resumable { .. }
            )
        })
    })
    .await;

    // Paused session excluded from REST stats.
    let (_, stats) = ctx.rest("GET", "/v4/stats", "").await;
    assert_eq!(stats["players"], 0);
    assert_eq!(stats["playingPlayers"], 0);
    // New live connection's immediate WS stats excludes the paused session.
    let (mut other, other_headers, _) = open_ready(&ctx, &auth_headers()).await;
    assert_eq!(header(&other_headers, "session-resumed"), Some("false"));
    let ws_stats = next_json(&mut other).await;
    assert_eq!(ws_stats["op"], "stats");
    assert_eq!(ws_stats["players"], 0);
    assert_eq!(ws_stats["playingPlayers"], 0);
    let _ = other.close(None).await;

    // Resume: live-only counts return to 1/1 in WS stats and REST.
    let mut headers = auth_headers();
    headers.push(("Session-Id", &id));
    let (mut ws, resp_headers) = connect_ok(ctx.addr, &headers).await;
    assert_eq!(header(&resp_headers, "session-resumed"), Some("true"));
    let ready = next_json(&mut ws).await;
    assert_eq!(ready["resumed"], true);
    let update = next_json(&mut ws).await;
    assert_eq!(update["op"], "playerUpdate");
    assert_eq!(update["guildId"], "1");
    // No immediate stats frame on resume (periodic 60 s schedule preserved).
    assert!(next_message(&mut ws, Duration::from_millis(300))
        .await
        .is_none());
    let (_, stats) = ctx.rest("GET", "/v4/stats", "").await;
    assert_eq!(stats["players"], 1);
    assert_eq!(stats["playingPlayers"], 1);
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn hardening_binary_frame_closes_1003() {
    let ctx = start().await;
    let (mut ws, _, _) = open_ready(&ctx, &auth_headers()).await;
    let _ = next_json(&mut ws).await; // stats
    ws.send(Message::Binary(vec![1u8, 2, 3].into()))
        .await
        .expect("send binary");
    assert_eq!(
        expect_close_code(&mut ws, Duration::from_secs(2)).await,
        1003
    );
    ctx.stop().await;
}

#[tokio::test]
async fn hardening_inbound_text_rate_limit_closes_1008() {
    let ctx = start_with(|config| config.ws.max_inbound_messages = 3).await;
    let (mut ws, _, _) = open_ready(&ctx, &auth_headers()).await;
    let _ = next_json(&mut ws).await; // stats
    for _ in 0..3 {
        ws.send(Message::Text("ignored".into()))
            .await
            .expect("send ignored text");
    }
    // The fourth text crosses the limit; the server closes with 1008.
    ws.send(Message::Text("ignored".into()))
        .await
        .expect("send over-limit text");
    assert_eq!(
        expect_close_code(&mut ws, Duration::from_secs(2)).await,
        1008
    );
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn hardening_inbound_text_byte_limit_closes() {
    let ctx = start_with(|config| {
        config.ws.max_message_bytes = 1024;
        config.ws.max_frame_bytes = 512;
    })
    .await;
    let (mut ws, _, _) = open_ready(&ctx, &auth_headers()).await;
    let _ = next_json(&mut ws).await; // stats
    ws.send(Message::Text("x".repeat(2048).into()))
        .await
        .expect("send oversized text");
    // Axum wraps the tungstenite protocol error; the server closes with its
    // generic internal-error code while still enforcing the byte limit.
    assert_eq!(
        expect_close_code(&mut ws, Duration::from_secs(2)).await,
        1011
    );
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn hardening_capacity_warning_is_logged() {
    let logs = Arc::new(Mutex::new(Vec::new()));
    let _ = tracing_subscriber::fmt()
        .with_writer(CaptureWriter(logs.clone()))
        .with_max_level(tracing::Level::WARN)
        .try_init();
    let ctx = start_with(|config| config.ws.max_sessions = 1).await;
    let (mut ws, _) = connect_ok(ctx.addr, &auth_headers()).await;
    let _ = next_json(&mut ws).await; // stats
    let (mut ws2, _) = connect_ok(ctx.addr, &auth_headers()).await;
    assert_eq!(
        expect_close_code(&mut ws2, Duration::from_secs(2)).await,
        1008
    );
    let log = String::from_utf8_lossy(&logs.lock().unwrap()).into_owned();
    assert!(
        log.contains("session capacity exhausted"),
        "missing capacity warning: {log}"
    );
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn hardening_connection_limit_returns_503() {
    let ctx = start_with(|config| config.ws.max_connections = 1).await;
    let (mut ws, _) = connect_ok(ctx.addr, &auth_headers()).await;
    let _ = next_json(&mut ws).await;
    let fail = expect_fail(ctx.addr, &auth_headers()).await;
    assert_eq!(fail.status, 503);
    assert!(fail.body.is_empty());
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn hardening_auth_failure_rate_limit_returns_429() {
    let ctx = start_with(|config| {
        config.ws.auth_max_failures = 2;
        config.ws.auth_window_secs = 300;
    })
    .await;
    let fail = expect_fail(ctx.addr, &[("User-Id", "1")]).await;
    assert_eq!(fail.status, 401);
    let fail = expect_fail(ctx.addr, &[("Authorization", "wrong"), ("User-Id", "1")]).await;
    assert_eq!(fail.status, 401);
    let fail = expect_fail(ctx.addr, &auth_headers()).await;
    assert_eq!(fail.status, 429);
    ctx.stop().await;
}

#[tokio::test]
async fn cross_session_event_isolation() {
    let ctx = start().await;
    let (mut ws_a, _, ready_a) = open_ready(&ctx, &auth_headers()).await;
    let id_a = ready_a["sessionId"].as_str().expect("id").to_owned();
    let _ = next_json(&mut ws_a).await;
    assert!(ctx.state.sessions.seed_player_track(&id_a, 1, track(0)));
    let (mut ws_b, _, _ready_b) = open_ready(&ctx, &auth_headers()).await;
    let _ = next_json(&mut ws_b).await; // stats
                                        // B has no players: nothing should arrive for it within >1 interval.
    let msg = next_message(&mut ws_b, Duration::from_millis(1500)).await;
    assert!(msg.is_none(), "unexpected cross-session frame: {msg:?}");
    // A still receives its own playerUpdate.
    let mut a_update = false;
    for _ in 0..4 {
        let frame = next_json(&mut ws_a).await;
        if frame["op"] == "playerUpdate" {
            a_update = true;
            break;
        }
    }
    assert!(a_update, "A did not receive its own playerUpdate");
    let _ = ws_a.close(None).await;
    let _ = ws_b.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt29_rest_access_is_live_only() {
    let ctx = start().await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let players_path = format!("/v4/sessions/{id}/players");
    let player_path = format!("/v4/sessions/{id}/players/1");
    // Live access succeeds.
    let (status, _) = ctx.rest("GET", &players_path, "").await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = ctx.rest("PATCH", &player_path, r#"{"volume":50}"#).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = ctx.rest("GET", &player_path, "").await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = patch_session(&ctx, &id, r#"{"resuming":true,"timeout":60}"#).await;
    assert_eq!(status, StatusCode::OK);
    let _ = ws.close(None).await;
    wait_until(|| {
        ctx.state.sessions.get(&id).is_some_and(|e| {
            matches!(
                e.state,
                lavalink_server::session_store::SessionState::Resumable { .. }
            )
        })
    })
    .await;

    async fn assert_rest_404(ctx: &Ctx, id: &str) {
        let players_path = format!("/v4/sessions/{id}/players");
        let player_path = format!("/v4/sessions/{id}/players/1");
        let calls = [
            ("GET", players_path.as_str(), ""),
            ("GET", player_path.as_str(), ""),
            ("PATCH", player_path.as_str(), r#"{"volume":10}"#),
            ("DELETE", player_path.as_str(), ""),
            ("PATCH", &format!("/v4/sessions/{id}"), r#"{"timeout":10}"#),
        ];
        for (method, path, body) in calls {
            let (status, json) = ctx.rest(method, path, body).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
            assert!(json["message"]
                .as_str()
                .is_some_and(|m| m.contains("Session not found")));
        }
    }

    assert_rest_404(&ctx, &id).await;
    // Claimed sessions are also invisible to REST.
    assert!(ctx.state.sessions.reserve_resume(&id, 9001));
    assert_rest_404(&ctx, &id).await;
    assert!(ctx.state.sessions.rollback_resume(&id, 9001));

    let mut headers = auth_headers();
    headers.push(("Session-Id", &id));
    let (mut ws, resp_headers, ready) = open_ready(&ctx, &headers).await;
    assert_eq!(header(&resp_headers, "session-resumed"), Some("true"));
    assert_eq!(ready["resumed"], true);
    let (status, _) = ctx.rest("GET", &players_path, "").await;
    assert_eq!(status, StatusCode::OK);
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt30_rest_filter_update_trackless_emits_player_update() {
    let ctx = start_with(|config| config.player_update_interval_secs = 60).await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let stats = next_json(&mut ws).await;
    assert_eq!(stats["op"], "stats");
    let (status, player) = ctx
        .rest(
            "PATCH",
            &format!("/v4/sessions/{id}/players/5"),
            r#"{"filters":{"volume":0.5}}"#,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(player["track"].is_null());
    let update = next_json(&mut ws).await;
    assert_eq!(update["op"], "playerUpdate");
    assert_eq!(update["guildId"], "5");
    assert_eq!(update["state"]["position"], 0);
    assert_eq!(update["state"]["connected"], false);
    assert_eq!(update["state"]["ping"], -1);
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt30_rest_position_update_emits_player_update_only_with_track() {
    let ctx = start_with(|config| config.player_update_interval_secs = 60).await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let _ = next_json(&mut ws).await; // stats
    assert!(ctx.state.sessions.seed_player_track(&id, 7, track(0)));
    let (status, player) = ctx
        .rest(
            "PATCH",
            &format!("/v4/sessions/{id}/players/7"),
            r#"{"position":5000}"#,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(player["state"]["position"], 5000);
    let mut saw = false;
    for _ in 0..4 {
        let frame = next_json(&mut ws).await;
        if frame["op"] == "playerUpdate"
            && frame["guildId"] == "7"
            && frame["state"]["position"] == 5000
        {
            saw = true;
            break;
        }
    }
    assert!(saw, "REST position update did not emit playerUpdate");

    // Trackless player: position mutation is accepted but emits no event.
    let (status, player) = ctx
        .rest(
            "PATCH",
            &format!("/v4/sessions/{id}/players/8"),
            r#"{"position":1234}"#,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(player["state"]["position"], 0);
    assert!(next_message(&mut ws, Duration::from_millis(250))
        .await
        .is_none());
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt30b_noreplace_nested_track_position_suppresses_position_event() {
    let ctx = start_with(|config| config.player_update_interval_secs = 60).await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let _ = next_json(&mut ws).await; // stats
    assert!(ctx.state.sessions.seed_player_track(&id, 9, track(0)));
    let path = format!("/v4/sessions/{id}/players/9?noReplace=true");

    let (status, player) = ctx
        .rest(
            "PATCH",
            &path,
            r#"{"track":{"encoded":"new-track"},"position":5000}"#,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(player["track"]["info"]["identifier"], "id");
    assert_eq!(player["state"]["position"], 0);
    assert!(
        next_message(&mut ws, Duration::from_millis(250))
            .await
            .is_none(),
        "noReplace nested track must not emit position update"
    );

    // Filters still justify one update, reporting the preserved position.
    let (status, player) = ctx
        .rest(
            "PATCH",
            &path,
            r#"{"track":{"encoded":"new-track"},"position":6000,"filters":{"volume":0.5},"volume":150}"#,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(player["track"]["info"]["identifier"], "id");
    assert_eq!(player["state"]["position"], 0);
    assert_eq!(player["volume"], 150);
    assert_eq!(player["filters"]["volume"], 0.5);
    let update = next_json(&mut ws).await;
    assert_eq!(update["op"], "playerUpdate");
    assert_eq!(update["guildId"], "9");
    assert_eq!(update["state"]["position"], 0);
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt30c_failed_track_replace_leaves_player_unchanged() {
    let ctx = start_with(|config| config.player_update_interval_secs = 60).await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let _ = next_json(&mut ws).await; // stats
    assert!(ctx.state.sessions.seed_player_track(&id, 9, track(100)));
    let path = format!("/v4/sessions/{id}/players/9");

    let (status, _) = ctx
        .rest("PATCH", &path, r#"{"volume":75,"filters":{"volume":0.25}}"#)
        .await;
    assert_eq!(status, StatusCode::OK);
    let _ = next_json(&mut ws).await; // baseline filters playerUpdate
    let (status, before) = ctx.rest("GET", &path, "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(before["track"]["info"]["identifier"], "id");
    assert_eq!(before["state"]["position"], 100);
    assert_eq!(before["volume"], 75);

    // Failed encoded replacement must not apply volume/filters/position.
    let (status, _) = ctx
        .rest(
            "PATCH",
            &path,
            r#"{"encodedTrack":"bad","volume":150,"filters":{"volume":0.5},"position":5000}"#,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
    let (status, after) = ctx.rest("GET", &path, "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(after["track"], before["track"]);
    assert_eq!(after["state"]["position"], before["state"]["position"]);
    assert_eq!(after["volume"], before["volume"]);
    assert_eq!(after["filters"], before["filters"]);
    assert!(
        next_message(&mut ws, Duration::from_millis(250))
            .await
            .is_none(),
        "failed replacement must not emit playerUpdate"
    );

    // Failed identifier replacement likewise mutates nothing.
    let (status, _) = ctx
        .rest(
            "PATCH",
            &path,
            r#"{"identifier":"other","volume":200,"filters":{"volume":0.9},"position":7000}"#,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
    let (status, after) = ctx.rest("GET", &path, "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(after["track"], before["track"]);
    assert_eq!(after["state"]["position"], before["state"]["position"]);
    assert_eq!(after["volume"], before["volume"]);
    assert_eq!(after["filters"], before["filters"]);
    assert!(
        next_message(&mut ws, Duration::from_millis(250))
            .await
            .is_none(),
        "failed identifier replacement must not emit playerUpdate"
    );
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt38_new_session_over_total_capacity_closes_1008_without_eviction() {
    let ctx = start_with(|config| config.ws.max_sessions = 1).await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let _ = next_json(&mut ws).await; // stats
    let (mut ws2, headers) = connect_ok(ctx.addr, &auth_headers()).await;
    assert_eq!(header(&headers, "session-resumed"), Some("false"));
    assert_eq!(
        expect_close_code(&mut ws2, Duration::from_secs(2)).await,
        1008
    );
    assert!(ctx.state.sessions.get(&id).is_some());
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt38_ws_resume_at_capacity_succeeds_without_eviction() {
    let ctx = start_with(|config| {
        config.ws.max_sessions = 2;
        config.ws.max_resumable_sessions = 1;
    })
    .await;

    let (mut ws_a, _, ready_a) = open_ready(&ctx, &auth_headers()).await;
    let a = ready_a["sessionId"].as_str().expect("a id").to_owned();
    let _ = next_json(&mut ws_a).await; // stats
    assert_eq!(
        patch_session(&ctx, &a, r#"{"resuming":true,"timeout":60}"#)
            .await
            .0,
        StatusCode::OK
    );
    // The live WebSocket must close for the session to become resumable; the
    // REST pause alone only records the intent until the connection detaches.
    let _ = ws_a.close(None).await;
    wait_until(|| {
        ctx.state.sessions.get(&a).is_some_and(|e| {
            matches!(
                e.state,
                lavalink_server::session_store::SessionState::Resumable { .. }
            )
        })
    })
    .await;

    // B occupies the second total-session slot and the one resumable slot is
    // already used by A, so B must be live (non-resumable) to stay inside.
    let (mut ws_b, _, ready_b) = open_ready(&ctx, &auth_headers()).await;
    let b = ready_b["sessionId"].as_str().expect("b id").to_owned();
    let _ = next_json(&mut ws_b).await; // stats

    // Resuming A at total capacity only claims/reuses A; B must not be evicted.
    let mut resume_headers = auth_headers();
    resume_headers.push(("Session-Id", a.as_str()));
    let (mut ws_c, response_headers, ready_c) = open_ready(&ctx, &resume_headers).await;
    assert_eq!(header(&response_headers, "session-resumed"), Some("true"));
    assert_eq!(ready_c["resumed"], true);
    assert_eq!(ready_c["sessionId"], a.as_str());
    assert!(ctx.state.sessions.get(&b).is_some(), "B was evicted");
    assert!(ctx.state.sessions.get(&b).is_some_and(|e| matches!(
        e.state,
        lavalink_server::session_store::SessionState::Live { .. }
    )));

    // A further new session still closes with 1008 while the total is full.
    let (mut ws_d, _) = connect_ok(ctx.addr, &auth_headers()).await;
    assert_eq!(
        expect_close_code(&mut ws_d, Duration::from_secs(2)).await,
        1008
    );

    let _ = ws_a.close(None).await;
    let _ = ws_b.close(None).await;
    let _ = ws_c.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt31_resume_emits_all_retained_players_without_immediate_stats() {
    let ctx = start_with(|config| config.player_update_interval_secs = 60).await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let _ = next_json(&mut ws).await; // stats
    assert!(ctx.state.sessions.seed_player_track(&id, 1, track(111)));
    assert!(ctx.state.sessions.seed_player_track(&id, 3, track(333)));
    let (status, _) = ctx
        .rest(
            "PATCH",
            &format!("/v4/sessions/{id}/players/2"),
            r#"{"volume":50}"#,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = patch_session(&ctx, &id, r#"{"resuming":true,"timeout":60}"#).await;
    assert_eq!(status, StatusCode::OK);
    let _ = ws.close(None).await;
    wait_until(|| {
        ctx.state.sessions.get(&id).is_some_and(|e| {
            matches!(
                e.state,
                lavalink_server::session_store::SessionState::Resumable { .. }
            )
        })
    })
    .await;

    let mut headers = auth_headers();
    headers.push(("Session-Id", &id));
    let (mut ws, resp_headers, ready) = open_ready(&ctx, &headers).await;
    assert_eq!(header(&resp_headers, "session-resumed"), Some("true"));
    assert_eq!(ready["resumed"], true);
    assert_eq!(ready["sessionId"], id.as_str());
    for (guild, position) in [("1", 111), ("2", 0), ("3", 333)] {
        let frame = next_json(&mut ws).await;
        assert_eq!(frame["op"], "playerUpdate");
        assert_eq!(frame["guildId"], guild);
        assert_eq!(frame["state"]["position"], position);
    }
    // No immediate stats frame (and no duplicate ticker round) on resume.
    assert!(next_message(&mut ws, Duration::from_millis(350))
        .await
        .is_none());

    // WT-32 integration: REST event after resume reaches the new owner only.
    let (status, _) = ctx
        .rest(
            "PATCH",
            &format!("/v4/sessions/{id}/players/4"),
            r#"{"filters":{"volume":0.25}}"#,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let update = next_json(&mut ws).await;
    assert_eq!(update["op"], "playerUpdate");
    assert_eq!(update["guildId"], "4");
    assert_eq!(update["state"]["position"], 0);
    let _ = ws.close(None).await;
    ctx.stop().await;
}

#[tokio::test]
async fn wt31_resume_without_players_sends_only_ready() {
    let ctx = start_with(|config| config.player_update_interval_secs = 60).await;
    let (mut ws, _, ready_f) = open_ready(&ctx, &auth_headers()).await;
    let id = ready_f["sessionId"].as_str().expect("id").to_owned();
    let (status, _) = patch_session(&ctx, &id, r#"{"resuming":true,"timeout":60}"#).await;
    assert_eq!(status, StatusCode::OK);
    let _ = ws.close(None).await;
    wait_until(|| {
        ctx.state.sessions.get(&id).is_some_and(|e| {
            matches!(
                e.state,
                lavalink_server::session_store::SessionState::Resumable { .. }
            )
        })
    })
    .await;
    let mut headers = auth_headers();
    headers.push(("Session-Id", &id));
    let (mut ws, _, ready) = open_ready(&ctx, &headers).await;
    assert_eq!(ready["resumed"], true);
    assert!(next_message(&mut ws, Duration::from_millis(350))
        .await
        .is_none());
    let _ = ws.close(None).await;
    ctx.stop().await;
}

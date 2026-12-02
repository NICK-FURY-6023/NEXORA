use crate::session;
use crate::session::WsFrame;
use axum::extract::{Path, Query, State, WebSocketUpgrade};
use axum::extract::ws::{Message, WebSocket};
use axum::routing::get;
use tokio::sync::broadcast;
use axum::Router;
use axum::Json;
use serde_json::Value;
use axum::http::StatusCode;
use axum::response::Response;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::OnceLock;

/// Per-frame push to a WebSocket client: a JSON event or a binary audio packet.
/// (Defined in `session` so the broadcast type lives next to the session that
/// constructs it.)

/// Minimal global config (zero-config defaults; no file/flag plumbing here).
#[derive(Clone)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub max_memory_gb: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config { host: "0.0.0.0".into(), port: 2333, max_memory_gb: 256 }
    }
}

pub struct AppState {
    pub sessions: HashMap<String, Arc<session::Session>>,
    pub config: Config,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        AppState { sessions: HashMap::new(), config }
    }

    pub fn session(&self, id: &str) -> Option<Arc<session::Session>> {
        self.sessions.get(id).cloned()
    }

    pub fn create_session(&mut self, id: &str) -> Arc<session::Session> {
        let s = Arc::new(session::Session::new(id));
        self.sessions.insert(id.to_string(), s.clone());
        s
    }

    pub fn remove_session(&mut self, id: &str) -> Option<Arc<session::Session>> {
        self.sessions.remove(id)
    }
}

impl Clone for AppState {
    fn clone(&self) -> Self {
        AppState { sessions: self.sessions.clone(), config: self.config.clone() }
    }
}

/// Single global instance of the app state, reachable from any WS connection
/// handler without pulling a state extractor through the upgrade filter.
static APP_STATE: OnceLock<Arc<AppState>> = OnceLock::new();

pub fn set_app_state(s: Arc<AppState>) {
    let _ = APP_STATE.set(s);
}

pub fn app_state() -> Option<Arc<AppState>> {
    APP_STATE.get().cloned()
}

// ---------------------------------------------------------------------------
// Router
// ---------------------------------------------------------------------------

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v4/info", get(info))
        .route("/v4/stats", get(stats))
        .route("/v4/version", get(version))
        .route("/v4/loadtracks", get(loadtracks))
        .route("/v4/sessions/{sessionId}/players", get(list_players))
        .route("/v4/sessions/{sessionId}", get(session_info))
        .route("/v4/routeplanner/status", get(routeplanner_status))
        .route("/api/v1/ready", get(api_v1_ready))
        .route("/v4/websocket", get(websocket))
        .with_state(Arc::new(AppState::new(Config::default())))
}

// ---------------------------------------------------------------------------
// Lavalink v4 REST handlers
// ---------------------------------------------------------------------------

async fn info() -> Json<Value> {
    Json(serde_json::json!({ "X-Lavalink-Version": env!("CARGO_PKG_VERSION") }))
}

async fn stats() -> Json<Value> {
    Json(serde_json::json!({ "version": env!("CARGO_PKG_VERSION"), "players": 0 }))
}

async fn version() -> Json<Value> {
    Json(serde_json::json!(env!("CARGO_PKG_VERSION")))
}

async fn loadtracks(
    Query(q): Query<HashMap<String, String>>,
) -> Json<Value> {
    let tracks = q.get("identifier").map(|id| {
        serde_json::json!([{
            "identifier": id,
            "loadType": "track",
            "info": { "identifier": id }
        }])
    }).unwrap_or_else(|| serde_json::json!([]));

    Json(serde_json::json!({ "loadResult": "OK", "tracks": tracks, "playableTracks": 0 }))
}

// A WS client is a "player" with no audio; session_info reports it.
async fn list_players(
    State(state): State<Arc<AppState>>,
    Path(session_id): Path<String>,
) -> (StatusCode, Json<Value>) {
    let players = state
        .session(&session_id)
        .map(|s| {
            s.players.keys().map(|g| serde_json::json!({ "guildId": g })).collect::<Vec<_>>()
        })
        .unwrap_or_default();
    (StatusCode::OK, Json(serde_json::json!({ "players": players })))
}

// A WS client is a "session" (trackless).
async fn session_info(
    State(state): State<Arc<AppState>>,
    Path(session_id): Path<String>,
) -> (StatusCode, Json<Value>) {
    match state.session(&session_id) {
        Some(s) => (StatusCode::OK, Json(serde_json::json!({
            "sessionId": s.session_id(), "players": s.players.len()
        }))),
        None => (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "not found" }))),
    }
}

async fn routeplanner_status() -> Json<Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

// ---------------------------------------------------------------------------
// Native /api/v1 surface (stateless in the canonical build)
// ---------------------------------------------------------------------------

async fn api_v1_ready() -> Json<Value> {
    Json(serde_json::json!({ "status": "ready" }))
}

// ---------------------------------------------------------------------------
// WebSocket endpoints (Lavalink v4 handshake + push)
// ---------------------------------------------------------------------------

/// Upgrade endpoint: performs the Lavalink WS handshake and hands each
/// connection off to `serve` (the per-connection read loop).
async fn websocket(ws: WebSocketUpgrade) -> Response {
    // Hold the app-state on the upgrade so each connection can look up the
    // session it has joined — the upgrade filter is NOT a request-part extractor.
    ws.on_upgrade(move |socket| serve(socket))
}

/// A single client's read loop: the client sends a `ready` op carrying the
/// session id, after which this socket is wired into that session's push
/// channel and `serve_loop` pushes session events + audio out.
async fn serve(mut socket: WebSocket) {
    if let Some(Ok(Message::Text(text))) = socket.recv().await {
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            let d = v.get("d").cloned().unwrap_or(Value::Object(serde_json::Map::new()));
            let sid = d
                .get("sessionId")
                .or_else(|| d.get("session_id"))
                .and_then(|s| s.as_str())
                .unwrap_or("");

            if let Some(state) = app_state() {
                if let Some(session) = state.session(sid) {
                    let ws_rx = session.subscribe_ws();
                    let _ = serve_loop(socket, ws_rx).await;
                }
            }
        }
    }
}

/// Sends session events + audio frames to an attached WebSocket client.
async fn serve_loop(mut socket: WebSocket, mut rx: broadcast::Receiver<session::WsFrame>) {
    while let Ok(f) = rx.recv().await {
        match f {
            WsFrame::Event(v) => {
                if socket.send(Message::Text(v.to_string().into())).await.is_err() {
                    break;
                }
            }
            WsFrame::Audio(b) => {
                if socket.send(Message::Binary(b.into())).await.is_err() {
                    break;
                }
            }
        }
    }
}
//! WebSocket lifecycle (Slice 3): handshake auth/pre-check, atomic session
//! resume reservation, single-owner writer task, and approved hardening.

use std::{
    net::SocketAddr,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

use axum::{
    extract::{
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
        ConnectInfo, State,
    },
    http::{header::HeaderName, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use lavalink_protocol::stats::Stats;
use serde::Serialize;
use tokio::sync::{mpsc, watch};

use crate::{
    handlers::stats_payload,
    session_store::ConnId,
    state::{AppState, ConnectionSlot},
};

const USER_ID: HeaderName = HeaderName::from_static("user-id");
const SESSION_ID: HeaderName = HeaderName::from_static("session-id");
const CLIENT_NAME: HeaderName = HeaderName::from_static("client-name");
const SESSION_RESUMED: HeaderName = HeaderName::from_static("session-resumed");

/// Overflow/backpressure close code (Rust hardening choice, not 4.3.0 parity).
const CLOSE_POLICY: u16 = 1008;
const CLOSE_BINARY_UNSUPPORTED: u16 = 1003;
const CLOSE_GOING_AWAY: u16 = 1001;
const CLOSE_INTERNAL: u16 = 1011;

#[derive(Serialize)]
struct ReadyFrame<'a> {
    op: &'static str,
    resumed: bool,
    #[serde(rename = "sessionId")]
    session_id: &'a str,
}

#[derive(Serialize)]
struct StatsFrame<'a> {
    op: &'static str,
    #[serde(flatten)]
    stats: &'a Stats,
}

#[derive(Serialize)]
struct PlayerUpdateState {
    time: u64,
    position: u64,
    connected: bool,
    ping: i64,
}

#[derive(Serialize)]
struct PlayerUpdateFrame<'a> {
    op: &'static str,
    state: PlayerUpdateState,
    #[serde(rename = "guildId")]
    guild_id: &'a str,
}

fn empty_response(status: StatusCode) -> Response {
    (status, axum::body::Body::empty()).into_response()
}

fn header_str(headers: &HeaderMap, name: &HeaderName) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

pub async fn websocket_handler(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    let ip = peer.ip();
    if !state.auth_allowed(ip) {
        return empty_response(StatusCode::TOO_MANY_REQUESTS);
    }

    // WS differs from REST: missing OR different raw Authorization -> 401.
    let authorized = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        == Some(state.config.password.as_str());
    if !authorized {
        state.record_auth_failure(ip);
        return empty_response(StatusCode::UNAUTHORIZED);
    }

    let user_id_raw = header_str(&headers, &USER_ID);
    let parsed_user_id = match user_id_raw.as_deref() {
        None => return empty_response(StatusCode::BAD_REQUEST),
        Some("") => return empty_response(StatusCode::BAD_REQUEST),
        Some(raw) => match raw.parse::<i64>() {
            Ok(0) => return empty_response(StatusCode::BAD_REQUEST),
            Ok(value) => Some(value),
            Err(_) => None,
        },
    };

    let Some(slot) = state.try_acquire_connection() else {
        return empty_response(StatusCode::SERVICE_UNAVAILABLE);
    };

    let conn = state.next_connection_id();
    let requested_session = header_str(&headers, &SESSION_ID);
    let client_name = header_str(&headers, &CLIENT_NAME);

    // Atomic pre-upgrade reservation; its result is the truthful header value.
    // The guard rolls the claim back if the upgrade response is never accepted.
    let claimed = match (parsed_user_id, requested_session.as_deref()) {
        (Some(_), Some(id)) if state.sessions.reserve_resume(id, conn) => Some((
            id.to_owned(),
            ClaimGuard {
                state: state.clone(),
                id: id.to_owned(),
                conn,
                armed: true,
            },
        )),
        _ => None,
    };
    let claimed_header = claimed.is_some();

    let ws_config = state.config.ws.clone();
    let mut response = upgrade
        .max_message_size(ws_config.max_message_bytes)
        .max_frame_size(ws_config.max_frame_bytes)
        .on_upgrade(move |socket| {
            run_connection(
                state,
                socket,
                conn,
                parsed_user_id,
                client_name,
                requested_session,
                claimed,
                slot,
            )
        });
    response.headers_mut().insert(
        SESSION_RESUMED,
        HeaderValue::from_static(if claimed_header { "true" } else { "false" }),
    );
    response
}

struct ClaimGuard {
    state: Arc<AppState>,
    id: String,
    conn: ConnId,
    armed: bool,
}

impl ClaimGuard {
    fn commit(&mut self) -> bool {
        let ok = self
            .state
            .sessions
            .commit_resume(&self.id, self.conn)
            .is_some();
        if ok {
            self.armed = false;
        }
        ok
    }
}

impl Drop for ClaimGuard {
    fn drop(&mut self) {
        if self.armed {
            self.state.sessions.rollback_resume(&self.id, self.conn);
        }
    }
}

fn enqueue(
    tx: &mpsc::Sender<String>,
    queued_bytes: &AtomicUsize,
    limit_bytes: usize,
    frame: String,
) -> bool {
    let len = frame.len();
    let current = queued_bytes.load(Ordering::Relaxed);
    if current.saturating_add(len) > limit_bytes {
        return false;
    }
    queued_bytes.fetch_add(len, Ordering::Relaxed);
    if tx.try_send(frame).is_err() {
        queued_bytes.fetch_sub(len, Ordering::Relaxed);
        return false;
    }
    true
}

fn stats_frame(state: &AppState) -> Option<String> {
    let stats = stats_payload(state);
    serde_json::to_string(&StatsFrame {
        op: "stats",
        stats: &stats,
    })
    .ok()
}

fn ready_frame(session_id: &str, resumed: bool) -> Option<String> {
    serde_json::to_string(&ReadyFrame {
        op: "ready",
        resumed,
        session_id,
    })
    .ok()
}

fn player_update_frame(guild_id: u64, position: u64) -> Option<String> {
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0);
    let guild_id = guild_id.to_string();
    serde_json::to_string(&PlayerUpdateFrame {
        op: "playerUpdate",
        state: PlayerUpdateState {
            time,
            position,
            connected: false,
            ping: -1,
        },
        guild_id: &guild_id,
    })
    .ok()
}

async fn send_close(socket: &mut WebSocket, slow: Duration, code: u16) {
    let frame = Message::Close(Some(CloseFrame {
        code,
        reason: "".into(),
    }));
    let _ = tokio::time::timeout(slow, socket.send(frame)).await;
}

#[allow(clippy::too_many_arguments)]
async fn run_connection(
    state: Arc<AppState>,
    mut socket: WebSocket,
    conn: ConnId,
    user_id: Option<i64>,
    client_name: Option<String>,
    requested_session: Option<String>,
    mut claimed: Option<(String, ClaimGuard)>,
    slot: ConnectionSlot,
) {
    let _slot = slot;
    let slow = Duration::from_millis(state.config.ws.slow_client_ms);

    // Non-numeric User-Id: accepted upgrade then 1011 with no ready frame.
    let Some(user_id) = user_id else {
        send_close(&mut socket, slow, CLOSE_INTERNAL).await;
        return;
    };

    let (session_id, resumed) = match claimed.as_mut() {
        Some((id, guard)) => {
            if !guard.commit() {
                // Header already said resumed=true; never emit a diverging ready.
                send_close(&mut socket, slow, CLOSE_INTERNAL).await;
                return;
            }
            (id.clone(), true)
        }
        None => (state.sessions.create(user_id, client_name, conn), false),
    };
    let _ = &requested_session;

    let ws_config = state.config.ws.clone();
    let (tx, mut rx) = mpsc::channel::<String>(ws_config.writer_queue_messages.max(1));
    let queued_bytes = Arc::new(AtomicUsize::new(0));
    let (close_tx, mut close_rx) = watch::channel::<Option<u16>>(None);

    // F-06: ready is enqueued first, then the immediate stats frame, before
    // any ticker task is spawned.
    let initial_ok = ready_frame(&session_id, resumed)
        .is_some_and(|frame| enqueue(&tx, &queued_bytes, ws_config.writer_queue_bytes, frame))
        && stats_frame(&state)
            .is_some_and(|frame| enqueue(&tx, &queued_bytes, ws_config.writer_queue_bytes, frame));

    let mut tasks = Vec::new();
    if initial_ok {
        // Stats ticker: immediate frame already queued, then every 60 s.
        let stats_state = state.clone();
        let stats_tx = tx.clone();
        let stats_bytes = queued_bytes.clone();
        let stats_close = close_tx.clone();
        let limit = ws_config.writer_queue_bytes;
        tasks.push(tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(60));
            interval.tick().await;
            loop {
                interval.tick().await;
                let ok = stats_frame(&stats_state)
                    .is_some_and(|frame| enqueue(&stats_tx, &stats_bytes, limit, frame));
                if !ok {
                    let _ = stats_close.send(Some(CLOSE_POLICY));
                    break;
                }
            }
        }));

        // Player-update ticker: immediate round (non-empty on resume), then
        // every player_update_interval_secs while the session is Live on conn.
        let player_state = state.clone();
        let player_tx = tx.clone();
        let player_bytes = queued_bytes.clone();
        let player_close = close_tx.clone();
        let player_session = session_id.clone();
        let interval_secs = state.config.player_update_interval_secs.max(1);
        tasks.push(tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(interval_secs));
            loop {
                interval.tick().await;
                if !player_state
                    .sessions
                    .is_live_owned_by(&player_session, conn)
                {
                    break;
                }
                let mut overflow = false;
                for (guild_id, position) in player_state.sessions.track_players(&player_session) {
                    let Some(frame) = player_update_frame(guild_id, position) else {
                        continue;
                    };
                    if !enqueue(&player_tx, &player_bytes, limit, frame) {
                        overflow = true;
                        break;
                    }
                }
                if overflow {
                    let _ = player_close.send(Some(CLOSE_POLICY));
                    break;
                }
            }
        }));
    }

    let mut close_code: u16 = 0;
    if !initial_ok {
        close_code = CLOSE_POLICY;
    } else {
        let mut shutdown_rx = state.subscribe_shutdown();
        let ping_secs = ws_config.ping_interval_secs.max(1);
        let mut ping_interval = tokio::time::interval(Duration::from_secs(ping_secs));
        ping_interval.tick().await;

        loop {
            if *shutdown_rx.borrow() {
                close_code = CLOSE_GOING_AWAY;
                break;
            }
            tokio::select! {
                biased;
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        close_code = CLOSE_GOING_AWAY;
                        break;
                    }
                }
                _ = close_rx.changed() => {
                    if let Some(code) = *close_rx.borrow() {
                        close_code = code;
                        break;
                    }
                }
                frame = rx.recv() => {
                    match frame {
                        Some(frame) => {
                            queued_bytes.fetch_sub(frame.len(), Ordering::Relaxed);
                            let sent = tokio::time::timeout(
                                slow,
                                socket.send(Message::Text(frame.into())),
                            )
                            .await;
                            if !matches!(sent, Ok(Ok(()))) {
                                break;
                            }
                        }
                        None => break,
                    }
                }
                _ = ping_interval.tick() => {
                    let sent = tokio::time::timeout(
                        slow,
                        socket.send(Message::Ping(Vec::new().into())),
                    )
                    .await;
                    if !matches!(sent, Ok(Ok(()))) {
                        break;
                    }
                }
                incoming = socket.recv() => {
                    match incoming {
                        Some(Ok(Message::Text(_))) => {
                            tracing::warn!(
                                "Lavalink v4 does not support websocket messages. Please use the REST api."
                            );
                        }
                        Some(Ok(Message::Binary(_))) => {
                            close_code = CLOSE_BINARY_UNSUPPORTED;
                            break;
                        }
                        Some(Ok(Message::Ping(_))) | Some(Ok(Message::Pong(_))) => {}
                        Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                    }
                }
            }
        }
    }

    for task in tasks {
        task.abort();
    }
    drop(tx);
    if close_code != 0 {
        send_close(&mut socket, slow, close_code).await;
    }
    state.sessions.detach(&session_id, conn);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enqueue_respects_message_count_cap() {
        let (tx, _rx) = mpsc::channel(2);
        let bytes = AtomicUsize::new(0);
        assert!(enqueue(&tx, &bytes, 1024, "aa".into()));
        assert!(enqueue(&tx, &bytes, 1024, "bb".into()));
        assert!(!enqueue(&tx, &bytes, 1024, "cc".into()));
        assert_eq!(bytes.load(Ordering::Relaxed), 4);
    }

    #[test]
    fn enqueue_respects_byte_budget_and_rolls_back() {
        let (tx, mut rx) = mpsc::channel(8);
        let bytes = AtomicUsize::new(0);
        assert!(enqueue(&tx, &bytes, 10, "aaaa".into()));
        assert!(enqueue(&tx, &bytes, 10, "bbbbbb".into()));
        assert!(!enqueue(&tx, &bytes, 10, "c".into()));
        assert_eq!(bytes.load(Ordering::Relaxed), 10);
        assert_eq!(rx.try_recv().expect("first frame"), "aaaa");
        assert_eq!(rx.try_recv().expect("second frame"), "bbbbbb");
        assert!(rx.try_recv().is_err());
    }
}

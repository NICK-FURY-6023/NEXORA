//! Lavalink v4 WebSocket protocol integration tests.

mod common;

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, Message},
    MaybeTlsStream, WebSocketStream,
};

use lavalink_rs::api::{server::router, AppState};

type ClientSocket = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn receive_json(socket: &mut ClientSocket) -> Value {
    let frame = tokio::time::timeout(Duration::from_secs(10), socket.next())
        .await
        .expect("WebSocket frame should arrive")
        .expect("WebSocket should remain open")
        .expect("WebSocket message should be valid");
    match frame {
        Message::Text(text) => serde_json::from_str(&text).expect("frame should be JSON"),
        other => panic!("expected text frame, received {other:?}"),
    }
}

async fn receive_event(socket: &mut ClientSocket, event_type: &str) -> Value {
    for _ in 0..8 {
        let frame = receive_json(socket).await;
        if frame.get("type").and_then(Value::as_str) == Some(event_type) {
            return frame;
        }
    }
    panic!("event {event_type} was not received");
}

#[tokio::test]
async fn identify_play_filter_and_destroy_follow_lavalink_flow() {
    let state = AppState::new(common::test_config(None))
        .await
        .expect("state should initialize");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener should bind");
    let address = listener.local_addr().expect("listener should have address");
    let server = tokio::spawn(async move {
        axum::serve(listener, router(state))
            .await
            .expect("server should run");
    });

    let request = format!("ws://{address}/v4/websocket")
        .into_client_request()
        .expect("WebSocket request should build");
    let (mut socket, _) = connect_async(request)
        .await
        .expect("WebSocket should connect");
    let track = common::test_track();

    socket
        .send(Message::Text(
            json!({
                "op": "identify",
                "serverId": "integration-test",
                "sessionId": "main",
                "timeout": 30_000,
                "resumed": false
            })
            .to_string()
            .into(),
        ))
        .await
        .expect("identify should send");
    eprintln!("IDENTIFY SENT");
    let ready = receive_json(&mut socket).await;
    assert_eq!(ready["op"], "ready");
    assert_eq!(ready["sessionId"], "main");
    assert_eq!(ready["resumed"], false);

    socket
        .send(Message::Text(
            json!({
                "op": "play",
                "guildId": "123",
                "track": track.encoded,
                "volume": 80,
                "position": 250
            })
            .to_string()
            .into(),
        ))
        .await
        .expect("play should send");
    let played = receive_event(&mut socket, "TrackStartEvent").await;
    assert_eq!(played["op"], "event");
    assert_eq!(played["guildId"], "123");
    assert_eq!(played["track"]["info"]["identifier"], "test-track");

    socket
        .send(Message::Text(
            json!({
                "op": "filters",
                "guildId": "123",
                "filters": {
                    "volume": 0.5,
                    "timescale": { "speed": 1.25, "pitch": 1.1, "duration": 1.0 }
                }
            })
            .to_string()
            .into(),
        ))
        .await
        .expect("filters should send");
    let mut updated = None;
    for _ in 0..8 {
        let frame = receive_json(&mut socket).await;
        eprintln!("FRAME {frame}");
        if frame.get("op").and_then(Value::as_str) == Some("playerUpdate")
            && frame["filters"]["timescale"]["speed"] == 1.25
        {
            updated = Some(frame);
            break;
        }
    }
    let updated = updated.expect("player update should be received");
    assert_eq!(updated["guildId"], "123");
    assert_eq!(updated["filters"]["volume"], 0.5);
    assert_eq!(updated["filters"]["timescale"]["speed"], 1.25);

    socket
        .send(Message::Text(
            json!({
                "op": "destroyPlayer",
                "guildId": "123"
            })
            .to_string()
            .into(),
        ))
        .await
        .expect("destroy should send");
    let killed = receive_event(&mut socket, "PlayerKillEvent").await;
    assert_eq!(killed["guildId"], "123");

    server.abort();
}

//! WebSocket protocol tests.

use std::{net::SocketAddr, sync::Arc};

use futures_util::{SinkExt, StreamExt};
use lavalink_rs::{
    api::{server::router, AppState},
    config::Config,
};
use tokio_tungstenite::{connect_async, tungstenite::Message};

/// Start the node on an ephemeral port and return its address.
async fn spawn_server() -> SocketAddr {
    let mut config = Config::default();
    config.lavalink.server.sources.youtube = false;
    config.lavalink.server.sources.soundcloud = false;
    config.lavalink.server.sources.twitch = false;
    config.lavalink.server.sources.local = false;
    config.server.password = None;
    let state: Arc<AppState> = AppState::new(config).await.expect("application state");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener");
    let address = listener.local_addr().expect("address");
    let app = router(state);
    tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await;
    });
    address
}

async fn next_text(
    socket: &mut tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
) -> serde_json::Value {
    let message = socket
        .next()
        .await
        .expect("message")
        .expect("valid message");
    let text = match message {
        Message::Text(text) => text,
        other => panic!("expected a text frame, got {other:?}"),
    };
    serde_json::from_str(text.as_str()).expect("json frame")
}

#[tokio::test]
async fn identify_returns_a_ready_frame() {
    let address = spawn_server().await;
    let (mut socket, _) = connect_async(format!("ws://{address}/v4/websocket"))
        .await
        .expect("websocket connection");

    socket
        .send(Message::Text(
            serde_json::json!({
                "op": "identify",
                "serverId": "test-server",
                "sessionId": "main",
                "timeout": 60_000,
                "resumed": false
            })
            .to_string()
            .into(),
        ))
        .await
        .expect("send identify");

    let frame = next_text(&mut socket).await;
    assert_eq!(frame["op"], "ready");
    assert_eq!(frame["sessionId"], "main");
    assert_eq!(frame["resumed"], false);
}

#[tokio::test]
async fn operations_before_identify_are_rejected() {
    let address = spawn_server().await;
    let (mut socket, _) = connect_async(format!("ws://{address}/v4/websocket"))
        .await
        .expect("websocket connection");

    socket
        .send(Message::Text(
            serde_json::json!({ "op": "pause", "guildId": "1" })
                .to_string()
                .into(),
        ))
        .await
        .expect("send pause");

    let frame = next_text(&mut socket).await;
    assert_eq!(frame["op"], "event");
    assert_eq!(frame["type"], "WebSocketClosedEvent");
    assert_eq!(frame["code"], 4001);
}

#[tokio::test]
async fn malformed_frames_report_an_exception() {
    let address = spawn_server().await;
    let (mut socket, _) = connect_async(format!("ws://{address}/v4/websocket"))
        .await
        .expect("websocket connection");

    socket
        .send(Message::Text("not json".into()))
        .await
        .expect("send garbage");

    let frame = next_text(&mut socket).await;
    assert_eq!(frame["op"], "event");
    assert_eq!(frame["type"], "TrackExceptionEvent");
}

#[tokio::test]
async fn resuming_an_unknown_session_closes_the_socket() {
    let address = spawn_server().await;
    let (mut socket, _) = connect_async(format!("ws://{address}/v4/websocket"))
        .await
        .expect("websocket connection");

    socket
        .send(Message::Text(
            serde_json::json!({ "op": "resume", "sessionId": "missing" })
                .to_string()
                .into(),
        ))
        .await
        .expect("send resume");

    let frame = next_text(&mut socket).await;
    assert_eq!(frame["type"], "WebSocketClosedEvent");
    assert_eq!(frame["code"], 4009);
}

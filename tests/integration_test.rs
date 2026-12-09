//! End-to-end integration test: a live node driven over real TCP.
//!
//! This exercises the full stack — HTTP routing, authentication, the local
//! source, session/player state, and the WebSocket protocol — against a node
//! bound to an ephemeral port.

use std::{net::SocketAddr, path::PathBuf, sync::Arc, time::Duration};

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio_tungstenite::{connect_async, tungstenite::Message};

use lavalink_rs::{
    api::{server::router, AppState},
    config::Config,
    util::crypto::install_tls_provider,
};

const GUILD_ID: &str = "123456789";

/// Start a node on an ephemeral port with only the local source enabled.
async fn spawn_node(local_roots: Vec<PathBuf>) -> SocketAddr {
    install_tls_provider();
    let mut config = Config::default();
    config.lavalink.server.sources.youtube = false;
    config.lavalink.server.sources.soundcloud = false;
    config.lavalink.server.sources.twitch = false;
    config.lavalink.server.sources.http = false;
    config.lavalink.server.sources.local = true;
    config.lavalink.server.sources.local_directories = local_roots
        .iter()
        .map(|root| root.to_string_lossy().into_owned())
        .collect();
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

/// Write a silent 16-bit PCM WAV file and return its path.
fn write_wav(path: &PathBuf, sample_rate: u32, channels: u16, frames: u32) {
    let bytes_per_sample = 2_u16;
    let block_align = channels * bytes_per_sample;
    let data_size = frames * u32::from(block_align);
    let mut wav = Vec::with_capacity(44 + data_size as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_size).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&channels.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * u32::from(block_align)).to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&(bytes_per_sample * 8).to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());
    for index in 0..frames {
        let sample = ((index % 50) as i16 - 25) * 100;
        for _ in 0..channels {
            wav.extend_from_slice(&sample.to_le_bytes());
        }
    }
    std::fs::write(path, wav).expect("WAV fixture should be written");
}

/// Read the next JSON frame from the socket.
async fn next_json(
    socket: &mut tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
) -> Value {
    let frame = tokio::time::timeout(Duration::from_secs(5), socket.next())
        .await
        .expect("WebSocket frame should arrive")
        .expect("WebSocket should remain open")
        .expect("WebSocket message should be valid");
    match frame {
        Message::Text(text) => serde_json::from_str(&text).expect("frame should be JSON"),
        other => panic!("expected a text frame, received {other:?}"),
    }
}

/// Wait for an event of the given type.
async fn wait_for_event(
    socket: &mut tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    event_type: &str,
) -> Value {
    for _ in 0..16 {
        let frame = next_json(socket).await;
        if frame.get("type").and_then(Value::as_str) == Some(event_type) {
            return frame;
        }
    }
    panic!("event {event_type} was not received");
}

#[tokio::test]
async fn loads_a_local_file_and_plays_it_over_the_websocket() {
    let directory = tempfile::tempdir().expect("temporary directory should be created");
    let wav_path = directory.path().join("fixture.wav");
    write_wav(&wav_path, 48_000, 2, 4_800);

    let address = spawn_node(vec![directory.path().to_path_buf()]).await;
    let base = format!("http://{address}");

    // The local source resolves the file and returns an encoded track.
    let client = reqwest::Client::new();
    let loaded: Value = client
        .get(format!("{base}/v4/loadtracks"))
        .query(&[("identifier", wav_path.to_string_lossy().into_owned())])
        .send()
        .await
        .expect("loadtracks request should succeed")
        .json()
        .await
        .expect("loadtracks should return JSON");
    assert_eq!(loaded["loadType"], "track");
    assert_eq!(loaded["data"]["info"]["sourceName"], "local");
    let encoded = loaded["data"]["encoded"]
        .as_str()
        .expect("encoded track should be present")
        .to_owned();

    // The encoded track round-trips through the decode endpoint.
    let decoded: Value = client
        .post(format!("{base}/v4/decodetrack"))
        .json(&json!({ "encodedTrack": encoded }))
        .send()
        .await
        .expect("decodetrack request should succeed")
        .json()
        .await
        .expect("decodetrack should return JSON");
    assert_eq!(
        decoded["info"]["identifier"],
        wav_path.to_string_lossy().as_ref()
    );

    // Identify over the WebSocket and play the track.
    let (mut socket, _) = connect_async(format!("ws://{address}/v4/websocket"))
        .await
        .expect("WebSocket should connect");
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
    let ready = next_json(&mut socket).await;
    assert_eq!(ready["op"], "ready");
    assert_eq!(ready["sessionId"], "main");

    socket
        .send(Message::Text(
            json!({
                "op": "play",
                "guildId": GUILD_ID,
                "track": encoded,
                "volume": 75
            })
            .to_string()
            .into(),
        ))
        .await
        .expect("play should send");
    let started = wait_for_event(&mut socket, "TrackStartEvent").await;
    assert_eq!(started["guildId"], GUILD_ID);
    assert_eq!(started["track"]["info"]["sourceName"], "local");

    // The REST API reflects the same player state.
    let player: Value = client
        .get(format!("{base}/v4/sessions/main/players/{GUILD_ID}"))
        .send()
        .await
        .expect("player request should succeed")
        .json()
        .await
        .expect("player should return JSON");
    assert_eq!(player["guildId"], GUILD_ID);
    assert_eq!(player["state"]["volume"], 75);
    assert_eq!(player["state"]["track"]["info"]["sourceName"], "local");

    // Session statistics count the player.
    let stats: Value = client
        .get(format!("{base}/v4/sessions/main/stats"))
        .send()
        .await
        .expect("stats request should succeed")
        .json()
        .await
        .expect("stats should return JSON");
    assert_eq!(stats["sessionId"], "main");
    assert_eq!(stats["totalPlayers"], 1);

    // Destroying the player removes it and emits the kill event.
    socket
        .send(Message::Text(
            json!({ "op": "destroyPlayer", "guildId": GUILD_ID })
                .to_string()
                .into(),
        ))
        .await
        .expect("destroy should send");
    let killed = wait_for_event(&mut socket, "PlayerKillEvent").await;
    assert_eq!(killed["guildId"], GUILD_ID);

    let status = client
        .get(format!("{base}/v4/sessions/main/players/{GUILD_ID}"))
        .send()
        .await
        .expect("player request should succeed")
        .status();
    assert_eq!(status, reqwest::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn rejects_a_local_file_outside_the_configured_roots() {
    let allowed = tempfile::tempdir().expect("allowed directory should be created");
    let denied = tempfile::tempdir().expect("denied directory should be created");
    let wav_path = denied.path().join("outside.wav");
    write_wav(&wav_path, 48_000, 2, 1_200);

    let address = spawn_node(vec![allowed.path().to_path_buf()]).await;
    let client = reqwest::Client::new();
    let loaded: Value = client
        .get(format!("http://{address}/v4/loadtracks"))
        .query(&[("identifier", wav_path.to_string_lossy().into_owned())])
        .send()
        .await
        .expect("loadtracks request should succeed")
        .json()
        .await
        .expect("loadtracks should return JSON");
    assert_eq!(loaded["loadType"], "error");
    assert!(
        loaded["data"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("outside configured roots"),
        "unexpected message: {loaded}"
    );
}

#[tokio::test]
async fn requires_authentication_for_protected_endpoints() {
    let mut config = Config::default();
    config.lavalink.server.sources.youtube = false;
    config.lavalink.server.sources.soundcloud = false;
    config.lavalink.server.sources.twitch = false;
    config.lavalink.server.sources.http = false;
    config.lavalink.server.sources.local = false;
    config.server.password = Some("youshallnotpass".to_owned());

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

    let client = reqwest::Client::new();
    let status = client
        .get(format!("http://{address}/v4/info"))
        .send()
        .await
        .expect("info request should succeed")
        .status();
    assert_eq!(status, reqwest::StatusCode::UNAUTHORIZED);

    let status = client
        .get(format!("http://{address}/v4/info"))
        .basic_auth("anything", Some("youshallnotpass"))
        .send()
        .await
        .expect("info request should succeed")
        .status();
    assert_eq!(status, reqwest::StatusCode::OK);
}

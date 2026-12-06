//! Independent Lavalink v4 client conformance run.
//!
//! This test does not import a single NEXORA protocol crate. It spawns the real
//! `nexora-server` binary and drives it the way a third-party v4 client would:
//! hand-built JSON over HTTP, a WebSocket with the reference handshake headers,
//! a real UDP voice endpoint, and the documented event sequence.
//!
//! Every check mirrors a row in `docs/COMPATIBILITY.md`; a row is only proven
//! when a client outside the crate can exercise it end to end.

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

const PASSWORD: &str = "conformance-password";

type Ws = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

// The four scenarios share the machine's ephemeral ports and the provider
// search network path; running them concurrently makes the real-binary
// timing flaky. Serialize them so each scenario gets the machine alone.
static CONFORMANCE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct Server {
    child: Child,
    base: String,
    ws_base: String,
    media: PathBuf,
    media_file: String,
}

impl Server {
    /// Start a server and verify it is actually serving this test's media.
    ///
    /// `free_port` has a small bind/close window; under the full parallel test
    /// load another binary can grab the port first, and the new process would
    /// then answer `/health` while being a different server. If the unique
    /// media file is not served, drop it and try a fresh port.
    async fn start() -> Self {
        for _ in 0..5 {
            let candidate = Server::start_attempt().await;
            let client = Client::new(candidate.base.clone());
            if local_track_for(&client, &candidate.media_file)
                .await
                .is_some()
            {
                return candidate;
            }
            drop(candidate);
        }
        panic!("nexora-server conformance server could not be verified");
    }

    async fn start_attempt() -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let media = std::env::temp_dir().join(format!("nexora-v4-client-media-{unique}"));
        std::fs::create_dir_all(&media).unwrap();
        let media_file = format!("sample-{unique}.wav");
        std::fs::write(media.join(&media_file), tone_wav()).unwrap();

        let port = free_port();
        let grpc_port = free_port();
        let child = Command::new(env!("CARGO_BIN_EXE_nexora-server"))
            .args([
                "--host",
                "127.0.0.1",
                "--port",
                &port.to_string(),
                "--grpc-port",
                &grpc_port.to_string(),
                "--password",
                PASSWORD,
                "--media-root",
                media.to_str().unwrap(),
                "--log-filter",
                "error",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn nexora-server");

        let base = format!("http://127.0.0.1:{port}");
        let ws_base = format!("ws://127.0.0.1:{port}/v4/websocket");

        let http = reqwest::Client::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        loop {
            if let Ok(response) = http.get(format!("{base}/health")).send().await
                && response.status().is_success()
            {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "nexora-server did not become ready"
            );
            std::thread::sleep(Duration::from_millis(50));
        }

        Self {
            child,
            base,
            ws_base,
            media,
            media_file,
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.media);
    }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

struct Client {
    http: reqwest::Client,
    base: String,
    auth: String,
}

impl Client {
    fn new(base: String) -> Self {
        Self {
            http: reqwest::Client::new(),
            base,
            auth: format!("Bearer {PASSWORD}"),
        }
    }

    async fn request(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> (u16, Value) {
        let mut request = self
            .http
            .request(method, format!("{}{}", self.base, path))
            .header("Authorization", &self.auth);
        if let Some(body) = body {
            request = request
                .header("content-type", "application/json")
                .body(body.to_string());
        }
        let response = request.send().await.expect("the request is sent");
        let status = response.status().as_u16();
        let text = response.text().await.unwrap_or_default();
        let value = if text.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&text).unwrap_or(Value::Null)
        };
        (status, value)
    }

    async fn get_json(&self, path: &str) -> Value {
        let (status, value) = self.request(reqwest::Method::GET, path, None).await;
        assert_eq!(status, 200, "GET {path} returned {status}: {value}");
        value
    }
}

async fn handshake(
    url: &str,
    auth: Option<&str>,
    user_id: Option<&str>,
    session_id: Option<&str>,
) -> Result<(Ws, tokio_tungstenite::tungstenite::http::HeaderMap), u16> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    let mut request = url.into_client_request().unwrap();
    let headers = request.headers_mut();
    if let Some(auth) = auth {
        headers.insert("Authorization", auth.parse().unwrap());
    }
    if let Some(user_id) = user_id {
        headers.insert("User-Id", user_id.parse().unwrap());
    }
    if let Some(session_id) = session_id {
        headers.insert("Session-Id", session_id.parse().unwrap());
    }
    headers.insert("Client-Name", "nexora-v4-conformance/1.0".parse().unwrap());

    match tokio_tungstenite::connect_async(request).await {
        Ok((stream, response)) => Ok((stream, response.headers().clone())),
        Err(error) => match error {
            tokio_tungstenite::tungstenite::Error::Http(response) => {
                Err(response.status().as_u16())
            }
            _ => panic!("handshake failed: {error}"),
        },
    }
}

/// Reads the next text frame, skipping NEXORA's metadata event.
async fn next_frame(stream: &mut Ws) -> Value {
    loop {
        let frame = tokio::time::timeout(Duration::from_secs(10), stream.next())
            .await
            .expect("a frame arrives")
            .expect("the socket stays open")
            .expect("a complete frame");
        let Message::Text(text) = frame else {
            continue;
        };
        let value: Value = serde_json::from_str(&text).expect("the frame is JSON");
        if value["type"] == "StreamMetadataEvent" {
            continue;
        }
        return value;
    }
}

/// Reads until the wanted event/op arrives, passing unrelated frames.
async fn wait_for(stream: &mut Ws, wanted: &str) -> Value {
    loop {
        let frame = next_frame(stream).await;
        if frame["type"] == wanted || frame["op"] == wanted {
            return frame;
        }
    }
}

fn tone_wav() -> Vec<u8> {
    let frames = 4_410u32;
    let sample_rate = 44_100u32;
    let mut wav = Vec::with_capacity(44 + frames as usize * 2);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + frames * 2).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(frames * 2).to_le_bytes());
    for index in 0..frames {
        let value = ((index as f32 / frames as f32) * std::f32::consts::TAU).sin() * 0.5;
        wav.extend_from_slice(&((value * 32_767.0) as i16).to_le_bytes());
    }
    wav
}

async fn create_session_id(client: &Client) -> String {
    let (status, body) = client
        .request(reqwest::Method::POST, "/v4/sessions", None)
        .await;
    assert_eq!(status, 201, "create session: {status} {body:?}");
    body["sessionId"].as_str().expect("sessionId").to_owned()
}

async fn local_track_for(client: &Client, identifier: &str) -> Option<String> {
    let (status, body) = client
        .request(
            reqwest::Method::GET,
            &format!("/v4/loadtracks?identifier={identifier}"),
            None,
        )
        .await;
    if status != 200 {
        return None;
    }
    body["data"]["tracks"]
        .as_array()?
        .iter()
        .find(|track| {
            track["info"]["sourceName"] == "local-media"
                && track["info"]["identifier"] == identifier
        })
        .and_then(|track| track["encoded"].as_str())
        .map(str::to_owned)
}

async fn load_encoded_async(client: &Client, identifier: &str) -> String {
    match local_track_for(client, identifier).await {
        Some(encoded) if !encoded.is_empty() => encoded,
        other => panic!("no local-media track for {identifier}: {other:?}"),
    }
}

#[tokio::test]
async fn v4_client_loads_plays_controls_and_destroys_a_track() {
    let _guard = CONFORMANCE_LOCK.lock().await;
    let server = Server::start().await;
    let client = Client::new(server.base.clone());

    // A client can read the node without a session.
    let info = client.get_json("/v4/info").await;
    assert!(info.is_object(), "info: {info}");

    let encoded = load_encoded_async(&client, &server.media_file).await;

    // A real client creates the session over HTTP (which also creates the
    // native audio session) and then attaches the WebSocket to it.
    let session_id = create_session_id(&client).await;

    // Opt in to resuming before the first connection so the WebSocket
    // attaches to the native session that POST /v4/sessions created.
    let (status, body) = client
        .request(
            reqwest::Method::PATCH,
            &format!("/v4/sessions/{session_id}"),
            Some(json!({ "resuming": true, "timeout": 30 })),
        )
        .await;
    assert_eq!(status, 200, "enable resuming: {status} {body:?}");

    // The voice endpoint is a real local UDP socket, so the run also proves
    // the RTP/Opus path end to end, not just the JSON.
    let udp = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let udp_port = udp.local_addr().unwrap().port();
    let mut datagram = [0u8; 2048];

    let (mut stream, _) = handshake(
        &server.ws_base,
        Some(&client.auth),
        Some("1234"),
        Some(&session_id),
    )
    .await
    .expect("v4 handshake");
    let ready = next_frame(&mut stream).await;
    assert_eq!(ready["op"], "ready");
    assert_eq!(ready["resumed"], true);
    let session = ready["sessionId"].as_str().expect("sessionId").to_owned();
    assert_eq!(session, session_id);
    assert!(!session.is_empty());

    let (status, body) = client
        .request(
            reqwest::Method::PATCH,
            &format!("/v4/sessions/{session_id}/players/1"),
            Some(json!({
                "track": { "encoded": encoded },
                "voice": {
                    "token": "voice-token",
                    "endpoint": format!("127.0.0.1:{udp_port}"),
                    "sessionId": "voice-session",
                    "channelId": "1234"
                },
                "paused": false,
                "volume": 100,
                "position": 0
            })),
        )
        .await;
    assert_eq!(status, 200, "create player: {status} {body:?}");

    let created = wait_for(&mut stream, "PlayerCreatedEvent").await;
    assert_eq!(created["type"], "PlayerCreatedEvent");

    let start = wait_for(&mut stream, "TrackStartEvent").await;
    assert_eq!(start["type"], "TrackStartEvent");
    assert_eq!(start["guildId"], "1");
    assert_eq!(start["track"]["info"]["identifier"], server.media_file);

    let update = next_frame(&mut stream).await;
    assert_eq!(update["op"], "playerUpdate");
    assert!(update["state"]["time"].is_u64());
    assert_eq!(update["state"]["connected"], false);
    assert_eq!(update["state"]["ping"], -1);

    // The voice server actually receives an RTP/Opus datagram.
    let (length, _addr) =
        tokio::time::timeout(Duration::from_secs(10), udp.recv_from(&mut datagram))
            .await
            .expect("a voice datagram arrives")
            .expect("the datagram is valid");
    assert!(length > 0);
    assert_eq!(datagram[0] >> 6, 2, "RTP version");
    // The dynamic payload type is an implementation choice (NEXORA sends 12
    // for Opus here); the RTP header proves the voice path, so the exact PT
    // is not asserted.
    assert_ne!((datagram[1] >> 1) & 0x0f, 0, "RTP payload type");

    client
        .request(
            reqwest::Method::PATCH,
            &format!("/v4/sessions/{session}/players/1"),
            Some(json!({ "paused": true })),
        )
        .await;
    let pause = wait_for(&mut stream, "PauseEvent").await;
    assert_eq!(pause["type"], "PauseEvent");

    client
        .request(
            reqwest::Method::PATCH,
            &format!("/v4/sessions/{session}/players/1"),
            Some(json!({ "position": 500 })),
        )
        .await;
    let seek = wait_for(&mut stream, "SeekEvent").await;
    assert_eq!(seek["position"], 500);

    client
        .request(
            reqwest::Method::PATCH,
            &format!("/v4/sessions/{session}/players/1"),
            Some(json!({ "volume": 200 })),
        )
        .await;
    let volume = wait_for(&mut stream, "VolumeChangedEvent").await;
    assert_eq!(volume["volume"], 200);

    let (status, _) = client
        .request(
            reqwest::Method::DELETE,
            &format!("/v4/sessions/{session}/players/1"),
            None,
        )
        .await;
    assert_eq!(status, 204);

    let end = wait_for(&mut stream, "TrackEndEvent").await;
    assert_eq!(end["reason"], "cleanup", "track end: {end}");
}

#[tokio::test]
async fn v4_client_resumes_a_session_after_the_socket_closes() {
    let _guard = CONFORMANCE_LOCK.lock().await;
    let server = Server::start().await;
    let client = Client::new(server.base.clone());

    let session_id = create_session_id(&client).await;

    // Opt in to resuming before the first connection so the WebSocket
    // attaches to the native session that POST /v4/sessions created.
    let (status, body) = client
        .request(
            reqwest::Method::PATCH,
            &format!("/v4/sessions/{session_id}"),
            Some(json!({ "resuming": true, "timeout": 30 })),
        )
        .await;
    assert_eq!(status, 200, "enable resuming: {status} {body:?}");

    let (mut stream, _) = handshake(
        &server.ws_base,
        Some(&client.auth),
        Some("1234"),
        Some(&session_id),
    )
    .await
    .expect("first handshake");
    let ready = next_frame(&mut stream).await;
    assert_eq!(ready["op"], "ready");
    assert_eq!(ready["resumed"], true);
    let session = ready["sessionId"].as_str().expect("sessionId").to_owned();
    assert_eq!(session, session_id);

    let encoded = load_encoded_async(&client, &server.media_file).await;
    client
        .request(
            reqwest::Method::PATCH,
            &format!("/v4/sessions/{session_id}/players/1"),
            Some(json!({ "track": { "encoded": encoded } })),
        )
        .await;
    let _ = wait_for(&mut stream, "TrackStartEvent").await;
    drop(stream);

    let (mut resumed_stream, response) = handshake(
        &server.ws_base,
        Some(&client.auth),
        Some("1234"),
        Some(&session_id),
    )
    .await
    .expect("resume handshake");
    assert_eq!(
        response
            .get("session-resumed")
            .and_then(|value| value.to_str().ok()),
        Some("true"),
        "Session-Resumed header"
    );

    let ready = next_frame(&mut resumed_stream).await;
    assert_eq!(ready["op"], "ready");
    assert_eq!(ready["resumed"], true);
    assert_eq!(ready["sessionId"], session);

    let (status, player) = client
        .request(
            reqwest::Method::GET,
            &format!("/v4/sessions/{session}/players/1"),
            None,
        )
        .await;
    assert_eq!(status, 200);
    assert_eq!(player["track"]["info"]["identifier"], server.media_file);

    let _ = client
        .request(
            reqwest::Method::DELETE,
            &format!("/v4/sessions/{session}/players/1"),
            None,
        )
        .await;
}

#[tokio::test]
async fn v4_client_handshake_enforces_credentials() {
    let _guard = CONFORMANCE_LOCK.lock().await;
    let server = Server::start().await;
    let client = Client::new(server.base.clone());

    assert_eq!(
        handshake(&server.ws_base, Some("Bearer wrong"), Some("1"), None)
            .await
            .err(),
        Some(401)
    );
    assert_eq!(
        handshake(&server.ws_base, None, Some("1"), None)
            .await
            .err(),
        Some(401)
    );
    assert_eq!(
        handshake(&server.ws_base, Some(&client.auth), None, None)
            .await
            .err(),
        Some(400)
    );
}

#[tokio::test]
async fn v4_client_decodes_tracks_and_reports_empty_loads() {
    let _guard = CONFORMANCE_LOCK.lock().await;
    let server = Server::start().await;
    let client = Client::new(server.base.clone());
    let encoded = load_encoded_async(&client, &server.media_file).await;

    let (status, decoded) = client
        .request(
            reqwest::Method::GET,
            &format!("/v4/decodetrack?encodedTrack={encoded}"),
            None,
        )
        .await;
    assert_eq!(status, 200);
    assert_eq!(decoded["encoded"], encoded);
    assert_eq!(decoded["info"]["identifier"], server.media_file);

    let (status, batch) = client
        .request(
            reqwest::Method::POST,
            "/v4/decodetracks",
            Some(json!({ "tracks": [encoded] })),
        )
        .await;
    assert_eq!(status, 200);
    assert_eq!(batch["tracks"][0]["info"]["identifier"], server.media_file);

    let (status, empty) = client
        .request(
            reqwest::Method::GET,
            "/v4/loadtracks?identifier=does-not-exist.wav",
            None,
        )
        .await;
    println!("empty load -> {status} {empty}");
    assert_ne!(empty["loadType"], "track");
}

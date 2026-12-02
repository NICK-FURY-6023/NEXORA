// NEXORA protocol: the wire contract for the /v4 (Lavalink-compatible) and /api/v1
// (native) surfaces, plus the flat event model used on /v4/websocket.
//
// Derived from the Lavalink v4 protocol (tags: ready/stats/playerUpdate/event) and the
// NodeLink extension events, both read-only behavioural references. No upstream source
// text is reproduced here.

use serde::{Deserialize, Serialize};
use serde_json::Value;

impl std::fmt::Display for V4Op {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            V4Op::Ready => write!(f, "ready"),
            V4Op::Stats => write!(f, "stats"),
            V4Op::PlayerUpdate => write!(f, "playerUpdate"),
            V4Op::Event => write!(f, "event"),
        }
    }
}

impl std::fmt::Display for NexoraEventType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NexoraEventType::ReadyEvent => write!(f, "ReadyEvent"),
            NexoraEventType::PlayerUpdateEvent => write!(f, "PlayerUpdateEvent"),
            NexoraEventType::PlayerCreatedEvent => write!(f, "PlayerCreatedEvent"),
            NexoraEventType::PlayerDestroyedEvent => write!(f, "PlayerDestroyedEvent"),
            NexoraEventType::TrackStartEvent => write!(f, "TrackStartEvent"),
            NexoraEventType::TrackEndEvent => write!(f, "TrackEndEvent"),
            NexoraEventType::TrackExceptionEvent => write!(f, "TrackExceptionEvent"),
            NexoraEventType::TrackStuckEvent => write!(f, "TrackStuckEvent"),
            NexoraEventType::WebSocketClosedEvent => write!(f, "WebSocketClosedEvent"),
            NexoraEventType::SeekEvent => write!(f, "SeekEvent"),
            NexoraEventType::PauseEvent => write!(f, "PauseEvent"),
            NexoraEventType::VolumeChangedEvent => write!(f, "VolumeChangedEvent"),
            NexoraEventType::FiltersChangedEvent => write!(f, "FiltersChangedEvent"),
            NexoraEventType::StreamMetadataEvent => write!(f, "StreamMetadataEvent"),
            NexoraEventType::SourceHealthSnapshotEvent => write!(f, "SourceHealthSnapshotEvent"),
            NexoraEventType::SourceHealthChangeEvent => write!(f, "SourceHealthChangeEvent"),
            NexoraEventType::VoiceStateUpdateEvent => write!(f, "VoiceStateUpdateEvent"),
        }
    }
}

// -- version info -------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NexoraInfo {
    pub version: String,
    pub build_time: u64,
    pub git_commit: String,
    pub source_managers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NexoraVersion {
    pub version: String,
}

// -- v4 stats -----------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NexoraStats {
    pub players: usize,
    pub sessions: usize,
    pub gapless_transitions: usize,
    pub streamed_bytes: u64,
    pub api_requests: u64,
    pub api_errors: u64,
    pub search_requests: u64,
}

// -- v4 /info, /version -----------------------------------------------

// -- v4 load result ---------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LoadType {
    Track,
    Playlist,
    Search,
    Empty,
    Error,
}

impl std::fmt::Display for LoadType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            LoadType::Track => "track",
            LoadType::Playlist => "playlist",
            LoadType::Search => "search",
            LoadType::Empty => "empty",
            LoadType::Error => "error",
        };
        write!(f, "{}", s)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackView {
    pub identifier: String,
    pub uris: Vec<String>,
    pub is_playlist: bool,
    pub is_stream: bool,
    pub is_search_result: bool,
    pub author: String,
    pub title: String,
    pub length: f64,
    pub album: Option<String>,
    pub artwork_url: Option<String>,
    pub duration: Option<f64>,
    pub position: Option<u64>,
    pub plugins: Option<Value>,
    pub user_data: Option<Value>,
    pub encoded: String,
}

impl TrackView {
    pub fn empty(encoded: String) -> Self {
        TrackView {
            identifier: String::new(),
            uris: vec![],
            is_playlist: false,
            is_stream: true,
            is_search_result: false,
            author: String::new(),
            title: String::new(),
            length: 0.0,
            album: None,
            artwork_url: None,
            duration: None,
            position: None,
            plugins: None,
            user_data: None,
            encoded,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadResult {
    pub load_type: LoadType,
    pub tracks: Vec<TrackView>,
    pub playlist: Option<String>,
    pub data: Option<Value>,
}

// -- encoded track (Lavaplayer v3 track-info frame) ---------------------
// NEXORA's `encoded` field is a base64 blob of this v3 track-info frame,
// so clients that decode their own tracks can round-trip.

pub mod encoded {
    use serde::{Deserialize, Serialize};

    // v3 track-info frame header: 4 bytes; top two flags bits, rest = payload length.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct V3Frame {
        pub magic: u32,
        pub payload_len: u32,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct FramePayload {
        pub title: String,
        pub author: Option<String>,
        pub length: f64,
        pub uri: Option<String>,
        pub is_playlist: bool,
        pub is_stream: bool,
        pub is_search_result: bool,
    }
}

// -- v4 opcodes (client+server) ----------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum V4Op {
    Ready,
    Stats,
    PlayerUpdate,
    Event,
}

// -- v4 event discriminator -------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NexoraEventType {
    ReadyEvent,
    PlayerUpdateEvent,
    PlayerCreatedEvent,
    PlayerDestroyedEvent,
    TrackStartEvent,
    TrackEndEvent,
    TrackExceptionEvent,
    TrackStuckEvent,
    WebSocketClosedEvent,
    SeekEvent,
    PauseEvent,
    VolumeChangedEvent,
    FiltersChangedEvent,
    StreamMetadataEvent,
    SourceHealthSnapshotEvent,
    SourceHealthChangeEvent,
    VoiceStateUpdateEvent,
}

// -- v4 flat event frame ----------------------------------------------

/// Server-side frame on `/v4/websocket`.
#[derive(Debug, Clone, Serialize)]
pub struct V4EventFrame {
    pub op: V4Op,
    pub event_type: NexoraEventType,
    pub guild_id: Option<String>,
    pub payload: Value,
}

pub fn event_frame(
    op: V4Op,
    event_type: NexoraEventType,
    guild_id: Option<&str>,
    payload: Value,
) -> Value {
    let mut m = serde_json::Map::new();
    m.insert("op".into(), Value::String(op.to_string()));
    m.insert("type".into(), Value::String(event_type.to_string()));
    if let Some(g) = guild_id {
        m.insert("guildId".into(), Value::String(g.into()));
    }
    if let Some(obj) = payload.as_object() {
        for (k, v) in obj {
            m.insert(k.clone(), v.clone());
        }
    }
    Value::Object(m)
}

// -- flat event ---------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NexoraEvent {
    pub event_type: NexoraEventType,
    pub session_id: String,
    pub guild_id: Option<String>,
    pub payload: Value,
}

pub fn nexora_event(
    event_type: NexoraEventType,
    session_id: &str,
    guild_id: Option<&str>,
    payload: Value,
) -> NexoraEvent {
    NexoraEvent { event_type, session_id: session_id.to_string(), guild_id: guild_id.map(String::from), payload }
}

// -- v4 error envelope ------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NexoraError {
    pub timestamp: u64,
    pub status: u16,
    pub error: String,
    pub trace: Option<String>,
    pub message: String,
    pub path: Option<String>,
}

impl NexoraError {
    pub fn new(
        status: u16,
        error: &str,
        message: &str,
        trace: Option<&str>,
        path: Option<&str>,
    ) -> Self {
        NexoraError {
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0),
            status,
            error: error.to_string(),
            trace: trace.map(String::from),
            message: message.to_string(),
            path: path.map(String::from),
        }
    }
}

// -- result envelope --------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultEnvelope {
    pub payload: Value,
    #[serde(flatten)]
    pub error: Option<NexoraError>,
}

impl ResultEnvelope {
    pub fn ok(payload: Value) -> Self {
        ResultEnvelope {
            payload,
            error: None,
        }
    }

    pub fn err(error: NexoraError) -> Self {
        ResultEnvelope {
            payload: Value::Null,
            error: Some(error),
        }
    }
}

// -- native v1 types --------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct V1Session {
    pub session_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct V1SessionList {
    pub sessions: Vec<V1Session>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct V1Player {
    pub session_id: String,
    pub guild_id: String,
    pub track: Option<TrackView>,
    pub time: u64,
    pub paused: bool,
    pub volume: f32,
    pub filters: Vec<String>,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum V1Event {
    TrackStart { track: TrackView, time: u64, paused: bool },
    TrackEnd { reason: TrackEndReason, position: u64 },
    PlayerUpdate { player: V1Player },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum V1Action {
    Play,
    Stop,
    Pause,
    Resume,
    Seek,
    Volume,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct V1PlaybackRequest {
    pub action: V1Action,
    pub session_id: String,
    pub guild_id: Option<String>,
    pub track_id: Option<String>,
    pub position_ms: Option<u64>,
    pub volume: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct V1Metrics {
    pub sessions: usize,
    pub active_players: usize,
    pub streamed_bytes: u64,
    pub requests: u64,
    pub errors: u64,
}

// -- track end reasons ------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackEndReason {
    Finished,
    Stopped,
    LoadFailed,
    Replaced,
    Cleanup,
    Gapless,
}

impl std::fmt::Display for TrackEndReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            TrackEndReason::Finished => "finished",
            TrackEndReason::Stopped => "stopped",
            TrackEndReason::LoadFailed => "loadFailed",
            TrackEndReason::Replaced => "replaced",
            TrackEndReason::Cleanup => "cleanup",
            TrackEndReason::Gapless => "gapless",
        };
        write!(f, "{}", s)
    }
}

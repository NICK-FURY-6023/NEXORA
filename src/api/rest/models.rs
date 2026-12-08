//! REST request and response models.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::session::{filters::Filters, player::PlayerState, track::TrackInfo};

/// Deserialize a Discord snowflake represented as either a JSON number or a
/// JSON string.
pub fn deserialize_u64<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum NumberOrString {
        Number(u64),
        String(String),
    }

    match NumberOrString::deserialize(deserializer)? {
        NumberOrString::Number(value) => Ok(value),
        NumberOrString::String(value) => value
            .parse()
            .map_err(|_| serde::de::Error::custom("expected a numeric snowflake")),
    }
}

/// Parameters controlling track decoding.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestParams {
    /// Number of milliseconds to seek back before the requested position.
    #[serde(default)]
    pub seeks_back: u64,
    /// Whether the source should skip decoding.
    #[serde(default)]
    pub no_decoding: bool,
    /// Whether the source decoder mode is enabled.
    #[serde(default)]
    pub decoder_mode: bool,
}

/// A track-loading request.
#[derive(Debug, Clone, Deserialize)]
pub struct LoadTracksRequest {
    /// Source identifier or search query.
    pub identifier: String,
    /// Optional decoding parameters.
    #[serde(rename = "restParams", default)]
    pub rest_params: RestParams,
}

/// Query-string track-loading request.
#[derive(Debug, Clone, Deserialize)]
pub struct LoadTracksQuery {
    /// Source identifier or search query.
    pub identifier: String,
}

/// A request to decode one encoded track.
#[derive(Debug, Clone, Deserialize)]
pub struct DecodeTrackRequest {
    /// Encoded track string.
    #[serde(rename = "encodedTrack")]
    pub encoded_track: String,
}

/// Query-string single-track decoding request.
#[derive(Debug, Clone, Deserialize)]
pub struct DecodeTrackQuery {
    /// Encoded track string.
    #[serde(rename = "encodedTrack")]
    pub encoded_track: String,
}

/// A request to decode multiple encoded tracks.
#[derive(Debug, Clone, Deserialize)]
pub struct DecodeTracksRequest {
    /// Encoded track strings.
    pub tracks: Vec<String>,
}

/// A batch track-decoding response.
#[derive(Debug, Clone, Serialize)]
pub struct DecodeTracksResponse {
    /// Decoded track data.
    pub data: Value,
}

/// Player update request.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePlayerRequest {
    /// New volume, 0-1000.
    pub volume: Option<u16>,
    /// New filter chain.
    pub filters: Option<Filters>,
    /// New paused state.
    pub paused: Option<bool>,
    /// New track position in milliseconds.
    pub position: Option<u64>,
    /// New encoded track.
    pub track: Option<Value>,
    /// Opaque user data.
    pub user_data: Option<Value>,
}

/// REST play request.
#[derive(Debug, Clone, Deserialize)]
pub struct PlayRequest {
    /// Track object or encoded track string.
    pub track: Value,
    /// Initial volume, 0-1000.
    #[serde(default)]
    pub volume: Option<u16>,
    /// Initial paused state.
    #[serde(default)]
    pub paused: Option<bool>,
    /// Initial playback position in milliseconds.
    #[serde(default)]
    pub position: Option<u64>,
    /// Optional opaque user data.
    #[serde(rename = "userData", default)]
    pub user_data: Option<Value>,
}

/// Session update request.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSessionRequest {
    /// Whether clients may resume this session.
    pub resuming: Option<bool>,
    /// Resume timeout in milliseconds.
    pub timeout: Option<u64>,
}

/// Session response.
#[derive(Debug, Clone, Serialize)]
pub struct SessionInfo {
    /// Session identifier.
    pub id: String,
    /// Whether clients may resume this session.
    pub resuming: bool,
    /// Resume timeout in milliseconds.
    pub timeout: u64,
}

/// Voice connection options.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectOptions {
    /// Discord voice server endpoint.
    pub endpoint: Option<String>,
    /// Discord voice session identifier.
    pub session_id: Option<String>,
    /// Discord voice token.
    pub token: Option<String>,
    /// Whether the bot should mute itself.
    pub self_mute: Option<bool>,
    /// Whether the bot should deafen itself.
    pub self_deaf: Option<bool>,
    /// Discord user identifier used by the voice gateway.
    pub user_id: Option<String>,
}

/// Voice connection request.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectRequest {
    /// Discord voice channel identifier.
    #[serde(deserialize_with = "deserialize_u64")]
    pub channel_id: u64,
    /// Optional connection details.
    #[serde(default)]
    pub options: ConnectOptions,
}

/// Player response returned by Lavalink-compatible routes.
#[derive(Debug, Clone, Serialize)]
pub struct PlayerResponse {
    /// Discord guild identifier.
    #[serde(rename = "guildId")]
    pub guild_id: String,
    /// Player state.
    #[serde(flatten)]
    pub state: PlayerState,
}

/// Pause/resume request.
#[derive(Debug, Clone, Deserialize)]
pub struct PauseRequest {
    /// Whether playback should be paused.
    pub paused: bool,
}

/// Seek request.
#[derive(Debug, Clone, Deserialize)]
pub struct SeekRequest {
    /// Target position in milliseconds.
    pub position: u64,
}

/// Volume request.
#[derive(Debug, Clone, Deserialize)]
pub struct VolumeRequest {
    /// Target volume, 0-1000.
    pub volume: u16,
}

/// Filter replacement request.
#[derive(Debug, Clone, Deserialize)]
pub struct FiltersRequest {
    /// Complete filter chain.
    pub filters: Filters,
}

/// Version information.
#[derive(Debug, Clone, Serialize)]
pub struct VersionInfo {
    /// Semantic major version.
    pub major: u32,
    /// Semantic minor version.
    pub minor: u32,
    /// Semantic patch version.
    pub patch: u32,
    /// Optional pre-release identifier.
    #[serde(rename = "preRelease")]
    pub pre_release: Option<String>,
    /// Build number.
    pub build: u32,
}

/// Git build information.
#[derive(Debug, Clone, Serialize)]
pub struct GitInfo {
    /// Commit hash.
    pub commit: String,
    /// Branch name.
    pub branch: String,
}

/// Node information.
#[derive(Debug, Clone, Serialize)]
pub struct NodeInfo {
    /// Protocol version.
    pub version: VersionInfo,
    /// Build timestamp.
    #[serde(rename = "buildTime")]
    pub build_time: i64,
    /// Git information.
    pub git: GitInfo,
    /// Whether the node runs on a JVM.
    pub jvm: bool,
    /// Runtime platform.
    pub platform: String,
    /// Available source managers.
    #[serde(rename = "sourceManagers")]
    pub source_managers: Vec<String>,
    /// Loaded plugins.
    pub plugins: Vec<Value>,
    /// Server capabilities.
    pub server: ServerInfo,
}

/// Server capability information.
#[derive(Debug, Clone, Serialize)]
pub struct ServerInfo {
    /// Whether sessions can be resumed.
    pub resuming: bool,
    /// Session resume timeout in milliseconds.
    #[serde(rename = "resumingTimeout")]
    pub resuming_timeout: u64,
}

/// A generic player-statistics response.
#[derive(Debug, Clone, Serialize)]
pub struct PlayerStats {
    /// Number of frames sent.
    #[serde(rename = "framesSent")]
    pub frames_sent: u64,
    /// Number of frames deferred.
    #[serde(rename = "framesDeferred")]
    pub frames_deferred: u64,
    /// Current player CPU usage estimate.
    #[serde(rename = "cpuUsage")]
    pub cpu_usage: f64,
    /// Current player memory usage estimate in bytes.
    #[serde(rename = "memoryUsage")]
    pub memory_usage: u64,
    /// Current playback position.
    pub position: u64,
}

/// Decoded track metadata.
#[derive(Debug, Clone, Serialize)]
pub struct DecodedTrack {
    /// Track information.
    pub info: TrackInfo,
    /// Plugin/source information.
    #[serde(rename = "pluginInfo")]
    pub plugin_info: crate::session::track::PluginInfo,
    /// Opaque user data.
    #[serde(rename = "userData", skip_serializing_if = "Option::is_none")]
    pub user_data: Option<Value>,
}

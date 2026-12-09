//! REST request and response models.
//!
//! The response shapes mirror the upstream Lavalink v4 protocol objects
//! (`dev.arbjerg.lavalink.protocol.v4`) so that existing v4 clients work
//! against this node without modification.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::session::{
    filters::Filters,
    player::{PlayerState, VoiceState},
    track::Track,
};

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
///
/// Upstream accepts a bare JSON array of encoded track strings.
pub type DecodeTracksRequest = Vec<String>;

/// A batch track-decoding response.
///
/// Upstream returns a bare JSON array of decoded tracks.
pub type DecodeTracksResponse = Vec<Track>;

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
///
/// The timeout is expressed in seconds, matching the upstream v4 protocol.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSessionRequest {
    /// Whether clients may resume this session.
    pub resuming: Option<bool>,
    /// Resume timeout in seconds.
    pub timeout: Option<u64>,
}

/// Session response.
///
/// The timeout is expressed in seconds, matching the upstream v4 protocol.
#[derive(Debug, Clone, Serialize)]
pub struct SessionInfo {
    /// Whether clients may resume this session.
    pub resuming: bool,
    /// Resume timeout in seconds.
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
    /// Current track, if any.
    pub track: Option<Track>,
    /// Current playback volume, 0-1000.
    pub volume: u16,
    /// Whether playback is paused.
    pub paused: bool,
    /// Player state.
    pub state: PlayerState,
    /// Voice connection state.
    pub voice: Option<VoiceState>,
    /// Active filters.
    pub filters: Filters,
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
    /// Full semantic version string.
    pub semver: String,
    /// Semantic major version.
    pub major: u32,
    /// Semantic minor version.
    pub minor: u32,
    /// Semantic patch version.
    pub patch: u32,
    /// Optional pre-release identifier.
    #[serde(rename = "preRelease")]
    pub pre_release: Option<String>,
}

impl VersionInfo {
    /// Parse a semantic version string into its components.
    #[must_use]
    pub fn from_semver(semver: &str) -> Self {
        let core = semver.split(['-', '+']).next().unwrap_or(semver);
        let mut parts = core.split('.');
        let parse = |part: Option<&str>| part.and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
        Self {
            semver: semver.to_owned(),
            major: parse(parts.next()),
            minor: parse(parts.next()),
            patch: parse(parts.next()),
            pre_release: semver
                .split_once('-')
                .map(|(_, rest)| rest.split('+').next().unwrap_or(rest).to_owned()),
        }
    }
}

/// Git build information.
#[derive(Debug, Clone, Serialize)]
pub struct GitInfo {
    /// Branch name.
    pub branch: String,
    /// Commit hash.
    pub commit: String,
    /// Commit timestamp in milliseconds.
    #[serde(rename = "commitTime")]
    pub commit_time: i64,
}

/// Plugin information.
#[derive(Debug, Clone, Serialize)]
pub struct PluginInfo {
    /// Plugin name.
    pub name: String,
    /// Plugin version.
    pub version: String,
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
    /// Whether the node runs on the JVM (this implementation does not).
    pub jvm: bool,
    /// Audio player library version.
    pub lavaplayer: String,
    /// Available source managers.
    #[serde(rename = "sourceManagers")]
    pub source_managers: Vec<String>,
    /// Enabled filters.
    pub filters: Vec<String>,
    /// Loaded plugins.
    pub plugins: Vec<PluginInfo>,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_parses_a_semver_string() {
        let version = VersionInfo::from_semver("4.2.2");
        assert_eq!(version.major, 4);
        assert_eq!(version.minor, 2);
        assert_eq!(version.patch, 2);
        assert!(version.pre_release.is_none());
    }

    #[test]
    fn session_info_uses_seconds_for_the_timeout() {
        let encoded = serde_json::to_value(SessionInfo {
            resuming: true,
            timeout: 30,
        })
        .expect("session info should serialize");
        assert_eq!(encoded["resuming"], true);
        assert_eq!(encoded["timeout"], 30);
        assert!(encoded.get("id").is_none());
    }
}

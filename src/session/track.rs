//! Lavalink track and load-result models.
//!
//! The JSON shapes mirror `dev.arbjerg.lavalink.protocol.v4` so that stock
//! Lavalink v4 clients can consume them unchanged.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::util::{error::ApiError, json, LavalinkException, Severity};

/// Metadata describing one playable track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackInfo {
    /// Provider-specific identifier.
    pub identifier: String,
    /// Whether seeking is supported.
    #[serde(rename = "isSeekable")]
    pub is_seekable: bool,
    /// Track author.
    pub author: String,
    /// Duration in milliseconds.
    pub length: u64,
    /// Whether the source is a live stream.
    #[serde(rename = "isStream")]
    pub is_stream: bool,
    /// Playback position in milliseconds.
    #[serde(default)]
    pub position: u64,
    /// Track title.
    pub title: String,
    /// Canonical URI.
    pub uri: Option<String>,
    /// Name of the source manager.
    #[serde(rename = "sourceName")]
    pub source_name: String,
    /// Cover-art URL.
    #[serde(rename = "artworkUrl")]
    pub artwork_url: Option<String>,
    /// International Standard Recording Code, when the provider exposes one.
    #[serde(default)]
    pub isrc: Option<String>,
}

/// Information about the plugin or source that resolved a track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginInfo {
    /// Source manager name.
    #[serde(rename = "sourceName")]
    pub source_name: String,
}

/// A track returned to a Lavalink client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    /// Opaque encoded track string.
    pub encoded: String,
    /// Track metadata.
    pub info: TrackInfo,
    /// Plugin/source metadata.
    #[serde(rename = "pluginInfo")]
    pub plugin_info: PluginInfo,
    /// Opaque user data.
    #[serde(rename = "userData", default = "empty_object")]
    pub user_data: Value,
}

/// Build an empty JSON object, used as the default for `userData`.
fn empty_object() -> Value {
    Value::Object(Map::new())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct EncodedTrack {
    version: u8,
    source: String,
    identifier: String,
    info: TrackInfo,
    #[serde(rename = "userData", default = "empty_object")]
    user_data: Value,
}

impl Track {
    /// Construct and encode a track.
    #[must_use]
    pub fn new(info: TrackInfo, source_name: impl Into<String>) -> Self {
        Self::with_user_data(info, source_name, empty_object())
    }

    /// Construct and encode a track with opaque user data attached.
    #[must_use]
    pub fn with_user_data(
        info: TrackInfo,
        source_name: impl Into<String>,
        user_data: Value,
    ) -> Self {
        let source_name = source_name.into();
        let encoded = EncodedTrack {
            version: 3,
            source: source_name.clone(),
            identifier: info.identifier.clone(),
            info: info.clone(),
            user_data: user_data.clone(),
        };
        let encoded =
            json::base64_encode(&serde_json::to_vec(&encoded).unwrap_or_else(|_| b"{}".to_vec()));
        Self {
            encoded,
            info,
            plugin_info: PluginInfo {
                source_name: source_name.clone(),
            },
            user_data,
        }
    }

    /// Decode an opaque track string.
    ///
    /// # Errors
    ///
    /// Returns an error when the value is not a valid encoded track.
    pub fn decode(encoded: &str) -> Result<Self, ApiError> {
        let bytes = json::base64_decode(encoded)?;
        let payload: EncodedTrack = serde_json::from_slice(&bytes)
            .map_err(|error| ApiError::BadRequest(format!("invalid encoded track: {error}")))?;
        if payload.version != 3 {
            return Err(ApiError::BadRequest(format!(
                "unsupported encoded track version {}",
                payload.version
            )));
        }
        Ok(Self {
            encoded: encoded.to_owned(),
            info: payload.info,
            plugin_info: PluginInfo {
                source_name: payload.source,
            },
            user_data: payload.user_data,
        })
    }
}

/// Source-specific resolved media.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackSource {
    /// Local filesystem path.
    Local(PathBuf),
    /// Direct HTTP(S) URL.
    Http(String),
    /// Provider-specific stream URL and metadata.
    Stream {
        /// Direct media URL.
        url: String,
        /// Optional seekable media URL.
        seek_url: Option<String>,
    },
}

/// Playlist metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistInfo {
    /// Playlist name.
    pub name: String,
    /// Selected track index, or -1 when no track is selected.
    #[serde(rename = "selectedTrack")]
    pub selected_track: i64,
}

/// Result of loading an identifier.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "loadType", rename_all = "lowercase")]
pub enum LoadResult {
    /// One track was resolved.
    Track {
        /// Track payload.
        data: Box<Track>,
    },
    /// A playlist was resolved.
    Playlist {
        /// Playlist payload.
        data: PlaylistData,
    },
    /// A search result was resolved.
    Search {
        /// Search payload.
        data: SearchData,
    },
    /// No playable result was found.
    Empty {
        /// Upstream sends `null` for the empty payload.
        #[serde(default)]
        data: Option<Value>,
    },
    /// The identifier could not be loaded.
    Error {
        /// Error payload.
        data: LavalinkException,
    },
}

impl LoadResult {
    /// Build a single-track result.
    #[must_use]
    pub fn track(track: Track) -> Self {
        Self::Track {
            data: Box::new(track),
        }
    }

    /// Build a playlist result.
    #[must_use]
    pub fn playlist(info: PlaylistInfo, plugin_info: Value, tracks: Vec<Track>) -> Self {
        Self::Playlist {
            data: PlaylistData {
                info,
                plugin_info,
                tracks,
            },
        }
    }

    /// Build a search result.
    #[must_use]
    pub fn search(tracks: Vec<Track>) -> Self {
        Self::Search {
            data: SearchData { tracks },
        }
    }

    /// Build an empty result.
    #[must_use]
    pub fn empty() -> Self {
        Self::Empty { data: None }
    }

    /// Build an error result.
    #[must_use]
    pub fn error(message: impl Into<String>, severity: Severity, cause: impl Into<String>) -> Self {
        Self::Error {
            data: LavalinkException {
                message: message.into(),
                severity,
                cause: cause.into(),
            },
        }
    }
}

/// Playlist result data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistData {
    /// Playlist metadata.
    pub info: PlaylistInfo,
    /// Plugin-provided playlist metadata.
    #[serde(rename = "pluginInfo", default = "empty_object")]
    pub plugin_info: Value,
    /// Tracks in the playlist.
    pub tracks: Vec<Track>,
}

/// Search result data. Serialized as a bare array of tracks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SearchData {
    /// Matching tracks.
    pub tracks: Vec<Track>,
}

/// Legacy alias kept for callers that still refer to the error payload type.
pub type LoadError = LavalinkException;

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_info() -> TrackInfo {
        TrackInfo {
            identifier: "abc".to_owned(),
            is_seekable: true,
            author: "Author".to_owned(),
            length: 1_000,
            is_stream: false,
            position: 0,
            title: "Title".to_owned(),
            uri: Some("https://example.com/abc".to_owned()),
            source_name: "http".to_owned(),
            artwork_url: None,
            isrc: None,
        }
    }

    #[test]
    fn track_round_trips_through_opaque_encoding() {
        let info = sample_info();
        let track = Track::new(info.clone(), "http");
        let decoded = Track::decode(&track.encoded).expect("track should decode");
        assert_eq!(decoded.info, info);
        assert_eq!(decoded.plugin_info.source_name, "http");
    }

    #[test]
    fn track_info_uses_the_v4_field_names() {
        let encoded = serde_json::to_value(sample_info()).expect("track info should serialize");
        assert!(encoded.get("artworkUrl").is_some());
        assert!(encoded.get("artUrl").is_none());
        assert!(encoded.get("sourceName").is_some());
        assert!(encoded.get("position").is_some());
        assert!(encoded.get("isrc").is_some());
    }

    #[test]
    fn search_results_serialize_as_a_bare_array() {
        let result = LoadResult::search(vec![Track::new(sample_info(), "http")]);
        let encoded = serde_json::to_value(&result).expect("load result should serialize");
        assert_eq!(encoded["loadType"], "search");
        assert!(encoded["data"].is_array());
    }

    #[test]
    fn empty_results_carry_a_null_payload() {
        let encoded =
            serde_json::to_value(LoadResult::empty()).expect("load result should serialize");
        assert_eq!(encoded["loadType"], "empty");
        assert!(encoded["data"].is_null());
    }
}

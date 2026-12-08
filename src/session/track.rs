//! Lavalink track and load-result models.

use std::{collections::HashMap, path::PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::util::{error::ApiError, json};

/// Metadata describing one playable track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackInfo {
    /// Provider-specific identifier.
    pub identifier: String,
    /// Whether the source is a live stream.
    #[serde(rename = "isStream")]
    pub is_stream: bool,
    /// Track title.
    pub title: String,
    /// Track author.
    pub author: String,
    /// Duration in milliseconds.
    pub length: u64,
    /// Whether seeking is supported.
    #[serde(rename = "isSeekable")]
    pub is_seekable: bool,
    /// Canonical URI.
    pub uri: Option<String>,
    /// Cover-art URL.
    #[serde(rename = "artUrl", skip_serializing_if = "Option::is_none")]
    pub art_url: Option<String>,
    /// Name of the source manager.
    pub source_name: String,
    /// Opaque user data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_data: Option<Value>,
}

/// Information about the plugin or source that resolved a track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginInfo {
    /// Plugin name.
    pub name: String,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_data: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct EncodedTrack {
    version: u8,
    source: String,
    identifier: String,
    info: TrackInfo,
    user_data: Option<Value>,
}

impl Track {
    /// Construct and encode a track.
    #[must_use]
    pub fn new(info: TrackInfo, source_name: impl Into<String>) -> Self {
        let source_name = source_name.into();
        let encoded = EncodedTrack {
            version: 3,
            source: source_name.clone(),
            identifier: info.identifier.clone(),
            info: info.clone(),
            user_data: info.user_data.clone(),
        };
        let encoded =
            json::base64_encode(&serde_json::to_vec(&encoded).unwrap_or_else(|_| b"{}".to_vec()));
        Self {
            encoded,
            info,
            plugin_info: PluginInfo {
                name: source_name.clone(),
                source_name,
            },
            user_data: None,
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
                name: payload.source.clone(),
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
    /// Selected track index.
    #[serde(rename = "selectedTrack")]
    pub selected_track: u64,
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
        /// Empty object.
        data: HashMap<String, Value>,
    },
    /// The identifier could not be loaded.
    Error {
        /// Error payload.
        data: LoadError,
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

    /// Build an empty result.
    #[must_use]
    pub fn empty() -> Self {
        Self::Empty {
            data: HashMap::new(),
        }
    }

    /// Build an error result.
    #[must_use]
    pub fn error(code: u32, message: impl Into<String>) -> Self {
        Self::Error {
            data: LoadError {
                code,
                message: message.into(),
                severity: crate::util::Severity::Common,
            },
        }
    }
}

/// Playlist result data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistData {
    /// Tracks in the playlist.
    pub tracks: Vec<Track>,
    /// Playlist metadata.
    #[serde(rename = "playlistInfo")]
    pub playlist_info: PlaylistInfo,
}

/// Search result data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchData {
    /// Matching tracks.
    pub tracks: Vec<Track>,
}

/// Load error data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoadError {
    /// Numeric error code.
    pub code: u32,
    /// Error message.
    pub message: String,
    /// Error severity.
    pub severity: crate::util::Severity,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_round_trips_through_opaque_encoding() {
        let info = TrackInfo {
            identifier: "abc".to_owned(),
            is_stream: false,
            title: "Title".to_owned(),
            author: "Author".to_owned(),
            length: 1_000,
            is_seekable: true,
            uri: Some("https://example.com/abc".to_owned()),
            art_url: None,
            source_name: "http".to_owned(),
            user_data: None,
        };
        let track = Track::new(info.clone(), "http");
        let decoded = Track::decode(&track.encoded).expect("track should decode");
        assert_eq!(decoded.info, info);
        assert_eq!(decoded.plugin_info.source_name, "http");
    }
}

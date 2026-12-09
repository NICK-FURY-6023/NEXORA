//! Track data: encoded, identifier, uri, author, duration, source_name, plugin_info.

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// Track data matching Lavalink v4 track structure.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    /// Base64-encoded track data (opaque to the node)
    pub encoded: String,
    /// Track identifier (URL or search query)
    pub identifier: String,
    /// Track URI (playable stream URL)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uri: Option<String>,
    /// Track author
    pub author: String,
    /// Track title
    pub title: String,
    /// Duration in milliseconds
    pub duration: u64,
    /// Source name (youtube, soundcloud, etc.)
    pub source_name: String,
    /// Plugin-specific info
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin_info: Option<PluginInfo>,
    /// Stream flag (whether it's a live stream)
    #[serde(default)]
    pub is_stream: bool,
    /// When the track was loaded
    #[serde(default = "default_load_time")]
    pub load_time: u64,
}

fn default_load_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Plugin-specific track information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginInfo {
    /// Plugin name
    pub plugin: String,
    /// Additional plugin data
    #[serde(flatten)]
    pub data: serde_json::Value,
}

/// Search result from track loading.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadResult {
    /// Load status
    pub load_type: LoadType,
    /// Playlist info (if playlist)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playlist_info: Option<PlaylistInfo>,
    /// Tracks
    pub tracks: Vec<Track>,
}

/// Load type enum matching Lavalink v4.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LoadType {
    TrackLoaded,
    PlaylistLoaded,
    SearchResult,
    NoMatches,
    LoadFailed,
}

/// Playlist info.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistInfo {
    /// Playlist name
    pub name: String,
    /// Selected track index
    pub selected_track: Option<u32>,
}

impl Track {
    /// Create a new track.
    pub fn new(
        encoded: String,
        identifier: String,
        author: String,
        title: String,
        duration: u64,
        source_name: String,
    ) -> Self {
        Self {
            encoded,
            identifier,
            uri: None,
            author,
            title,
            duration,
            source_name,
            plugin_info: None,
            is_stream: false,
            load_time: default_load_time(),
        }
    }

    /// Create a track with URI.
    pub fn with_uri(
        encoded: String,
        identifier: String,
        uri: String,
        author: String,
        title: String,
        duration: u64,
        source_name: String,
    ) -> Self {
        Self {
            encoded,
            identifier,
            uri: Some(uri),
            author,
            title,
            duration,
            source_name,
            plugin_info: None,
            is_stream: false,
            load_time: default_load_time(),
        }
    }

    /// Check if track is a stream (live).
    pub fn is_stream(&self) -> bool {
        self.is_stream
    }

    /// Get duration in seconds.
    pub fn duration_secs(&self) -> f64 {
        self.duration as f64 / 1000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_track_create() {
        let track = Track::new(
            "encoded_data".to_string(),
            "https://youtube.com/watch?v=abc".to_string(),
            "Author".to_string(),
            "Song Title".to_string(),
            300000,
            "youtube".to_string(),
        );

        assert_eq!(track.author, "Author");
        assert_eq!(track.title, "Song Title");
        assert_eq!(track.duration, 300000);
        assert_eq!(track.source_name, "youtube");
        assert_eq!(track.duration_secs(), 300.0);
        assert!(!track.is_stream());
    }

    #[test]
    fn test_track_with_uri() {
        let track = Track::with_uri(
            "encoded".to_string(),
            "https://youtube.com/watch?v=abc".to_string(),
            "https://stream.example.com/audio".to_string(),
            "Author".to_string(),
            "Title".to_string(),
            180000,
            "youtube".to_string(),
        );

        assert_eq!(track.uri, Some("https://stream.example.com/audio".to_string()));
    }

    #[test]
    fn test_track_serialization() {
        let track = Track::new(
            "encoded".to_string(),
            "id".to_string(),
            "Author".to_string(),
            "Title".to_string(),
            1000,
            "test".to_string(),
        );

        let json = serde_json::to_string(&track).unwrap();
        let deserialized: Track = serde_json::from_str(&json).unwrap();
        assert_eq!(track.author, deserialized.author);
        assert_eq!(track.title, deserialized.title);
    }

    #[test]
    fn test_load_type_serialization() {
        let json = serde_json::to_string(&LoadType::TrackLoaded).unwrap();
        assert_eq!(json, "\"TRACK_LOADED\"");

        let json = serde_json::to_string(&LoadType::NoMatches).unwrap();
        assert_eq!(json, "\"NO_MATCHES\"");
    }
}
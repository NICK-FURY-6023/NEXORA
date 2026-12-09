//! Source module - audio source handlers for YouTube, SoundCloud, Twitch, HTTP, local files.

pub mod http;
pub mod local;
pub mod stream;
pub mod youtube;
pub mod soundcloud;
pub mod twitch;
pub mod manager;

pub use http::HttpSource;
pub use local::LocalSource;
pub use stream::SourceInfo;
pub use twitch::TwitchSource;
pub use youtube::YouTubeSource;
pub use soundcloud::SoundCloudSource;
pub use manager::SourceManager;

use crate::error::{LavalinkError, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Source type enum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceType {
    YouTube,
    SoundCloud,
    Twitch,
    Http,
    Local,
}

/// Stream source trait.
#[async_trait]
pub trait StreamSource: Send + Sync {
    /// Get the source type.
    fn source_type(&self) -> SourceType;

    /// Resolve a URL/identifier to a streamable URL and metadata.
    async fn resolve(&self, identifier: &str) -> Result<SourceInfo>;

    /// Get the stream URL for playback.
    async fn get_stream_url(&self, info: &SourceInfo) -> Result<String>;

    /// Check if this source can handle the given identifier.
    fn can_handle(&self, identifier: &str) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_youtube_source() {
        let source = YouTubeSource::new(true, None);
        assert!(source.is_enabled());
        assert!(source.can_handle("https://youtube.com/watch?v=abc"));
        assert!(!source.can_handle("https://example.com"));

        let info = source.resolve("https://youtube.com/watch?v=abc").await.unwrap();
        assert_eq!(info.source_type, SourceType::YouTube);
    }

    #[tokio::test]
    async fn test_soundcloud_source() {
        let source = SoundCloudSource::new(true, None);
        assert!(source.can_handle("https://soundcloud.com/artist/track"));
        assert!(!source.can_handle("https://youtube.com"));
    }

    #[tokio::test]
    async fn test_twitch_source() {
        let source = TwitchSource::new(true);
        assert!(source.can_handle("https://twitch.tv/channel"));
        assert!(!source.can_handle("https://youtube.com"));
    }

    #[tokio::test]
    async fn test_http_source() {
        let source = HttpSource::new(true);
        assert!(source.can_handle("https://example.com/audio.mp3"));
        assert!(!source.can_handle("ftp://example.com"));

        let info = source.resolve("https://example.com/audio.mp3").await.unwrap();
        assert_eq!(info.source_type, SourceType::Http);
    }

    #[tokio::test]
    async fn test_disabled_source() {
        let source = YouTubeSource::new(false, None);
        let result = source.resolve("https://youtube.com/watch?v=abc").await;
        assert!(result.is_err());
    }
}
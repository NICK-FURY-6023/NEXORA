//! Pluggable track sources and source auto-detection.

pub mod http;
pub mod local;
pub mod manager;
pub mod soundcloud;
pub mod stream;
pub mod twitch;
pub mod twitch_live;
pub mod twitch_vod;
pub mod youtube;

use async_trait::async_trait;
use thiserror::Error;

use crate::session::track::{Track, TrackSource};

/// Error returned by a source manager.
#[derive(Debug, Error)]
pub enum SourceError {
    /// The identifier is not supported by this source.
    #[error("unsupported identifier: {0}")]
    Unsupported(String),
    /// The source could not find a match.
    #[error("no matches found")]
    NotFound,
    /// A network or provider request failed.
    #[error("source request failed: {0}")]
    Request(String),
    /// The provider response was invalid.
    #[error("invalid provider response: {0}")]
    InvalidResponse(String),
    /// A local file could not be accessed.
    #[error("local source error: {0}")]
    Local(String),
    /// The request violated source security policy.
    #[error("source request denied: {0}")]
    Denied(String),
}

/// A track plus the resolved media location.
#[derive(Debug, Clone)]
pub struct ResolvedTrack {
    /// Public track metadata.
    pub track: Track,
    /// Direct media location.
    pub source: TrackSource,
}

/// A source manager capable of searching and resolving identifiers.
#[async_trait]
pub trait AudioSource: Send + Sync {
    /// Stable source-manager name.
    fn name(&self) -> &str;

    /// Search for tracks.
    async fn search(&self, query: &str) -> Result<Vec<Track>, SourceError>;

    /// Resolve a direct identifier to playable media.
    async fn resolve(&self, identifier: &str) -> Result<ResolvedTrack, SourceError>;
}

/// Metadata-only result used by providers that need a plugin for playback.
#[derive(Debug, Clone)]
pub struct SourceMetadata {
    /// Provider identifier.
    pub identifier: String,
    /// Track title.
    pub title: String,
    /// Track author.
    pub author: String,
    /// Duration in milliseconds.
    pub duration_ms: u64,
    /// Canonical URL.
    pub uri: Option<String>,
    /// Cover-art URL.
    pub art_url: Option<String>,
    /// Whether the source is a live stream.
    pub is_stream: bool,
}


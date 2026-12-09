//! Source manager: auto-select source based on URL/identifier.

use crate::error::{LavalinkError, Result};
use crate::source::{
    HttpSource, LocalSource, SoundCloudSource, SourceType, StreamSource,
    TwitchSource, YouTubeSource,
};
use crate::config::lavalink::SourceConfig;
use dashmap::DashMap;
use std::sync::Arc;

/// Source manager that auto-selects the appropriate source handler.
pub struct SourceManager {
    sources: Vec<Arc<dyn StreamSource>>,
    config: SourceConfig,
}

impl Clone for SourceManager {
    fn clone(&self) -> Self {
        Self {
            sources: self.sources.clone(),
            config: self.config.clone(),
        }
    }
}

impl SourceManager {
    /// Create a new source manager.
    pub async fn new(config: &SourceConfig) -> Result<Self> {
        let mut sources: Vec<Arc<dyn StreamSource>> = Vec::new();

        if config.youtube {
            sources.push(Arc::new(YouTubeSource::new(true, None)));
        }
        if config.soundcloud {
            sources.push(Arc::new(SoundCloudSource::new(true, None)));
        }
        if config.twitch {
            sources.push(Arc::new(TwitchSource::new(true)));
        }
        if config.http {
            sources.push(Arc::new(HttpSource::new(true)));
        }
        if config.local {
            sources.push(Arc::new(LocalSource::new(true)));
        }

        Ok(Self {
            sources,
            config: config.clone(),
        })
    }

    /// Resolve an identifier using the appropriate source.
    pub async fn resolve(&self, identifier: &str) -> Result<crate::source::SourceInfo> {
        for source in &self.sources {
            if source.can_handle(identifier) {
                return source.resolve(identifier).await;
            }
        }

        // Try as HTTP URL as fallback
        if identifier.starts_with("http://") || identifier.starts_with("https://") {
            let http_source = HttpSource::new(true);
            return http_source.resolve(identifier).await;
        }

        Err(LavalinkError::Source(format!(
            "No source handler found for identifier: {}",
            identifier
        )))
    }

    /// Get stream URL for a resolved source info.
    pub async fn get_stream_url(
        &self,
        info: &crate::source::SourceInfo,
    ) -> Result<String> {
        for source in &self.sources {
            if source.source_type() == info.source_type {
                return source.get_stream_url(info).await;
            }
        }
        Err(LavalinkError::Source(format!(
            "No source handler for type: {:?}",
            info.source_type
        )))
    }

    /// Get all registered source types.
    pub fn source_types(&self) -> Vec<SourceType> {
        self.sources.iter().map(|s| s.source_type()).collect()
    }

    /// Check if a source type is enabled.
    pub fn is_source_enabled(&self, source_type: SourceType) -> bool {
        self.sources.iter().any(|s| s.source_type() == source_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::lavalink::SourceConfig;

    #[tokio::test]
    async fn test_source_manager_create() {
        let config = SourceConfig::default();
        let manager = SourceManager::new(&config).await.unwrap();
        assert!(!manager.sources.is_empty());
    }

    #[tokio::test]
    async fn test_source_manager_resolve_youtube() {
        let config = SourceConfig::default();
        let manager = SourceManager::new(&config).await.unwrap();

        let info = manager
            .resolve("https://youtube.com/watch?v=abc")
            .await
            .unwrap();
        assert_eq!(info.source_type, SourceType::YouTube);
    }

    #[tokio::test]
    async fn test_source_manager_resolve_http() {
        let config = SourceConfig::default();
        let manager = SourceManager::new(&config).await.unwrap();

        let info = manager
            .resolve("https://example.com/audio.mp3")
            .await
            .unwrap();
        assert_eq!(info.source_type, SourceType::Http);
    }

    #[tokio::test]
    async fn test_source_manager_no_handler() {
        let config = SourceConfig::default();
        let manager = SourceManager::new(&config).await.unwrap();

        let result = manager.resolve("ftp://example.com/file").await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_source_types() {
        let config = SourceConfig::default();
        let manager = SourceManager::new(&config).await.unwrap();
        let types = manager.source_types();
        assert!(types.contains(&SourceType::YouTube));
        assert!(types.contains(&SourceType::Http));
    }
}
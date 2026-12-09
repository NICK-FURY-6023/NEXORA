//! YouTube source stub.

use crate::error::Result;
use async_trait::async_trait;
use crate::source::{SourceInfo, SourceType, StreamSource};

/// YouTube source - uses the implementation in mod.rs
pub struct YouTubeSource {
    pub enabled: bool,
    pub api_key: Option<String>,
}

impl YouTubeSource {
    pub fn new(enabled: bool, api_key: Option<String>) -> Self {
        Self { enabled, api_key }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

#[async_trait]
impl StreamSource for YouTubeSource {
    fn source_type(&self) -> SourceType {
        SourceType::YouTube
    }

    async fn resolve(&self, identifier: &str) -> Result<SourceInfo> {
        Ok(SourceInfo {
            source_type: SourceType::YouTube,
            url: identifier.to_string(),
            title: None,
            author: None,
            duration: None,
        })
    }

    async fn get_stream_url(&self, info: &SourceInfo) -> Result<String> {
        Ok(info.url.clone())
    }

    fn can_handle(&self, identifier: &str) -> bool {
        identifier.contains("youtube.com")
            || identifier.contains("youtu.be")
            || identifier.contains("music.youtube.com")
    }
}
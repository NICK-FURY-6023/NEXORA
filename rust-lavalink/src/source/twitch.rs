//! Twitch source stub.

use crate::error::Result;
use async_trait::async_trait;
use crate::source::{SourceInfo, SourceType, StreamSource};

/// Twitch source - uses the implementation in mod.rs
pub struct TwitchSource {
    pub enabled: bool,
}

impl TwitchSource {
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }
}

#[async_trait]
impl StreamSource for TwitchSource {
    fn source_type(&self) -> SourceType {
        SourceType::Twitch
    }

    async fn resolve(&self, identifier: &str) -> Result<SourceInfo> {
        Ok(SourceInfo {
            source_type: SourceType::Twitch,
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
        identifier.contains("twitch.tv")
    }
}
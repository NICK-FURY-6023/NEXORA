//! SoundCloud source stub.

use crate::error::Result;
use async_trait::async_trait;
use crate::source::{SourceInfo, SourceType, StreamSource};

/// SoundCloud source - uses the implementation in mod.rs
pub struct SoundCloudSource {
    pub enabled: bool,
    pub client_id: Option<String>,
}

impl SoundCloudSource {
    pub fn new(enabled: bool, client_id: Option<String>) -> Self {
        Self { enabled, client_id }
    }
}

#[async_trait]
impl StreamSource for SoundCloudSource {
    fn source_type(&self) -> SourceType {
        SourceType::SoundCloud
    }

    async fn resolve(&self, identifier: &str) -> Result<SourceInfo> {
        Ok(SourceInfo {
            source_type: SourceType::SoundCloud,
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
        identifier.contains("soundcloud.com")
    }
}
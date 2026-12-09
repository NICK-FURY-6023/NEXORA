//! Local file source stub.

use crate::error::Result;
use async_trait::async_trait;
use crate::source::{SourceInfo, SourceType, StreamSource};

/// Local file source - uses the implementation in mod.rs
pub struct LocalSource {
    pub enabled: bool,
}

impl LocalSource {
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }
}

#[async_trait]
impl StreamSource for LocalSource {
    fn source_type(&self) -> SourceType {
        SourceType::Local
    }

    async fn resolve(&self, identifier: &str) -> Result<SourceInfo> {
        Ok(SourceInfo {
            source_type: SourceType::Local,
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
        std::path::Path::new(identifier).exists() || identifier.contains('.')
    }
}
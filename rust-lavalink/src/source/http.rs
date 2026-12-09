//! HTTP/HTTPS direct stream source stub.

use crate::error::Result;
use async_trait::async_trait;
use crate::source::{SourceInfo, SourceType, StreamSource};

/// HTTP source - uses the implementation in mod.rs
pub struct HttpSource {
    pub enabled: bool,
}

impl HttpSource {
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }
}

#[async_trait]
impl StreamSource for HttpSource {
    fn source_type(&self) -> SourceType {
        SourceType::Http
    }

    async fn resolve(&self, identifier: &str) -> Result<SourceInfo> {
        Ok(SourceInfo {
            source_type: SourceType::Http,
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
        identifier.starts_with("http://") || identifier.starts_with("https://")
    }
}
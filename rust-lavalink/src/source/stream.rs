//! Stream source - generic stream source with metadata.

use serde::{Deserialize, Serialize};
use crate::source::SourceType;

/// Generic stream source information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceInfo {
    pub source_type: SourceType,
    pub url: String,
    pub title: Option<String>,
    pub author: Option<String>,
    pub duration: Option<u64>,
}

/// Generic stream source implementation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamSourceImpl {
    pub url: String,
    pub mime_type: Option<String>,
    pub content_length: Option<u64>,
    pub supports_range: bool,
}

impl StreamSourceImpl {
    pub fn new(url: String) -> Self {
        Self {
            url,
            mime_type: None,
            content_length: None,
            supports_range: true,
        }
    }
}
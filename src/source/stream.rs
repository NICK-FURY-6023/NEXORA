//! Generic metadata stream source.

use async_trait::async_trait;

use crate::{
    session::track::{Track, TrackInfo},
    source::{AudioSource, ResolvedTrack, SourceError, SourceMetadata},
};

/// A generic source driven by an explicit URL and optional metadata.
#[derive(Debug, Clone)]
pub struct GenericStreamSource {
    /// Source manager name.
    pub name: String,
    /// Canonical public URL.
    pub url: String,
    /// Optional title.
    pub title: Option<String>,
    /// Optional author.
    pub author: Option<String>,
}

impl GenericStreamSource {
    /// Create a generic stream source.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        url: impl Into<String>,
        title: Option<String>,
        author: Option<String>,
    ) -> Self {
        Self {
            name: name.into(),
            url: url.into(),
            title,
            author,
        }
    }

    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            identifier: self.url.clone(),
            title: self
                .title
                .clone()
                .unwrap_or_else(|| "Unknown stream".to_owned()),
            author: self.author.clone().unwrap_or_else(|| "Unknown".to_owned()),
            duration_ms: 0,
            uri: Some(self.url.clone()),
            art_url: None,
            is_stream: true,
        }
    }
}

#[async_trait]
impl AudioSource for GenericStreamSource {
    fn name(&self) -> &str {
        &self.name
    }

    async fn search(&self, _query: &str) -> Result<Vec<Track>, SourceError> {
        let metadata = self.metadata();
        Ok(vec![Track::new(
            TrackInfo {
                identifier: metadata.identifier,
                is_stream: metadata.is_stream,
                title: metadata.title,
                author: metadata.author,
                length: metadata.duration_ms,
                is_seekable: false,
                uri: metadata.uri,
                artwork_url: metadata.art_url,
                source_name: self.name.clone(),
                position: 0,
                isrc: None,
            },
            &self.name,
        )])
    }

    async fn resolve(&self, identifier: &str) -> Result<ResolvedTrack, SourceError> {
        if identifier != self.url {
            return Err(SourceError::Unsupported(identifier.to_owned()));
        }
        let metadata = self.metadata();
        let track = Track::new(
            TrackInfo {
                identifier: metadata.identifier,
                is_stream: metadata.is_stream,
                title: metadata.title,
                author: metadata.author,
                length: metadata.duration_ms,
                is_seekable: false,
                uri: metadata.uri,
                artwork_url: metadata.art_url,
                source_name: self.name.clone(),
                position: 0,
                isrc: None,
            },
            &self.name,
        );
        Ok(ResolvedTrack {
            track,
            source: crate::session::track::TrackSource::Stream {
                url: self.url.clone(),
                seek_url: None,
            },
        })
    }
}

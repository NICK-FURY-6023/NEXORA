//! Twitch live-stream source alias.

use std::sync::Arc;

use crate::source::{twitch::TwitchSource, AudioSource, SourceError};

/// Twitch live source manager.
pub struct TwitchLiveSource {
    inner: Arc<TwitchSource>,
}

impl TwitchLiveSource {
    /// Create a live source from a shared Twitch source.
    #[must_use]
    pub fn new(inner: Arc<TwitchSource>) -> Self {
        Self { inner }
    }
}

#[async_trait::async_trait]
impl AudioSource for TwitchLiveSource {
    fn name(&self) -> &str {
        "twitch-live"
    }

    async fn search(&self, query: &str) -> Result<Vec<crate::session::track::Track>, SourceError> {
        self.inner.search(query).await
    }

    async fn resolve(
        &self,
        identifier: &str,
    ) -> Result<crate::source::ResolvedTrack, SourceError> {
        self.inner.resolve(identifier).await
    }
}


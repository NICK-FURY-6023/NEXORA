//! Source registry and automatic source selection.

use std::sync::Arc;

use crate::{
    session::track::{LoadResult, Track},
    source::{AudioSource, SourceError},
};

/// Registry of available source managers.
#[derive(Default)]
pub struct SourceManager {
    sources: parking_lot::RwLock<Vec<Arc<dyn AudioSource>>>,
}

impl SourceManager {
    /// Create an empty source manager.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a source manager.
    pub fn register(&self, source: Arc<dyn AudioSource>) {
        let mut sources = self.sources.write();
        if sources
            .iter()
            .any(|registered| registered.name() == source.name())
        {
            return;
        }
        sources.push(source);
    }

    /// Remove a source manager.
    pub fn remove(&self, name: &str) -> bool {
        let mut sources = self.sources.write();
        let old_len = sources.len();
        sources.retain(|source| source.name() != name);
        sources.len() != old_len
    }

    /// List registered source names.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.sources
            .read()
            .iter()
            .map(|source| source.name().to_owned())
            .collect()
    }

    /// Find a source by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<Arc<dyn AudioSource>> {
        self.sources
            .read()
            .iter()
            .find(|source| source.name() == name)
            .map(Arc::clone)
    }

    /// Detect the source manager for an identifier.
    #[must_use]
    pub fn detect(&self, identifier: &str) -> Option<Arc<dyn AudioSource>> {
        let lower = identifier.to_ascii_lowercase();
        let selected = if lower.starts_with("http://") || lower.starts_with("https://") {
            "http"
        } else if lower.contains("youtube.com/")
            || lower.contains("youtu.be/")
            || lower.starts_with("ytsearch:")
            || lower.starts_with("ytmsearch:")
        {
            "youtube"
        } else if lower.contains("twitch.tv/") || lower.starts_with("twitch:") {
            "twitch"
        } else if lower.contains("soundcloud.com/") || lower.starts_with("scsearch:") {
            "soundcloud"
        } else if std::path::Path::new(identifier).is_file() {
            "local"
        } else {
            "http"
        };
        self.get(selected)
    }

    /// Resolve a direct identifier.
    ///
    /// # Errors
    ///
    /// Returns an error when no source can handle the identifier.
    pub async fn resolve(&self, identifier: &str) -> Result<LoadResult, SourceError> {
        let source = self
            .detect(identifier)
            .ok_or_else(|| SourceError::Unsupported(identifier.to_owned()))?;
        let resolved = source.resolve(identifier).await?;
        Ok(LoadResult::track(resolved.track))
    }

    /// Search all registered sources.
    ///
    /// # Errors
    ///
    /// Returns an error only when all providers fail without returning a
    /// usable result.
    pub async fn search(&self, query: &str) -> Result<LoadResult, SourceError> {
        let sources = self.sources.read().clone();
        let mut last_error = None;
        for source in sources {
            match source.search(query).await {
                Ok(tracks) if !tracks.is_empty() => {
                    return Ok(LoadResult::Search {
                        data: crate::session::track::SearchData { tracks },
                    });
                }
                Ok(_) => {}
                Err(error) => last_error = Some(error),
            }
        }
        if let Some(error) = last_error {
            Err(error)
        } else {
            Ok(LoadResult::empty())
        }
    }

    /// Load a direct track or perform a search.
    ///
    /// # Errors
    ///
    /// Returns source errors when identifier resolution fails.
    pub async fn load(&self, identifier: &str) -> Result<LoadResult, SourceError> {
        if identifier.starts_with("ytsearch:")
            || identifier.starts_with("ytmsearch:")
            || identifier.starts_with("scsearch:")
        {
            self.search(identifier).await
        } else if self.detect(identifier).is_some() {
            self.resolve(identifier).await
        } else {
            self.search(identifier).await
        }
    }

    /// Resolve a direct track while retaining its source location.
    ///
    /// # Errors
    ///
    /// Returns source errors when identifier resolution fails.
    pub async fn resolve_media(
        &self,
        identifier: &str,
    ) -> Result<crate::source::ResolvedTrack, SourceError> {
        let source = self
            .detect(identifier)
            .ok_or_else(|| SourceError::Unsupported(identifier.to_owned()))?;
        source.resolve(identifier).await
    }

    /// Resolve an identifier through a specific registered source manager.
    ///
    /// # Errors
    ///
    /// Returns an error when the source is unavailable or resolution fails.
    pub async fn resolve_with_source(
        &self,
        source_name: &str,
        identifier: &str,
    ) -> Result<crate::source::ResolvedTrack, SourceError> {
        let source = self
            .get(source_name)
            .ok_or_else(|| SourceError::Unsupported(source_name.to_owned()))?;
        source.resolve(identifier).await
    }

    /// Search a specific source by name.
    ///
    /// # Errors
    ///
    /// Returns an error for an unknown source or a provider failure.
    pub async fn search_source(&self, name: &str, query: &str) -> Result<Vec<Track>, SourceError> {
        let source = self
            .get(name)
            .ok_or_else(|| SourceError::Unsupported(name.to_owned()))?;
        source.search(query).await
    }
}

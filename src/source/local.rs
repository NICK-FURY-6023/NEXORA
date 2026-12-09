//! Local media source restricted to configured directories.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lofty::{
    file::{AudioFile, TaggedFileExt},
    probe::Probe,
    tag::Accessor,
};

use crate::{
    session::track::{Track, TrackInfo, TrackSource},
    source::{AudioSource, ResolvedTrack, SourceError},
};

/// Source manager for local audio files.
#[derive(Debug, Clone)]
pub struct LocalSource {
    roots: Vec<PathBuf>,
}

impl LocalSource {
    /// Create a local source rooted at the supplied directories.
    #[must_use]
    pub fn new(roots: Vec<PathBuf>) -> Self {
        Self { roots }
    }

    fn resolve_path(&self, identifier: &str) -> Result<PathBuf, SourceError> {
        let requested = PathBuf::from(identifier);
        let requested = if requested.is_absolute() {
            requested
        } else {
            std::env::current_dir()
                .map_err(|error| SourceError::Local(error.to_string()))?
                .join(requested)
        };
        let canonical = requested
            .canonicalize()
            .map_err(|error| SourceError::Local(format!("{identifier}: {error}")))?;
        let allowed = self
            .roots
            .iter()
            .filter_map(|root| root.canonicalize().ok())
            .any(|root| canonical.starts_with(root));
        if !allowed {
            return Err(SourceError::Denied(format!(
                "local file is outside configured roots: {identifier}"
            )));
        }
        Ok(normalize_path(&canonical))
    }
}

#[async_trait]
impl AudioSource for LocalSource {
    fn name(&self) -> &str {
        "local"
    }

    async fn search(&self, query: &str) -> Result<Vec<Track>, SourceError> {
        let resolved = self.resolve(query).await?;
        Ok(vec![resolved.track])
    }

    async fn resolve(&self, identifier: &str) -> Result<ResolvedTrack, SourceError> {
        let path = self.resolve_path(identifier)?;
        if !path.is_file() {
            return Err(SourceError::NotFound);
        }
        let tagged = Probe::open(&path)
            .and_then(|probe| probe.read())
            .map_err(|error| SourceError::Local(error.to_string()))?;
        // Tags are optional: a plain WAV carries no metadata but is still playable.
        let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
        let title = tag
            .and_then(|tag| tag.title().map(|value| value.to_string()))
            .unwrap_or_else(|| file_stem(&path));
        let author = tag
            .and_then(|tag| tag.artist().map(|value| value.to_string()))
            .unwrap_or_else(|| "Unknown".to_owned());
        let duration = tagged.properties().duration().as_millis() as u64;
        let track = Track::new(
            TrackInfo {
                identifier: path.to_string_lossy().into_owned(),
                is_stream: false,
                title,
                author,
                length: duration,
                is_seekable: true,
                uri: Some(path.to_string_lossy().into_owned()),
                artwork_url: None,
                source_name: "local".to_owned(),
                position: 0,
                isrc: None,
            },
            "local",
        );
        Ok(ResolvedTrack {
            track,
            source: TrackSource::Local(path),
        })
    }
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("Unknown")
        .to_owned()
}

fn normalize_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{unc}"));
        }
        if let Some(disk) = text.strip_prefix(r"\\?\") {
            return PathBuf::from(disk);
        }
    }

    path.to_path_buf()
}

//! SoundCloud source using the public v2 API.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use serde_json::Value;

use crate::{
    session::track::{Track, TrackInfo, TrackSource},
    source::{AudioSource, ResolvedTrack, SourceError},
};

const SOUNDCLOUD_API: &str = "https://api-v2.soundcloud.com";

/// SoundCloud source manager.
pub struct SoundcloudSource {
    client: Client,
    client_id: String,
}

impl SoundcloudSource {
    /// Create a SoundCloud source.
    ///
    /// # Errors
    ///
    /// Returns an error when the HTTP client cannot be created.
    pub fn new() -> Result<Self, SourceError> {
        crate::util::crypto::install_tls_provider();
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .user_agent(concat!("lavalink-rs/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| SourceError::Request(error.to_string()))?;
        Ok(Self {
            client,
            client_id: std::env::var("SOUNDCLOUD_CLIENT_ID").unwrap_or_default(),
        })
    }

    async fn discover_client_id(&self) -> Result<String, SourceError> {
        if !self.client_id.is_empty() {
            return Ok(self.client_id.clone());
        }
        let html = self
            .client
            .get("https://soundcloud.com/")
            .send()
            .await
            .map_err(|error| SourceError::Request(error.to_string()))?
            .text()
            .await
            .map_err(|error| SourceError::Request(error.to_string()))?;
        let marker = "\"client_id\":\"";
        let start = html.find(marker).ok_or_else(|| {
            SourceError::InvalidResponse("could not discover SoundCloud client ID".to_owned())
        })? + marker.len();
        let rest = &html[start..];
        let end = rest.find('"').ok_or_else(|| {
            SourceError::InvalidResponse("malformed SoundCloud client ID".to_owned())
        })?;
        Ok(rest[..end].to_owned())
    }

    async fn get_json(&self, url: &str) -> Result<Value, SourceError> {
        let client_id = self.discover_client_id().await?;
        let separator = if url.contains('?') { '&' } else { '?' };
        let response = self
            .client
            .get(format!("{url}{separator}client_id={client_id}"))
            .send()
            .await
            .map_err(|error| SourceError::Request(error.to_string()))?;
        if !response.status().is_success() {
            return Err(SourceError::Request(format!(
                "SoundCloud returned HTTP {}",
                response.status().as_u16()
            )));
        }
        response
            .json()
            .await
            .map_err(|error| SourceError::InvalidResponse(error.to_string()))
    }
}

#[async_trait]
impl AudioSource for SoundcloudSource {
    fn name(&self) -> &str {
        "soundcloud"
    }

    async fn search(&self, query: &str) -> Result<Vec<Track>, SourceError> {
        let query = query.strip_prefix("scsearch:").unwrap_or(query);
        let response = self
            .get_json(&format!(
                "{SOUNDCLOUD_API}/search/tracks?q={}",
                url::form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>()
            ))
            .await?;
        let collection = response
            .get("collection")
            .and_then(Value::as_array)
            .ok_or_else(|| SourceError::InvalidResponse("search has no collection".to_owned()))?;
        Ok(collection
            .iter()
            .map(soundcloud_track)
            .collect::<Result<Vec<_>, _>>()?)
    }

    async fn resolve(&self, identifier: &str) -> Result<ResolvedTrack, SourceError> {
        let response = self
            .get_json(&format!(
                "{SOUNDCLOUD_API}/resolve?url={}",
                url::form_urlencoded::byte_serialize(identifier.as_bytes()).collect::<String>()
            ))
            .await?;
        let track = soundcloud_track(&response)?;
        let stream_url = response
            .get("streamUrl")
            .and_then(Value::as_str)
            .ok_or_else(|| SourceError::InvalidResponse("track has no stream URL".to_owned()))?
            .to_owned();
        Ok(ResolvedTrack {
            track,
            source: TrackSource::Stream {
                url: stream_url,
                seek_url: None,
            },
        })
    }
}

fn soundcloud_track(value: &Value) -> Result<Track, SourceError> {
    let id = value
        .get("id")
        .and_then(Value::as_u64)
        .ok_or_else(|| SourceError::InvalidResponse("track has no numeric ID".to_owned()))?;
    let title = value
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("Unknown SoundCloud track")
        .to_owned();
    let author = value
        .get("user")
        .and_then(|user| user.get("username"))
        .and_then(Value::as_str)
        .unwrap_or("Unknown")
        .to_owned();
    let duration_ms = value.get("duration").and_then(Value::as_u64).unwrap_or(0);
    let artwork = value
        .get("artwork_url")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let permalink = value
        .get("permalink_url")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    Ok(Track::new(
        TrackInfo {
            identifier: id.to_string(),
            is_stream: false,
            title,
            author,
            length: duration_ms,
            is_seekable: true,
            uri: permalink,
            artwork_url: artwork,
            source_name: "soundcloud".to_owned(),
            position: 0,
            isrc: None,
        },
        "soundcloud",
    ))
}

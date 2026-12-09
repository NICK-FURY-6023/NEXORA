//! YouTube source backed by YouTube's InnerTube API.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use reqwest::Client;
use serde_json::{json, Value};
use tokio::sync::RwLock;

use crate::{
    config::plugins::YoutubeOauthConfig,
    session::track::{Track, TrackInfo, TrackSource},
    source::{AudioSource, ResolvedTrack, SourceError},
};

const INNERTUBE_SEARCH: &str = "https://www.youtube.com/youtubei/v1/search";
const INNERTUBE_PLAYER: &str = "https://www.youtube.com/youtubei/v1/player";

/// YouTube source manager.
pub struct YoutubeSource {
    client: Client,
    oauth: YoutubeOauthConfig,
    api_key: RwLock<Option<String>>,
    access_token: RwLock<Option<String>>,
}

impl YoutubeSource {
    /// Create a YouTube source.
    ///
    /// # Errors
    ///
    /// Returns an error when the HTTP client cannot be created.
    pub fn new(oauth: YoutubeOauthConfig) -> Result<Arc<Self>, SourceError> {
        crate::util::crypto::install_tls_provider();
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .user_agent(concat!("lavalink-rs/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| SourceError::Request(error.to_string()))?;
        Ok(Arc::new(Self {
            client,
            oauth,
            api_key: RwLock::new(std::env::var("YOUTUBE_API_KEY").ok()),
            access_token: RwLock::new(None),
        }))
    }

    async fn api_key(&self) -> Result<String, SourceError> {
        if let Some(key) = self.api_key.read().await.clone() {
            return Ok(key);
        }
        let html = self
            .client
            .get("https://www.youtube.com/")
            .send()
            .await
            .map_err(|error| SourceError::Request(error.to_string()))?
            .text()
            .await
            .map_err(|error| SourceError::Request(error.to_string()))?;
        let key = extract_json_string(&html, "INNERTUBE_API_KEY").ok_or_else(|| {
            SourceError::InvalidResponse("could not discover YouTube InnerTube API key".to_owned())
        })?;
        *self.api_key.write().await = Some(key.clone());
        Ok(key)
    }

    async fn access_token(&self) -> Result<Option<String>, SourceError> {
        if self.oauth.refresh_token.is_empty() {
            return Ok(None);
        }
        if let Some(token) = self.access_token.read().await.clone() {
            return Ok(Some(token));
        }
        let response = self
            .client
            .post("https://oauth2.googleapis.com/token")
            .form(&[
                ("client_id", self.oauth.client_id.as_str()),
                ("client_secret", self.oauth.client_secret.as_str()),
                ("refresh_token", self.oauth.refresh_token.as_str()),
                ("grant_type", "refresh_token"),
            ])
            .send()
            .await
            .map_err(|error| SourceError::Request(error.to_string()))?;
        if !response.status().is_success() {
            return Err(SourceError::Request(format!(
                "YouTube OAuth refresh failed with HTTP {}",
                response.status().as_u16()
            )));
        }
        let body: Value = response
            .json()
            .await
            .map_err(|error| SourceError::InvalidResponse(error.to_string()))?;
        let token = body
            .get("access_token")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                SourceError::InvalidResponse("OAuth response has no access_token".to_owned())
            })?
            .to_owned();
        *self.access_token.write().await = Some(token.clone());
        Ok(Some(token))
    }

    async fn innertube_request(&self, endpoint: &str, body: Value) -> Result<Value, SourceError> {
        let key = self.api_key().await?;
        let mut request = self
            .client
            .post(format!("{endpoint}?key={key}"))
            .header("accept-language", "en-US,en;q=0.9")
            .json(&body);
        if let Some(token) = self.access_token().await? {
            request = request.bearer_auth(token);
        }
        let response = request
            .send()
            .await
            .map_err(|error| SourceError::Request(error.to_string()))?;
        if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(SourceError::Request(
                "YouTube rate limit exceeded".to_owned(),
            ));
        }
        if !response.status().is_success() {
            return Err(SourceError::Request(format!(
                "YouTube InnerTube returned HTTP {}",
                response.status().as_u16()
            )));
        }
        response
            .json()
            .await
            .map_err(|error| SourceError::InvalidResponse(error.to_string()))
    }

    async fn videos(&self, query: &str) -> Result<Vec<(String, String, String, u64)>, SourceError> {
        let body = json!({
            "query": query,
            "context": {
                "client": {
                    "clientName": "WEB",
                    "clientVersion": "2.20250101.00.00",
                    "hl": "en",
                    "gl": "US"
                }
            }
        });
        let response = self.innertube_request(INNERTUBE_SEARCH, body).await?;
        let mut videos = Vec::new();
        collect_video_renderers(&response, &mut videos);
        Ok(videos)
    }

    async fn resolve_video(&self, video_id: &str) -> Result<(Track, String), SourceError> {
        let body = json!({
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
            "context": {
                "client": {
                    "clientName": "ANDROID",
                    "clientVersion": "20.10.38",
                    "androidSdkVersion": 30,
                    "hl": "en",
                    "gl": "US"
                }
            }
        });
        let response = self.innertube_request(INNERTUBE_PLAYER, body).await?;
        let details = response.get("videoDetails").ok_or_else(|| {
            SourceError::InvalidResponse("player response has no videoDetails".to_owned())
        })?;
        let title = details
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("Unknown YouTube track")
            .to_owned();
        let author = details
            .get("author")
            .and_then(Value::as_str)
            .unwrap_or("Unknown")
            .to_owned();
        let length_ms = details
            .get("lengthSeconds")
            .and_then(Value::as_str)
            .and_then(|value| value.parse::<u64>().ok())
            .map_or(0, |seconds| seconds * 1_000);
        let thumbnail = details
            .get("thumbnail")
            .and_then(|thumbnails| thumbnails.get("thumbnails"))
            .and_then(Value::as_array)
            .and_then(|thumbnails| thumbnails.last())
            .and_then(|thumbnail| thumbnail.get("url"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let stream_url = select_audio_url(&response).ok_or_else(|| {
            SourceError::InvalidResponse("player response contains no direct audio URL".to_owned())
        })?;
        let track = Track::new(
            TrackInfo {
                identifier: video_id.to_owned(),
                is_stream: false,
                title,
                author,
                length: length_ms,
                is_seekable: true,
                uri: Some(format!("https://www.youtube.com/watch?v={video_id}")),
                artwork_url: thumbnail,
                source_name: "youtube".to_owned(),
                position: 0,
                isrc: None,
            },
            "youtube",
        );
        Ok((track, stream_url))
    }
}

#[async_trait]
impl AudioSource for YoutubeSource {
    fn name(&self) -> &str {
        "youtube"
    }

    async fn search(&self, query: &str) -> Result<Vec<Track>, SourceError> {
        let query = query
            .strip_prefix("ytsearch:")
            .or_else(|| query.strip_prefix("ytmsearch:"))
            .unwrap_or(query);
        let videos = self.videos(query).await?;
        let mut tracks = Vec::with_capacity(videos.len());
        for (video_id, title, author, length_ms) in videos {
            tracks.push(Track::new(
                TrackInfo {
                    identifier: video_id,
                    is_stream: false,
                    title,
                    author,
                    length: length_ms,
                    is_seekable: true,
                    uri: None,
                    artwork_url: None,
                    source_name: "youtube".to_owned(),
                    position: 0,
                    isrc: None,
                },
                "youtube",
            ));
        }
        Ok(tracks)
    }

    async fn resolve(&self, identifier: &str) -> Result<ResolvedTrack, SourceError> {
        let video_id = extract_video_id(identifier)
            .ok_or_else(|| SourceError::Unsupported(identifier.to_owned()))?;
        let (track, stream_url) = self.resolve_video(&video_id).await?;
        Ok(ResolvedTrack {
            track,
            source: TrackSource::Stream {
                url: stream_url,
                seek_url: None,
            },
        })
    }
}

fn extract_video_id(identifier: &str) -> Option<String> {
    if let Ok(url) = url::Url::parse(identifier) {
        if url
            .host_str()
            .is_some_and(|host| host.ends_with("youtu.be"))
        {
            return url
                .path_segments()
                .and_then(|mut s| s.next())
                .map(str::to_owned);
        }
        if url
            .host_str()
            .is_some_and(|host| host.ends_with("youtube.com"))
        {
            if let Some(video_id) = url
                .query_pairs()
                .find(|(key, _)| key == "v")
                .map(|(_, value)| value.into_owned())
            {
                return Some(video_id);
            }
            if let Some(video_id) = url.path_segments().and_then(|segments| {
                segments
                    .collect::<Vec<_>>()
                    .windows(2)
                    .find(|window| window[0] == "embed" || window[0] == "shorts")
                    .map(|window| window[1].to_owned())
            }) {
                return Some(video_id);
            }
        }
    }
    if identifier.len() == 11
        && identifier
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
    {
        return Some(identifier.to_owned());
    }
    None
}

fn select_audio_url(player: &Value) -> Option<String> {
    let streaming_data = player.get("streamingData")?;
    let mut formats = Vec::new();
    if let Some(adaptive) = streaming_data
        .get("adaptiveFormats")
        .and_then(Value::as_array)
    {
        formats.extend(adaptive.iter());
    }
    if let Some(regular) = streaming_data.get("formats").and_then(Value::as_array) {
        formats.extend(regular.iter());
    }
    formats
        .iter()
        .filter(|format| {
            format
                .get("mimeType")
                .and_then(Value::as_str)
                .is_some_and(|mime| mime.starts_with("audio/"))
        })
        .find_map(|format| {
            format
                .get("url")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
        })
}

fn collect_video_renderers(value: &Value, output: &mut Vec<(String, String, String, u64)>) {
    match value {
        Value::Object(map) => {
            if let Some(renderer) = map.get("videoRenderer") {
                let video_id = renderer
                    .get("videoId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let title = renderer
                    .get("title")
                    .and_then(|title| title.get("runs"))
                    .and_then(Value::as_array)
                    .map(|runs| {
                        runs.iter()
                            .filter_map(|run| run.get("text").and_then(Value::as_str))
                            .collect::<String>()
                    })
                    .unwrap_or_else(|| "Unknown YouTube track".to_owned());
                let author = renderer
                    .get("ownerText")
                    .and_then(|owner| owner.get("runs"))
                    .and_then(Value::as_array)
                    .map(|runs| {
                        runs.iter()
                            .filter_map(|run| run.get("text").and_then(Value::as_str))
                            .collect::<String>()
                    })
                    .unwrap_or_else(|| "Unknown".to_owned());
                let length = renderer
                    .get("lengthText")
                    .and_then(|length| length.get("simpleText"))
                    .and_then(Value::as_str)
                    .and_then(parse_duration_text)
                    .unwrap_or(0);
                if !video_id.is_empty() {
                    output.push((video_id, title, author, length));
                }
            }
            for child in map.values() {
                collect_video_renderers(child, output);
            }
        }
        Value::Array(array) => {
            for child in array {
                collect_video_renderers(child, output);
            }
        }
        _ => {}
    }
}

fn parse_duration_text(value: &str) -> Option<u64> {
    let mut parts = value.split(':');
    let seconds = parts.next()?.parse::<u64>().ok()?;
    let minutes = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let hours = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some(((hours * 60 + minutes) * 60 + seconds) * 1_000)
}

fn extract_json_string(haystack: &str, key: &str) -> Option<String> {
    let prefix = format!("\"{key}\":\"");
    let start = haystack.find(&prefix)? + prefix.len();
    let rest = &haystack[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_video_ids() {
        assert_eq!(
            extract_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            Some("dQw4w9WgXcQ".to_owned())
        );
        assert_eq!(
            extract_video_id("https://youtu.be/dQw4w9WgXcQ"),
            Some("dQw4w9WgXcQ".to_owned())
        );
    }
}

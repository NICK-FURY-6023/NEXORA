//! Twitch VOD source interface.

use async_trait::async_trait;
use serde_json::{json, Value};

use crate::{
    session::track::{Track, TrackInfo, TrackSource},
    source::{AudioSource, ResolvedTrack, SourceError},
};

/// Twitch VOD source manager.
pub struct TwitchVodSource {
    client: reqwest::Client,
    client_id: String,
}

impl TwitchVodSource {
    /// Create a Twitch VOD source.
    ///
    /// # Errors
    ///
    /// Returns an error when the HTTP client cannot be created.
    pub fn new() -> Result<Self, SourceError> {
        crate::util::crypto::install_tls_provider();
        Ok(Self {
            client: reqwest::Client::builder()
                .user_agent(concat!("lavalink-rs/", env!("CARGO_PKG_VERSION")))
                .build()
                .map_err(|error| SourceError::Request(error.to_string()))?,
            client_id: std::env::var("TWITCH_CLIENT_ID")
                .unwrap_or_else(|_| "kimne78kx3ncx6brgo4mv6wki5h1ko".to_owned()),
        })
    }

    async fn resolve_vod(&self, video_id: &str) -> Result<(Track, String), SourceError> {
        let response = self
            .client
            .post("https://gql.twitch.tv/gql")
            .header("Client-ID", &self.client_id)
            .json(&json!({
                "query": r#"
                    query VideoPlaybackAccessToken($id: ID!) {
                        video(id: $id) {
                            id
                            title
                            lengthSeconds
                            owner { displayName profileImageURL }
                            playbackAccessToken(params: { platform: "web", playerBackend: "mediaplayer", playerType: "site" }) {
                                value signature
                            }
                        }
                    }
                "#,
                "variables": { "id": video_id }
            }))
            .send()
            .await
            .map_err(|error| SourceError::Request(error.to_string()))?;
        let body: Value = response
            .json()
            .await
            .map_err(|error| SourceError::InvalidResponse(error.to_string()))?;
        let video = body
            .get("data")
            .and_then(|data| data.get("video"))
            .ok_or_else(|| SourceError::InvalidResponse("Twitch VOD is missing".to_owned()))?;
        if video.is_null() {
            return Err(SourceError::NotFound);
        }
        let token = video.get("playbackAccessToken").ok_or_else(|| {
            SourceError::InvalidResponse("VOD playback token is missing".to_owned())
        })?;
        let value = token
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let signature = token
            .get("signature")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let title = video
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("Twitch VOD")
            .to_owned();
        let owner = video.get("owner").cloned().unwrap_or(Value::Null);
        let author = owner
            .get("displayName")
            .and_then(Value::as_str)
            .unwrap_or("Unknown")
            .to_owned();
        let length = video
            .get("lengthSeconds")
            .and_then(Value::as_u64)
            .map_or(0, |seconds| seconds * 1_000);
        let thumbnail = owner
            .get("profileImageURL")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let stream_url = format!(
            "https://usher.ttvnw.net/vod/{video_id}.m3u8?allow_source=true&allow_audio_only=true&fast_bread=true&p=&sig={signature}&token={value}&type=any"
        );
        let track = Track::new(
            TrackInfo {
                identifier: video_id.to_owned(),
                is_stream: false,
                title,
                author,
                length,
                is_seekable: true,
                uri: Some(format!("https://www.twitch.tv/videos/{video_id}")),
                artwork_url: thumbnail,
                source_name: "twitch-vod".to_owned(),
                position: 0,
                isrc: None,
            },
            "twitch-vod",
        );
        Ok((track, stream_url))
    }
}

#[async_trait]
impl AudioSource for TwitchVodSource {
    fn name(&self) -> &str {
        "twitch-vod"
    }

    async fn search(&self, _query: &str) -> Result<Vec<Track>, SourceError> {
        Ok(Vec::new())
    }

    async fn resolve(&self, identifier: &str) -> Result<ResolvedTrack, SourceError> {
        let video_id = identifier
            .rsplit('/')
            .next()
            .filter(|value| {
                value
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric())
            })
            .ok_or_else(|| SourceError::Unsupported(identifier.to_owned()))?;
        let (track, stream_url) = self.resolve_vod(video_id).await?;
        Ok(ResolvedTrack {
            track,
            source: TrackSource::Stream {
                url: stream_url,
                seek_url: None,
            },
        })
    }
}

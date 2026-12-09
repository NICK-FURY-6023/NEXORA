//! Twitch source using the public GraphQL API and HLS playback.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use serde_json::{json, Value};

use crate::{
    session::track::{Track, TrackInfo, TrackSource},
    source::{AudioSource, ResolvedTrack, SourceError},
};

const TWITCH_GRAPHQL: &str = "https://gql.twitch.tv/gql";
const DEFAULT_CLIENT_ID: &str = "kimne78kx3ncx6brgo4mv6wki5h1ko";

/// Twitch source manager.
pub struct TwitchSource {
    client: Client,
    client_id: String,
}

impl TwitchSource {
    /// Create a Twitch source.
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
            client_id: std::env::var("TWITCH_CLIENT_ID")
                .unwrap_or_else(|_| DEFAULT_CLIENT_ID.to_owned()),
        })
    }

    async fn graphql(&self, query: Value) -> Result<Value, SourceError> {
        let response = self
            .client
            .post(TWITCH_GRAPHQL)
            .header("Client-ID", &self.client_id)
            .json(&query)
            .send()
            .await
            .map_err(|error| SourceError::Request(error.to_string()))?;
        if !response.status().is_success() {
            return Err(SourceError::Request(format!(
                "Twitch GraphQL returned HTTP {}",
                response.status().as_u16()
            )));
        }
        response
            .json()
            .await
            .map_err(|error| SourceError::InvalidResponse(error.to_string()))
    }

    async fn resolve_channel(&self, channel: &str) -> Result<(Track, String), SourceError> {
        let response = self
            .graphql(json!({
                "query": r#"
                    query StreamPlaybackAccessToken($login: String!) {
                        user(login: $login) {
                            id
                            login
                            displayName
                            profileImageURL
                            stream {
                                title
                                viewersCount
                            }
                            streamPlaybackAccessToken(
                                channelName: $login
                                params: { platform: "web", playerBackend: "mediaplayer", playerType: "site" }
                            ) { value signature }
                        }
                    }
                "#,
                "variables": { "login": channel }
            }))
            .await?;
        let user = response
            .get("data")
            .and_then(|data| data.get("user"))
            .ok_or_else(|| SourceError::InvalidResponse("Twitch user is missing".to_owned()))?;
        if user.is_null() {
            return Err(SourceError::NotFound);
        }
        let stream = user
            .get("stream")
            .ok_or_else(|| SourceError::InvalidResponse("Twitch stream is missing".to_owned()))?;
        if stream.is_null() {
            return Err(SourceError::NotFound);
        }
        let title = stream
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("Twitch live stream")
            .to_owned();
        let author = user
            .get("displayName")
            .and_then(Value::as_str)
            .unwrap_or(channel)
            .to_owned();
        let thumbnail = user
            .get("profileImageURL")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let token = user.get("streamPlaybackAccessToken").ok_or_else(|| {
            SourceError::InvalidResponse("Twitch playback token is missing".to_owned())
        })?;
        let value = token.get("value").and_then(Value::as_str).ok_or_else(|| {
            SourceError::InvalidResponse("Twitch playback token value is missing".to_owned())
        })?;
        let signature = token
            .get("signature")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                SourceError::InvalidResponse(
                    "Twitch playback token signature is missing".to_owned(),
                )
            })?;
        let stream_url = format!(
            "https://usher.ttvnw.net/api/channel/hls/{channel}.m3u8?allow_source=true&allow_audio_only=true&fast_bread=true&p=&sig={signature}&token={value}&type=any"
        );
        let track = Track::new(
            TrackInfo {
                identifier: channel.to_owned(),
                is_stream: true,
                title,
                author,
                length: 0,
                is_seekable: false,
                uri: Some(format!("https://www.twitch.tv/{channel}")),
                artwork_url: thumbnail,
                source_name: "twitch".to_owned(),
                position: 0,
                isrc: None,
            },
            "twitch",
        );
        Ok((track, stream_url))
    }
}

#[async_trait]
impl AudioSource for TwitchSource {
    fn name(&self) -> &str {
        "twitch"
    }

    async fn search(&self, _query: &str) -> Result<Vec<Track>, SourceError> {
        Ok(Vec::new())
    }

    async fn resolve(&self, identifier: &str) -> Result<ResolvedTrack, SourceError> {
        let channel = identifier
            .strip_prefix("twitch:")
            .unwrap_or(identifier)
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or(identifier)
            .to_ascii_lowercase();
        let (track, stream_url) = self.resolve_channel(&channel).await?;
        Ok(ResolvedTrack {
            track,
            source: TrackSource::Stream {
                url: stream_url,
                seek_url: None,
            },
        })
    }
}

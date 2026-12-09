//! Decode, filter, and encode pipeline stages.

use std::path::Path;

use reqwest::{redirect::Policy, Client, StatusCode};
use url::Url;

use crate::{
    audio::{
        decoder::{AudioDecoder, SymphoniaDecoder},
        encoder::OpusEncoder,
        filters::FilterChain,
        AudioError, AudioFrame,
    },
    session::{filters::Filters, track::TrackSource},
    source::http::validate_public_url,
};

/// Maximum source download size in bytes.
pub const DEFAULT_MAX_SOURCE_BYTES: usize = 128 * 1024 * 1024;

/// Source decoding stage.
#[derive(Debug, Clone)]
pub struct DecodeStage {
    max_bytes: usize,
    client: Client,
}

impl DecodeStage {
    /// Create a decode stage.
    ///
    /// # Errors
    ///
    /// Returns an error when the HTTP client cannot be created.
    pub fn new(max_bytes: usize) -> Result<Self, AudioError> {
        crate::util::crypto::install_tls_provider();
        let client = Client::builder()
            .redirect(Policy::none())
            .connect_timeout(std::time::Duration::from_secs(10))
            .timeout(std::time::Duration::from_secs(60))
            .user_agent(concat!("lavalink-rs/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| AudioError::Source(error.to_string()))?;
        Ok(Self {
            max_bytes: max_bytes.max(1),
            client,
        })
    }

    /// Decode a resolved source into PCM frames.
    ///
    /// # Errors
    ///
    /// Returns an error when the source cannot be read or decoded.
    pub async fn decode(&self, source: &TrackSource) -> Result<Vec<AudioFrame>, AudioError> {
        let (bytes, extension) = match source {
            TrackSource::Local(path) => {
                let bytes = read_limited(path, self.max_bytes).await?;
                let extension = path
                    .extension()
                    .and_then(|value| value.to_str())
                    .map(str::to_owned);
                (bytes, extension)
            }
            TrackSource::Http(url) | TrackSource::Stream { url, .. } => {
                let (bytes, final_url) = self.download(url).await?;
                let extension = final_url
                    .path_segments()
                    .and_then(|mut segments| segments.rfind(|segment| !segment.is_empty()))
                    .and_then(|name| {
                        name.rsplit_once('.')
                            .map(|(_, extension)| extension.to_owned())
                    });
                (bytes, extension)
            }
        };
        let mut decoder = SymphoniaDecoder::new(&bytes, extension.as_deref())?;
        let mut frames = Vec::new();
        while let Some(frame) = decoder.decode()? {
            frames.push(frame);
        }
        Ok(frames)
    }

    async fn download(&self, value: &str) -> Result<(Vec<u8>, Url), AudioError> {
        let mut url = Url::parse(value)
            .map_err(|error| AudioError::Source(format!("invalid media URL: {error}")))?;
        for _ in 0..=5 {
            validate_public_url(&url)
                .await
                .map_err(|error| AudioError::Source(error.to_string()))?;
            let response = self
                .client
                .get(url.clone())
                .send()
                .await
                .map_err(|error| AudioError::Source(error.to_string()))?;
            if response.status().is_redirection() {
                let location = response
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|value| value.to_str().ok())
                    .ok_or_else(|| AudioError::Source("redirect has no Location".to_owned()))?;
                url = url
                    .join(location)
                    .map_err(|error| AudioError::Source(error.to_string()))?;
                continue;
            }
            if response.status() != StatusCode::OK {
                return Err(AudioError::Source(format!(
                    "media server returned HTTP {}",
                    response.status().as_u16()
                )));
            }
            if let Some(length) = response.content_length() {
                if length > self.max_bytes as u64 {
                    return Err(AudioError::Source(format!(
                        "media exceeds configured limit of {} bytes",
                        self.max_bytes
                    )));
                }
            }
            let bytes = response
                .bytes()
                .await
                .map_err(|error| AudioError::Source(error.to_string()))?;
            if bytes.len() > self.max_bytes {
                return Err(AudioError::Source(format!(
                    "media exceeds configured limit of {} bytes",
                    self.max_bytes
                )));
            }
            return Ok((bytes.to_vec(), url));
        }
        Err(AudioError::Source("too many media redirects".to_owned()))
    }
}

/// Stateful PCM filtering stage.
#[derive(Debug)]
pub struct FilterStage {
    chain: FilterChain,
}

impl FilterStage {
    /// Create a filter stage.
    #[must_use]
    pub fn new(filters: Filters, sample_rate: u32) -> Self {
        Self {
            chain: FilterChain::new(filters, sample_rate),
        }
    }

    /// Process one PCM frame.
    ///
    /// # Errors
    ///
    /// Returns an error when a filter rejects the frame.
    pub fn process(&mut self, frame: &AudioFrame) -> Result<AudioFrame, AudioError> {
        self.chain.process(frame)
    }
}

/// Opus encoding stage.
#[derive(Debug)]
pub struct EncodeStage {
    encoder: OpusEncoder,
}

impl EncodeStage {
    /// Create an encode stage.
    ///
    /// # Errors
    ///
    /// Returns an error when the Opus encoder cannot be initialized.
    pub fn new(bitrate_kbps: u16) -> Result<Self, AudioError> {
        Ok(Self {
            encoder: OpusEncoder::new(bitrate_kbps, 2)?,
        })
    }

    /// Encode one PCM frame.
    ///
    /// # Errors
    ///
    /// Returns an error when Opus encoding fails.
    pub fn process(&mut self, frame: &AudioFrame) -> Result<Vec<Vec<u8>>, AudioError> {
        self.encoder.encode(frame)
    }

    /// Flush pending encoded audio.
    ///
    /// # Errors
    ///
    /// Returns an error when Opus encoding fails.
    pub fn finish(&mut self) -> Result<Option<Vec<u8>>, AudioError> {
        self.encoder.finish()
    }
}

async fn read_limited(path: &Path, max_bytes: usize) -> Result<Vec<u8>, AudioError> {
    let metadata = tokio::fs::metadata(path)
        .await
        .map_err(|error| AudioError::Source(error.to_string()))?;
    if metadata.len() > max_bytes as u64 {
        return Err(AudioError::Source(format!(
            "media exceeds configured limit of {max_bytes} bytes"
        )));
    }
    let bytes = tokio::fs::read(path)
        .await
        .map_err(|error| AudioError::Source(error.to_string()))?;
    if bytes.len() > max_bytes {
        return Err(AudioError::Source(format!(
            "media exceeds configured limit of {max_bytes} bytes"
        )));
    }
    Ok(bytes)
}

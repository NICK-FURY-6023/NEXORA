//! Direct HTTP(S) stream source with SSRF protection.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    time::Duration,
};

use async_trait::async_trait;
use reqwest::{
    header::{ACCEPT, CONTENT_LENGTH, CONTENT_TYPE, RANGE},
    redirect::Policy,
    Client, StatusCode, Url,
};

use crate::{
    session::track::{Track, TrackInfo, TrackSource},
    source::{AudioSource, ResolvedTrack, SourceError},
};

/// Maximum number of redirects followed by the HTTP source.
pub const MAX_REDIRECTS: usize = 5;

/// Direct HTTP audio source.
#[derive(Debug)]
pub struct HttpSource {
    client: Client,
}

impl HttpSource {
    /// Create a source with a hardened HTTP client.
    ///
    /// # Errors
    ///
    /// Returns an error when the HTTP client cannot be created.
    pub fn new() -> Result<Self, SourceError> {
        let client = Client::builder()
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .user_agent(concat!("lavalink-rs/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| SourceError::Request(error.to_string()))?;
        Ok(Self { client })
    }

    async fn probe(&self, url: &Url) -> Result<(Url, reqwest::Response), SourceError> {
        let mut current = url.clone();
        for _ in 0..=MAX_REDIRECTS {
            validate_public_url(&current).await?;
            let response = self
                .client
                .get(current.clone())
                .header(RANGE, "bytes=0-0")
                .header(ACCEPT, "audio/*,application/octet-stream;q=0.9,*/*;q=0.1")
                .send()
                .await
                .map_err(|error| SourceError::Request(error.to_string()))?;
            if response.status().is_redirection() {
                let location = response
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|value| value.to_str().ok())
                    .ok_or_else(|| {
                        SourceError::InvalidResponse("redirect has no Location".to_owned())
                    })?;
                current = current
                    .join(location)
                    .map_err(|error| SourceError::InvalidResponse(error.to_string()))?;
                continue;
            }
            if !response.status().is_success() && response.status() != StatusCode::PARTIAL_CONTENT {
                return Err(SourceError::Request(format!(
                    "HTTP status {}",
                    response.status().as_u16()
                )));
            }
            return Ok((current, response));
        }
        Err(SourceError::Request("too many redirects".to_owned()))
    }
}

#[async_trait]
impl AudioSource for HttpSource {
    fn name(&self) -> &str {
        "http"
    }

    async fn search(&self, query: &str) -> Result<Vec<Track>, SourceError> {
        let _url = Url::parse(query).map_err(|_| SourceError::Unsupported(query.to_owned()))?;
        let resolved = self.resolve(query).await?;
        Ok(vec![resolved.track])
    }

    async fn resolve(&self, identifier: &str) -> Result<ResolvedTrack, SourceError> {
        let url =
            Url::parse(identifier).map_err(|_| SourceError::Unsupported(identifier.to_owned()))?;
        let (final_url, response) = self.probe(&url).await?;
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("application/octet-stream")
            .to_owned();
        let content_length = response
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok());
        let title = final_url
            .path_segments()
            .and_then(|mut segments| segments.rfind(|segment| !segment.is_empty()))
            .unwrap_or("HTTP stream")
            .to_owned();
        let track = Track::new(
            TrackInfo {
                identifier: final_url.to_string(),
                is_stream: content_length.is_none(),
                title,
                author: final_url.host_str().unwrap_or("HTTP").to_owned(),
                length: content_length.unwrap_or(0),
                is_seekable: content_type.contains("audio") || content_length.is_some(),
                uri: Some(final_url.to_string()),
                art_url: None,
                source_name: "http".to_owned(),
                user_data: Some(serde_json::json!({
                    "contentType": content_type,
                })),
            },
            "http",
        );
        Ok(ResolvedTrack {
            track,
            source: TrackSource::Http(final_url.to_string()),
        })
    }
}

/// Validate that a URL uses HTTP(S), has no userinfo, and resolves only to
/// public IP addresses.
///
/// # Errors
///
/// Returns an error for unsupported schemes, malformed hosts, or private,
/// loopback, link-local, multicast, and unspecified addresses.
pub async fn validate_public_url(url: &Url) -> Result<(), SourceError> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(SourceError::Denied(format!(
            "unsupported URL scheme: {}",
            url.scheme()
        )));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(SourceError::Denied(
            "URL credentials are not allowed".to_owned(),
        ));
    }
    let host = url
        .host_str()
        .ok_or_else(|| SourceError::Denied("URL has no host".to_owned()))?;
    let addresses = tokio::net::lookup_host((host, url.port_or_known_default().unwrap_or(80)))
        .await
        .map_err(|error| SourceError::Request(format!("DNS lookup failed: {error}")))?
        .collect::<Vec<_>>();
    if addresses.is_empty() {
        return Err(SourceError::Denied(
            "host resolved to no addresses".to_owned(),
        ));
    }
    for address in addresses {
        if !is_public_ip(address.ip()) {
            return Err(SourceError::Denied(format!(
                "host resolves to non-public address {}",
                address.ip()
            )));
        }
    }
    Ok(())
}

/// Whether an IP address is globally routable.
#[must_use]
pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_ipv4(ip),
        IpAddr::V6(ip) => is_public_ipv6(ip),
    }
}

fn is_public_ipv4(ip: Ipv4Addr) -> bool {
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
        || ip.octets()[0] == 0
        || ip.octets()[0] >= 224
        || (ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1])))
}

fn is_public_ipv6(ip: Ipv6Addr) -> bool {
    let segments = ip.segments();
    !(ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || segments[0] & 0xfe00 == 0xfc00
        || segments[0] & 0xffc0 == 0xfe80
        || (segments[0] & 0xff0f) == 0xff02
        || ip
            .to_ipv4_mapped()
            .is_some_and(|mapped| !is_public_ipv4(mapped)))
}

/// Convert an I/O error into a source error.
pub fn io_error(error: io::Error) -> SourceError {
    SourceError::Local(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_addresses_are_rejected() {
        assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::LOCALHOST)));
        assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1))));
        assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(169, 254, 0, 1))));
        assert!(is_public_ip(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1))));
    }
}

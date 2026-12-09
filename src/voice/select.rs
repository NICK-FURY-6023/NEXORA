//! Voice endpoint and protocol selection.

use std::net::{IpAddr, SocketAddr, ToSocketAddrs};

use thiserror::Error;

/// Failure while selecting a Discord voice endpoint.
#[derive(Debug, Error)]
pub enum VoiceSelectionError {
    /// The endpoint string is malformed.
    #[error("invalid voice endpoint: {0}")]
    InvalidEndpoint(String),
    /// The endpoint did not resolve.
    #[error("voice endpoint resolution failed: {0}")]
    Resolution(String),
    /// The gateway did not offer the requested Opus mode.
    #[error("voice gateway does not support Opus mode")]
    UnsupportedMode,
}

/// Parsed Discord voice endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceEndpoint {
    /// Original DNS hostname or IP literal.
    pub host: String,
    /// Resolved voice server address.
    pub address: SocketAddr,
    /// Whether TLS should be used for the gateway connection.
    pub tls: bool,
}

impl VoiceEndpoint {
    /// Parse and resolve a `host:port` voice endpoint.
    ///
    /// # Errors
    ///
    /// Returns an error when the endpoint is malformed or cannot resolve.
    pub fn parse(value: &str) -> Result<Self, VoiceSelectionError> {
        let tls = value.starts_with("wss://");
        let raw = value
            .strip_prefix("wss://")
            .or_else(|| value.strip_prefix("ws://"))
            .unwrap_or(value);
        let (host, port) = raw.rsplit_once(':').map_or((raw, 443), |(host, port)| {
            port.parse::<u16>().map_or((raw, 443), |port| (host, port))
        });
        if host.is_empty() {
            return Err(VoiceSelectionError::InvalidEndpoint(value.to_owned()));
        }
        let mut addresses = (host, port)
            .to_socket_addrs()
            .map_err(|error| VoiceSelectionError::Resolution(error.to_string()))?;
        let address = addresses
            .next()
            .ok_or_else(|| VoiceSelectionError::Resolution("no addresses returned".to_owned()))?;
        Ok(Self {
            host: host.to_owned(),
            address,
            tls,
        })
    }
}

/// Select the Opus UDP mode from gateway capabilities.
///
/// # Errors
///
/// Returns an error when Opus is not offered.
pub fn select_opus_mode(modes: &[String]) -> Result<(), VoiceSelectionError> {
    if modes.iter().any(|mode| mode == "opus") {
        Ok(())
    } else {
        Err(VoiceSelectionError::UnsupportedMode)
    }
}

/// Whether an address is suitable for a local UDP socket.
#[must_use]
pub fn is_usable_udp_address(address: &IpAddr) -> bool {
    !address.is_unspecified() && !address.is_multicast()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_missing_voice_ports_to_https() {
        let endpoint = VoiceEndpoint::parse("127.0.0.1").expect("endpoint should parse");
        assert_eq!(endpoint.host, "127.0.0.1");
        assert_eq!(endpoint.address.port(), 443);
    }
}

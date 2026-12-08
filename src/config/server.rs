//! HTTP server configuration.

use std::net::{IpAddr, SocketAddr};

use anyhow::{bail, Context};
use serde::Deserialize;

/// CORS configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct CorsConfig {
    /// Allowed browser origins.
    pub allowed_origins: Vec<String>,
}

impl Default for CorsConfig {
    fn default() -> Self {
        Self {
            allowed_origins: vec!["*".to_owned()],
        }
    }
}

/// Token-bucket rate-limit configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct RateLimitConfig {
    /// Sustained requests per minute.
    pub requests_per_minute: u64,
    /// Maximum burst size.
    pub burst: u32,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            requests_per_minute: 120,
            burst: 30,
        }
    }
}

/// HTTP/WebSocket server configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ServerConfig {
    /// Bind interface.
    pub host: String,
    /// Bind port.
    pub port: u16,
    /// Public server address.
    pub address: String,
    /// Optional Lavalink password.
    pub password: Option<String>,
    /// CORS configuration.
    pub cors: CorsConfig,
    /// Per-IP request limits.
    pub rate_limit: RateLimitConfig,
    /// Maximum players associated with one source IP.
    pub max_players_per_ip: usize,
    /// IP allowlist. Empty means all clients are allowed.
    pub whitelist: Vec<String>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_owned(),
            port: 2_333,
            address: "0.0.0.0".to_owned(),
            password: None,
            cors: CorsConfig::default(),
            rate_limit: RateLimitConfig::default(),
            max_players_per_ip: 100,
            whitelist: vec!["127.0.0.1".to_owned(), "::1".to_owned()],
        }
    }
}

impl ServerConfig {
    /// Resolve the configured listen socket.
    ///
    /// # Errors
    ///
    /// Returns an error when the host or port are invalid.
    pub fn socket_address(&self) -> anyhow::Result<SocketAddr> {
        let ip: IpAddr = self
            .host
            .parse()
            .with_context(|| format!("invalid server.host: {}", self.host))?;
        Ok(SocketAddr::new(ip, self.port))
    }

    /// Whether the password check should be enforced.
    #[must_use]
    pub fn requires_authentication(&self) -> bool {
        self.password
            .as_ref()
            .is_some_and(|value| !value.is_empty())
    }

    /// Validate the address format without resolving DNS.
    ///
    /// # Errors
    ///
    /// Returns an error when the configured public address is malformed.
    pub fn validate_address(&self) -> anyhow::Result<()> {
        if self.address.parse::<IpAddr>().is_err()
            && !self.address.contains(':')
            && !self.address.contains('.')
        {
            bail!("server.address must be an IP address or host name");
        }
        Ok(())
    }
}

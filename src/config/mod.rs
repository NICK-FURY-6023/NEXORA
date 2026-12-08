//! Layered YAML configuration.

pub mod logging;
pub mod lavalink;
pub mod metrics;
pub mod plugins;
pub mod server;

use std::{
    net::IpAddr,
    path::{Path, PathBuf},
};

use anyhow::{bail, Context};
use serde::Deserialize;

use self::{
    logging::LoggingConfig, lavalink::LavalinkConfig, metrics::MetricsConfig,
    plugins::PluginsConfig, server::ServerConfig,
};

/// Audio decoding and resampling configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct AudioConfig {
    /// Decoder resource limits.
    pub decode: DecodeConfig,
    /// Resampler configuration.
    pub resampling: ResamplingConfig,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            decode: DecodeConfig::default(),
            resampling: ResamplingConfig::default(),
        }
    }
}

/// Decoder limits.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct DecodeConfig {
    /// Maximum decoded duration.
    pub max_duration_seconds: u64,
    /// Maximum downloaded source size in MiB.
    pub max_file_size_mib: u64,
}

impl Default for DecodeConfig {
    fn default() -> Self {
        Self {
            max_duration_seconds: 7_200,
            max_file_size_mib: 128,
        }
    }
}

/// Resampler configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ResamplingConfig {
    /// `linear`, `sinc`, or `cubic`.
    pub interpolation: String,
    /// Sinc window quality.
    pub quality: u8,
}

impl Default for ResamplingConfig {
    fn default() -> Self {
        Self {
            interpolation: "sinc".to_owned(),
            quality: 16,
        }
    }
}

/// Optional Redis-backed cluster configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ClusterConfig {
    /// Whether clustering is enabled.
    pub enabled: bool,
    /// Redis connection URL.
    pub redis_url: String,
    /// Stable node identifier.
    pub node_id: String,
}

impl Default for ClusterConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            redis_url: String::new(),
            node_id: String::new(),
        }
    }
}

/// Complete node configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Config {
    /// HTTP/WebSocket server configuration.
    pub server: ServerConfig,
    /// Lavalink-compatible node configuration.
    pub lavalink: LavalinkConfig,
    /// Plugin configuration.
    pub plugins: PluginsConfig,
    /// Logging configuration.
    pub logging: LoggingConfig,
    /// Metrics configuration.
    pub metrics: MetricsConfig,
    /// Audio configuration.
    pub audio: AudioConfig,
    /// Cluster configuration.
    pub cluster: ClusterConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: ServerConfig::default(),
            lavalink: LavalinkConfig::default(),
            plugins: PluginsConfig::default(),
            logging: LoggingConfig::default(),
            metrics: MetricsConfig::default(),
            audio: AudioConfig::default(),
            cluster: ClusterConfig::default(),
        }
    }
}

impl Config {
    /// Load a YAML configuration and apply environment overrides.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be read, parsed, or validated.
    pub fn load(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let path = path.as_ref();
        let contents = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read configuration {}", path.display()))?;
        let mut config: Self = serde_yaml::from_str(&contents)
            .with_context(|| format!("failed to parse configuration {}", path.display()))?;
        config.apply_environment();
        config.validate()?;
        Ok(config)
    }

    /// Apply environment variable overrides.
    pub fn apply_environment(&mut self) {
        if let Ok(value) = std::env::var("LAVALINK_SERVER_HOST") {
            self.server.host = value;
        }
        if let Ok(value) = std::env::var("LAVALINK_SERVER_PORT") {
            if let Ok(port) = value.parse() {
                self.server.port = port;
            }
        }
        if let Ok(value) = std::env::var("LAVALINK_SERVER_ADDRESS") {
            self.server.address = value;
        }
        if let Ok(value) = std::env::var("LAVALINK_SERVER_PASSWORD") {
            self.server.password = (!value.is_empty()).then_some(value);
        }
        if let Ok(value) = std::env::var("LAVALINK_LOG_LEVEL") {
            self.logging.level = value;
        }
        if let Ok(value) = std::env::var("LAVALINK_SESSION_TIMEOUT_MS") {
            if let Ok(timeout) = value.parse() {
                self.lavalink.server.player_timeout_ms = timeout;
            }
        }
        if let Ok(value) = std::env::var("LAVALINK_DEFAULT_VOLUME") {
            if let Ok(volume) = value.parse() {
                self.lavalink.server.default_volume = volume;
            }
        }
        if let Ok(value) = std::env::var("LAVALINK_OPUS_BITRATE") {
            if let Ok(bitrate) = value.parse() {
                self.lavalink.server.opus_bitrate = bitrate;
            }
        }
    }

    /// Validate all configuration values.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid ports, addresses, volumes, or limits.
    pub fn validate(&self) -> anyhow::Result<()> {
        if self.server.port == 0 {
            bail!("server.port must be between 1 and 65535");
        }
        self.server.socket_address()?;
        if !(0..=1_000).contains(&self.lavalink.server.default_volume) {
            bail!("lavalink.server.default-volume must be between 0 and 1000");
        }
        if !(64..=512).contains(&self.lavalink.server.opus_bitrate) {
            bail!("lavalink.server.opus-bitrate must be between 64 and 512");
        }
        if self.lavalink.server.frame_buffer_duration_ms == 0 {
            bail!("lavalink.server.frame-buffer-duration-ms must be greater than zero");
        }
        for ip in &self.server.whitelist {
            ip.parse::<IpAddr>()
                .with_context(|| format!("invalid whitelist IP address: {ip}"))?;
        }
        Ok(())
    }

    /// Directory containing external plugins.
    #[must_use]
    pub fn plugin_directory(&self) -> PathBuf {
        PathBuf::from(&self.lavalink.server.plugins.directory)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        let config = Config::default();
        config.validate().expect("default config should be valid");
    }

    #[test]
    fn rejects_invalid_volume() {
        let mut config = Config::default();
        config.lavalink.server.default_volume = 1_001;
        assert!(config.validate().is_err());
    }
}


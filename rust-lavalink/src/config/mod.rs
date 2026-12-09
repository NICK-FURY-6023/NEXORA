//! Configuration module - Lavalink v4 compatible YAML configuration.

pub mod lavalink;
pub mod logging;
pub mod metrics;
pub mod plugins;
pub mod server;
pub mod session;
pub mod player;

use crate::error::{LavalinkError, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Root configuration structure matching Lavalink v4 application.yml format.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Server configuration (host, port, password, address, etc.)
    pub server: server::ServerConfig,

    /// Lavalink server-specific configuration (sources, etc.)
    pub lavalink: lavalink::LavalinkConfig,

    /// Plugin configuration
    pub plugins: plugins::PluginsConfig,

    /// Logging configuration
    pub logging: logging::LoggingConfig,

    /// Metrics configuration
    pub metrics: metrics::MetricsConfig,

    /// Session configuration
    #[serde(default)]
    pub session: session::SessionConfig,

    /// Player defaults
    #[serde(default)]
    pub player: player::PlayerConfig,
}

impl Config {
    /// Load configuration from a YAML file.
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self> {
        let content = std::fs::read_to_string(path.as_ref())
            .map_err(|e| LavalinkError::Config(format!("Failed to read config file: {}", e)))?;

        let config: Config = serde_yaml::from_str(&content)
            .map_err(|e| LavalinkError::Config(format!("Failed to parse config YAML: {}", e)))?;

        Ok(config)
    }

    /// Load configuration from a YAML string.
    pub fn from_str(content: &str) -> Result<Self> {
        let config: Config = serde_yaml::from_str(content)
            .map_err(|e| LavalinkError::Config(format!("Failed to parse config YAML: {}", e)))?;
        Ok(config)
    }

    /// Validate the configuration.
    pub fn validate(&self) -> Result<()> {
        // Validate server
        if self.server.port == 0 {
            return Err(LavalinkError::Config("Server port cannot be 0".to_string()));
        }
        if self.server.password.is_empty() {
            return Err(LavalinkError::Config("Server password cannot be empty".to_string()));
        }

        // Validate player config
        if self.player.default_volume > 1000 {
            return Err(LavalinkError::Config(
                "Default volume cannot exceed 1000%".to_string(),
            ));
        }
        if self.player.opus_bitrate < 64 || self.player.opus_bitrate > 512 {
            return Err(LavalinkError::Config(
                "Opus bitrate must be between 64 and 512 kbps".to_string(),
            ));
        }

        Ok(())
    }

    /// Get a reference to the server configuration.
    pub fn server(&self) -> &server::ServerConfig {
        &self.server
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: server::ServerConfig::default(),
            lavalink: lavalink::LavalinkConfig::default(),
            plugins: plugins::PluginsConfig::default(),
            logging: logging::LoggingConfig::default(),
            metrics: metrics::MetricsConfig::default(),
            session: session::SessionConfig::default(),
            player: player::PlayerConfig::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_validation() {
        let config = Config::default();
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_config_from_yaml() {
        let yaml = r#"
server:
  host: "0.0.0.0"
  port: 2333
  address: ""
  password: "youshallnotpass"
lavalink:
  sources:
    youtube: true
    soundcloud: true
    twitch: true
plugins: {}
logging:
  file:
    enabled: false
metrics:
  prometheus: true
"#;
        let config = Config::from_str(yaml).unwrap();
        assert_eq!(config.server.port, 2333);
        assert_eq!(config.server.password, "youshallnotpass");
        assert!(config.validate().is_ok());
    }
}
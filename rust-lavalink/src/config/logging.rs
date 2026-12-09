//! Logging configuration.

use serde::{Deserialize, Serialize};
use tracing_subscriber::prelude::__tracing_subscriber_SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// Logging configuration matching logging block.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    /// File logging configuration
    #[serde(default)]
    pub file: FileLoggingConfig,

    /// Log level
    #[serde(default = "default_log_level")]
    pub level: String,

    /// Logback configuration (compatibility)
    #[serde(default)]
    pub logback: LogbackConfig,
}

/// File logging configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileLoggingConfig {
    /// Enable file logging
    #[serde(default)]
    pub enabled: bool,

    /// Log file path
    #[serde(default = "default_log_path")]
    pub path: String,

    /// File rotation timeout
    #[serde(default = "default_file_timeout")]
    pub timeout: String,

    /// Max file size
    #[serde(default = "default_max_size")]
    pub max_size: String,
}

fn default_log_level() -> String {
    "info".to_string()
}

fn default_log_path() -> String {
    "logs/lavalink.log".to_string()
}

fn default_file_timeout() -> String {
    "1d".to_string()
}

fn default_max_size() -> String {
    "100MB".to_string()
}

/// Logback compatibility configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogbackConfig {
    /// Rolling policy
    #[serde(default)]
    pub rolling_policy: RollingPolicyConfig,
}

/// Rolling policy configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollingPolicyConfig {
    /// File name pattern
    #[serde(default)]
    pub file_name_pattern: String,
    /// Max history (days)
    #[serde(default = "default_max_history")]
    pub max_history: u32,
}

fn default_max_history() -> u32 {
    30
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            file: FileLoggingConfig::default(),
            level: default_log_level(),
            logback: LogbackConfig::default(),
        }
    }
}

impl Default for FileLoggingConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            path: default_log_path(),
            timeout: default_file_timeout(),
            max_size: default_max_size(),
        }
    }
}

impl Default for LogbackConfig {
    fn default() -> Self {
        Self {
            rolling_policy: RollingPolicyConfig::default(),
        }
    }
}

impl Default for RollingPolicyConfig {
    fn default() -> Self {
        Self {
            file_name_pattern: "logs/lavalink.%d{yyyy-MM-dd}.log".to_string(),
            max_history: default_max_history(),
        }
    }
}

impl LoggingConfig {
    /// Initialize the tracing subscriber based on this configuration.
    pub fn init(&self) -> crate::error::Result<()> {
        let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(&self.level));

        let fmt_layer = tracing_subscriber::fmt::layer()
            .with_target(true)
            .with_thread_ids(true)
            .with_file(true)
            .with_line_number(true);

        let subscriber = tracing_subscriber::registry()
            .with(env_filter)
            .with(fmt_layer);

        tracing::subscriber::set_global_default(subscriber)
            .map_err(|e| crate::error::LavalinkError::Config(format!("Failed to set logging subscriber: {}", e)))?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logging_default() {
        let config = LoggingConfig::default();
        assert_eq!(config.level, "info");
        assert!(!config.file.enabled);
    }
}
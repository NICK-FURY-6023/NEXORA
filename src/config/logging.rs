//! Logging configuration.

use serde::Deserialize;

/// Rolling log-file configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct FileLoggingConfig {
    /// Log file path.
    pub path: String,
    /// Maximum size before rotation.
    pub max_size: String,
    /// Number of retained files.
    pub max_files: usize,
}

impl Default for FileLoggingConfig {
    fn default() -> Self {
        Self {
            path: "logs/lavalink-rs.log".to_owned(),
            max_size: "20MiB".to_owned(),
            max_files: 5,
        }
    }
}

/// Logging configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct LoggingConfig {
    /// Minimum tracing filter.
    pub level: String,
    /// File logging.
    pub file: FileLoggingConfig,
    /// Emit JSON-formatted logs.
    pub json: bool,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: "INFO".to_owned(),
            file: FileLoggingConfig::default(),
            json: false,
        }
    }
}

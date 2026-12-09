//! Lavalink server-specific configuration (sources, etc.).

use serde::{Deserialize, Serialize};

/// Lavalink server configuration matching lavalink.server block.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LavalinkConfig {
    /// Source configurations
    #[serde(default)]
    pub sources: SourceConfig,

    /// Buffer duration in milliseconds
    #[serde(default = "default_buffer_duration")]
    pub buffer_duration_ms: u64,

    /// Frame buffer size
    #[serde(default = "default_frame_buffer_size")]
    pub frame_buffer_size: usize,
}

/// Source enable/disable configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceConfig {
    /// YouTube source enabled
    #[serde(default = "default_true")]
    pub youtube: bool,
    /// SoundCloud source enabled
    #[serde(default = "default_true")]
    pub soundcloud: bool,
    /// Twitch source enabled
    #[serde(default = "default_true")]
    pub twitch: bool,
    /// HTTP source enabled
    #[serde(default = "default_true")]
    pub http: bool,
    /// Local file source enabled
    #[serde(default = "default_true")]
    pub local: bool,
}

fn default_true() -> bool {
    true
}

fn default_buffer_duration() -> u64 {
    5000
}

fn default_frame_buffer_size() -> usize {
    4096
}

impl Default for LavalinkConfig {
    fn default() -> Self {
        Self {
            sources: SourceConfig::default(),
            buffer_duration_ms: default_buffer_duration(),
            frame_buffer_size: default_frame_buffer_size(),
        }
    }
}

impl Default for SourceConfig {
    fn default() -> Self {
        Self {
            youtube: true,
            soundcloud: true,
            twitch: true,
            http: true,
            local: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lavalink_default() {
        let config = LavalinkConfig::default();
        assert!(config.sources.youtube);
        assert!(config.sources.soundcloud);
        assert_eq!(config.buffer_duration_ms, 5000);
    }
}
//! Player configuration defaults.

use serde::{Deserialize, Serialize};

/// Player configuration defaults.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerConfig {
    /// Default volume percentage (0-1000)
    #[serde(default = "default_volume")]
    pub default_volume: u16,

    /// Opus encoding bitrate in kbps (64-512)
    #[serde(default = "default_bitrate")]
    pub opus_bitrate: u32,

    /// Frame buffer duration in milliseconds
    #[serde(default = "default_buffer_ms")]
    pub frame_buffer_ms: u64,

    /// Player timeout in seconds
    #[serde(default = "default_timeout")]
    pub player_timeout_seconds: u64,
}

fn default_volume() -> u16 {
    100
}

fn default_bitrate() -> u32 {
    128
}

fn default_buffer_ms() -> u64 {
    5000
}

fn default_timeout() -> u64 {
    300
}

impl Default for PlayerConfig {
    fn default() -> Self {
        Self {
            default_volume: default_volume(),
            opus_bitrate: default_bitrate(),
            frame_buffer_ms: default_buffer_ms(),
            player_timeout_seconds: default_timeout(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_player_config_default() {
        let config = PlayerConfig::default();
        assert_eq!(config.default_volume, 100);
        assert_eq!(config.opus_bitrate, 128);
        assert_eq!(config.frame_buffer_ms, 5000);
        assert_eq!(config.player_timeout_seconds, 300);
    }
}
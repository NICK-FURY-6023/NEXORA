//! Lavalink-compatible node settings.

use serde::Deserialize;

/// External plugin directory settings.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct PluginDirectoryConfig {
    /// Directory containing native plugins.
    pub directory: String,
}

impl Default for PluginDirectoryConfig {
    fn default() -> Self {
        Self {
            directory: "./plugins".to_owned(),
        }
    }
}

/// Enabled built-in source managers.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct SourcesConfig {
    /// Enable YouTube source.
    pub youtube: bool,
    /// Enable direct HTTP source.
    pub http: bool,
    /// Enable Twitch source.
    pub twitch: bool,
    /// Enable SoundCloud source.
    pub soundcloud: bool,
    /// Enable local files.
    pub local: bool,
    /// Directories from which local files may be loaded.
    pub local_directories: Vec<String>,
}

impl Default for SourcesConfig {
    fn default() -> Self {
        Self {
            youtube: true,
            http: true,
            twitch: true,
            soundcloud: true,
            local: true,
            local_directories: vec![".".to_owned()],
        }
    }
}

/// Lavalink server defaults.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct LavalinkServerConfig {
    /// Default player volume, 0-1000.
    pub default_volume: u16,
    /// Opus target bitrate in kbit/s.
    pub opus_bitrate: u16,
    /// Playback buffer duration in milliseconds.
    pub frame_buffer_duration_ms: u64,
    /// Idle player/session timeout in milliseconds.
    pub player_timeout_ms: u64,
    /// Built-in source manager toggles.
    pub sources: SourcesConfig,
    /// External plugin settings.
    pub plugins: PluginDirectoryConfig,
}

impl Default for LavalinkServerConfig {
    fn default() -> Self {
        Self {
            default_volume: 100,
            opus_bitrate: 128,
            frame_buffer_duration_ms: 5_000,
            player_timeout_ms: 30_000,
            sources: SourcesConfig::default(),
            plugins: PluginDirectoryConfig::default(),
        }
    }
}

/// Lavalink-compatible configuration section.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct LavalinkConfig {
    /// Server and player defaults.
    pub server: LavalinkServerConfig,
}


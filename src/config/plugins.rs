//! Plugin configuration.

use serde::Deserialize;

/// YouTube OAuth configuration.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct YoutubeOauthConfig {
    /// OAuth client identifier.
    pub client_id: String,
    /// OAuth client secret.
    pub client_secret: String,
    /// Long-lived refresh token.
    pub refresh_token: String,
}

/// YouTube plugin configuration.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct YoutubePluginConfig {
    /// Whether the plugin is enabled.
    pub enabled: bool,
    /// OAuth credentials.
    pub oauth: YoutubeOauthConfig,
}

/// Top-level plugin configuration.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct PluginsConfig {
    /// YouTube plugin configuration.
    pub youtube: YoutubePluginConfig,
}


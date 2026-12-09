//! Plugin configuration.

use serde::{Deserialize, Serialize};

/// Plugins configuration matching plugins block.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginsConfig {
    /// YouTube plugin configuration
    #[serde(default)]
    pub youtube: PluginYoutubeConfig,

    /// Whether dynamic plugin loading is enabled
    #[serde(default)]
    pub dynamic_loading: bool,

    /// Plugin directory path
    #[serde(default = "default_plugin_dir")]
    pub plugin_dir: String,
}

/// YouTube plugin configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginYoutubeConfig {
    /// Enable YouTube source
    #[serde(default = "default_true")]
    pub enabled: bool,

    /// OAuth2 client ID (optional)
    #[serde(default)]
    pub oauth_client_id: String,

    /// OAuth2 client secret (optional)
    #[serde(default)]
    pub oauth_client_secret: String,

    /// Multi-client fallback order
    #[serde(default = "default_client_order")]
    pub client_order: Vec<String>,
}

fn default_true() -> bool {
    true
}

fn default_client_order() -> Vec<String> {
    vec![
        "music".to_string(),
        "android".to_string(),
        "ios".to_string(),
        "tv".to_string(),
        "web".to_string(),
    ]
}

fn default_plugin_dir() -> String {
    "./plugins".to_string()
}

impl Default for PluginsConfig {
    fn default() -> Self {
        Self {
            youtube: PluginYoutubeConfig::default(),
            dynamic_loading: false,
            plugin_dir: default_plugin_dir(),
        }
    }
}

impl Default for PluginYoutubeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            oauth_client_id: String::new(),
            oauth_client_secret: String::new(),
            client_order: default_client_order(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plugins_default() {
        let config = PluginsConfig::default();
        assert!(config.youtube.enabled);
        assert!(!config.dynamic_loading);
        assert_eq!(config.plugin_dir, "./plugins");
    }
}
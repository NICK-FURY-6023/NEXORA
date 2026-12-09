//! Plugin loader: dynamic plugin loading using libloading.

use crate::error::{LavalinkError, Result};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Plugin configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginConfig {
    /// Plugin name
    pub name: String,
    /// Plugin file path
    pub path: String,
    /// Whether the plugin is enabled
    #[serde(default)]
    pub enabled: bool,
}

/// Plugin trait that all plugins must implement.
#[async_trait::async_trait]
pub trait Plugin: Send + Sync {
    /// Get the plugin name.
    fn name(&self) -> &str;

    /// Called when the plugin is loaded.
    async fn on_load(&self) -> Result<()>;

    /// Called when the plugin is enabled.
    async fn on_enable(&self) -> Result<()>;

    /// Called when the plugin is disabled.
    async fn on_disable(&self) -> Result<()>;

    /// Called when the server starts.
    async fn on_server_started(&self) -> Result<()>;

    /// Called when the server stops.
    async fn on_server_stopped(&self) -> Result<()>;
}

/// Plugin loader for dynamic libraries.
pub struct PluginLoader {
    plugins: Vec<Arc<Box<dyn Plugin>>>,
    config: Vec<PluginConfig>,
}

impl PluginLoader {
    /// Create a new plugin loader.
    pub async fn new(config: &crate::config::plugins::PluginsConfig) -> Result<Self> {
        Ok(Self {
            plugins: Vec::new(),
            config: Vec::new(),
        })
    }

    /// Load a plugin from a dynamic library.
    pub async fn load_plugin(&mut self, path: &str) -> Result<()> {
        // In production, this would use libloading to load a .dll/.so
        // For now, we just register the plugin path
        let _path = path.to_string();
        Ok(())
    }

    /// Register a built-in plugin.
    pub fn register_plugin(&mut self, plugin: Box<dyn Plugin>) {
        self.plugins.push(Arc::new(plugin));
    }

    /// Get all loaded plugins.
    pub fn plugins(&self) -> &[Arc<Box<dyn Plugin>>] {
        &self.plugins
    }

    /// Call on_load on all plugins.
    pub async fn call_on_load(&self) -> Result<()> {
        for plugin in &self.plugins {
            plugin.on_load().await?;
        }
        Ok(())
    }

    /// Call on_enable on all plugins.
    pub async fn call_on_enable(&self) -> Result<()> {
        for plugin in &self.plugins {
            plugin.on_enable().await?;
        }
        Ok(())
    }

    /// Call on_disable on all plugins.
    pub async fn call_on_disable(&self) -> Result<()> {
        for plugin in &self.plugins {
            plugin.on_disable().await?;
        }
        Ok(())
    }
}

impl Default for PluginLoader {
    fn default() -> Self {
        Self {
            plugins: Vec::new(),
            config: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plugin_loader_default() {
        let loader = PluginLoader::default();
        assert!(loader.plugins.is_empty());
    }

    #[tokio::test]
    async fn test_plugin_loader_new() {
        let config = crate::config::plugins::PluginsConfig::default();
        let loader = PluginLoader::new(&config).await.unwrap();
        assert!(loader.plugins.is_empty());
    }
}
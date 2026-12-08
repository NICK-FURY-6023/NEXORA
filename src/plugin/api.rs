//! Public plugin contract.

use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::session::event::EventPayload;

/// Capabilities granted to a plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PluginCapability {
    /// Resolve tracks from external providers.
    Source,
    /// Transform PCM frames.
    Filter,
    /// Receive node events.
    Events,
    /// Handle application-defined commands.
    Commands,
    /// Access node metrics.
    Metrics,
}

/// Plugin manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    /// Unique plugin name.
    pub name: String,
    /// Plugin version.
    pub version: String,
    /// Human-readable description.
    #[serde(default)]
    pub description: String,
    /// Granted capabilities.
    #[serde(default)]
    pub capabilities: Vec<PluginCapability>,
}

/// Context passed to a plugin command.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginContext {
    /// Session identifier.
    pub session_id: String,
    /// Guild identifier, when command is guild-scoped.
    pub guild_id: Option<u64>,
    /// Arbitrary command arguments.
    pub arguments: HashMap<String, Value>,
}

/// A command sent to a plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginCommand {
    /// Command name.
    pub name: String,
    /// JSON arguments.
    #[serde(default)]
    pub arguments: Value,
}

/// Event delivered to plugins.
#[derive(Debug, Clone)]
pub struct PluginEvent {
    /// Event kind.
    pub kind: String,
    /// Event payload.
    pub payload: EventPayload,
}

/// A loaded plugin.
#[async_trait]
pub trait Plugin: Send + Sync {
    /// Plugin metadata.
    fn manifest(&self) -> &PluginManifest;

    /// Called when the plugin is loaded.
    async fn on_load(&self) -> anyhow::Result<()> {
        Ok(())
    }

    /// Called when the server has started.
    async fn on_server_started(&self) -> anyhow::Result<()> {
        Ok(())
    }

    /// Called when the server is stopping.
    async fn on_server_stopped(&self) -> anyhow::Result<()> {
        Ok(())
    }

    /// Handle an event.
    async fn on_event(&self, _event: &PluginEvent) -> anyhow::Result<()> {
        Ok(())
    }

    /// Handle a command.
    async fn on_command(&self, _command: &PluginCommand) -> anyhow::Result<Value> {
        Ok(Value::Null)
    }
}

/// Registry of loaded plugins.
#[derive(Default)]
pub struct PluginManager {
    plugins: parking_lot::RwLock<Vec<(Arc<dyn Plugin>, PluginManifest)>>,
}

impl PluginManager {
    /// Create an empty plugin manager.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register and enable a plugin.
    ///
    /// # Errors
    ///
    /// Returns an error when the plugin's load hook fails or its name is
    /// already registered.
    pub async fn register(&self, plugin: Arc<dyn Plugin>) -> anyhow::Result<()> {
        let manifest = plugin.manifest().clone();
        {
            let plugins = self.plugins.read();
            if plugins.iter().any(|(_, existing)| existing.name == manifest.name) {
                anyhow::bail!("plugin {} is already registered", manifest.name);
            }
        }
        plugin.on_load().await?;
        self.plugins.write().push((plugin, manifest));
        Ok(())
    }

    /// Notify all plugins that the server started.
    ///
    /// # Errors
    ///
    /// Returns the first plugin hook error.
    pub async fn server_started(&self) -> anyhow::Result<()> {
        let plugins = self
            .plugins
            .read()
            .iter()
            .map(|(plugin, _)| Arc::clone(plugin))
            .collect::<Vec<_>>();
        for plugin in plugins {
            plugin.on_server_started().await?;
        }
        Ok(())
    }

    /// Notify all plugins that the server is stopping.
    ///
    /// # Errors
    ///
    /// Returns the first plugin hook error.
    pub async fn server_stopped(&self) -> anyhow::Result<()> {
        let plugins = self
            .plugins
            .read()
            .iter()
            .map(|(plugin, _)| Arc::clone(plugin))
            .collect::<Vec<_>>();
        for plugin in plugins {
            plugin.on_server_stopped().await?;
        }
        Ok(())
    }

    /// Dispatch an event to all plugins with event capability.
    ///
    /// # Errors
    ///
    /// Returns the first plugin hook error.
    pub async fn dispatch(&self, event: &PluginEvent) -> anyhow::Result<()> {
        let plugins = self
            .plugins
            .read()
            .iter()
            .filter(|(_, manifest)| {
                manifest
                    .capabilities
                    .contains(&PluginCapability::Events)
            })
            .map(|(plugin, _)| Arc::clone(plugin))
            .collect::<Vec<_>>();
        for plugin in plugins {
            plugin.on_event(event).await?;
        }
        Ok(())
    }

    /// Invoke a plugin command.
    ///
    /// # Errors
    ///
    /// Returns an error when the plugin does not exist or its handler fails.
    pub async fn call(&self, name: &str, command: &PluginCommand) -> anyhow::Result<Value> {
        let plugin = self
            .plugins
            .read()
            .iter()
            .find(|(_, manifest)| manifest.name == name)
            .map(|(plugin, _)| Arc::clone(plugin));
        let plugin = plugin.ok_or_else(|| anyhow::anyhow!("plugin {name} is not loaded"))?;
        plugin.on_command(command).await
    }

    /// List plugin manifests.
    #[must_use]
    pub fn manifests(&self) -> Vec<PluginManifest> {
        self.plugins
            .read()
            .iter()
            .map(|(_, manifest)| manifest.clone())
            .collect()
    }

    /// Number of registered plugins.
    #[must_use]
    pub fn len(&self) -> usize {
        self.plugins.read().len()
    }

    /// Whether no plugins are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.plugins.read().is_empty()
    }
}


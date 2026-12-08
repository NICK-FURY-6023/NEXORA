//! Built-in plugins and source health reporting.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{json, Value};

use super::{
    Plugin, PluginCapability, PluginCommand, PluginEvent, PluginManifest,
};
use crate::source::manager::SourceManager;

/// Built-in source-health plugin.
pub struct BuiltinSourcesPlugin {
    manifest: PluginManifest,
    sources: Arc<SourceManager>,
}

impl BuiltinSourcesPlugin {
    /// Create the plugin.
    #[must_use]
    pub fn new(sources: Arc<SourceManager>) -> Self {
        Self {
            manifest: PluginManifest {
                name: "builtin-sources".to_owned(),
                version: env!("CARGO_PKG_VERSION").to_owned(),
                description: "Reports registered source managers".to_owned(),
                capabilities: vec![PluginCapability::Commands, PluginCapability::Events],
            },
            sources,
        }
    }
}

#[async_trait]
impl Plugin for BuiltinSourcesPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    async fn on_command(&self, command: &PluginCommand) -> anyhow::Result<Value> {
        match command.name.as_str() {
            "sources" => Ok(json!({ "sources": self.sources.names() })),
            "health" => Ok(json!({
                "status": "ok",
                "sources": self.sources.names(),
            })),
            other => anyhow::bail!("unknown builtin-sources command: {other}"),
        }
    }

    async fn on_event(&self, _event: &PluginEvent) -> anyhow::Result<()> {
        Ok(())
    }
}


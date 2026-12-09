//! Plugin API: source registration, command handling, event hooks.

use crate::error::Result;
use async_trait::async_trait;
use std::sync::Arc;

/// Plugin API trait for extending functionality.
#[async_trait::async_trait]
pub trait PluginApi: Send + Sync {
    /// Register a custom audio source.
    async fn register_source(&self, name: String, source: Arc<dyn crate::source::StreamSource>) -> Result<()>;

    /// Handle a custom command.
    async fn handle_command(&self, command: String, args: Vec<String>) -> Result<serde_json::Value>;

    /// Register an event hook.
    async fn register_event_hook(&self, event: String, hook: Box<dyn Fn(serde_json::Value) + Send + Sync>);

    /// Called on track start.
    async fn on_track_start(&self, guild_id: &str, track: serde_json::Value) -> Result<()>;

    /// Called on track end.
    async fn on_track_end(&self, guild_id: &str, track: serde_json::Value, reason: String) -> Result<()>;

    /// Called on track exception.
    async fn on_track_exception(&self, guild_id: &str, track: serde_json::Value, exception: serde_json::Value) -> Result<()>;

    /// Called on track stuck.
    async fn on_track_stuck(&self, guild_id: &str, threshold_ms: u32) -> Result<()>;
}

/// Default plugin API implementation.
pub struct DefaultPluginApi;

#[async_trait::async_trait]
impl PluginApi for DefaultPluginApi {
    async fn register_source(
        &self,
        _name: String,
        _source: Arc<dyn crate::source::StreamSource>,
    ) -> Result<()> {
        Ok(())
    }

    async fn handle_command(
        &self,
        _command: String,
        _args: Vec<String>,
    ) -> Result<serde_json::Value> {
        Ok(serde_json::json!({"status": "ok"}))
    }

    async fn register_event_hook(
        &self,
        _event: String,
        _hook: Box<dyn Fn(serde_json::Value) + Send + Sync>,
    ) {
    }

    async fn on_track_start(
        &self,
        _guild_id: &str,
        _track: serde_json::Value,
    ) -> Result<()> {
        Ok(())
    }

    async fn on_track_end(
        &self,
        _guild_id: &str,
        _track: serde_json::Value,
        _reason: String,
    ) -> Result<()> {
        Ok(())
    }

    async fn on_track_exception(
        &self,
        _guild_id: &str,
        _track: serde_json::Value,
        _exception: serde_json::Value,
    ) -> Result<()> {
        Ok(())
    }

    async fn on_track_stuck(&self, _guild_id: &str, _threshold_ms: u32) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_default_plugin_api() {
        let api = DefaultPluginApi;

        api.register_source("test".to_string(), Arc::new(crate::source::HttpSource::new(true)))
            .await
            .unwrap();

        let result = api.handle_command("test".to_string(), vec![]).await.unwrap();
        assert_eq!(result["status"], "ok");

        api.on_track_start("guild1", serde_json::json!({})).await.unwrap();
        api.on_track_end("guild1", serde_json::json!({}), "finished".to_string()).await.unwrap();
        api.on_track_exception("guild1", serde_json::json!({}), serde_json::json!({})).await.unwrap();
        api.on_track_stuck("guild1", 2000).await.unwrap();
    }
}
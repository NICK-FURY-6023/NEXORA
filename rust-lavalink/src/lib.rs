//! rust-lavalink - A production-ready Lavalink v4 compatible audio streaming node for Discord.
//!
//! This is a standalone audio streaming node that handles Discord voice gateway connections,
//! audio decoding/encoding, filtering, and real-time control via WebSocket and REST APIs.

#![warn(missing_docs, missing_debug_implementations, rust_2018_idioms)]

pub mod api;
pub mod audio;
pub mod config;
pub mod events;
pub mod manager;
pub mod metrics;
pub mod plugin;
pub mod session;
pub mod source;
pub mod util;
pub mod voice;

pub use config::Config;
pub use error::LavalinkError;

pub mod error;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const NAME: &str = env!("CARGO_PKG_NAME");

/// Initialize the Lavalink node with the given configuration.
pub async fn run(config: Config) -> Result<(), LavalinkError> {
    tracing::info!(version = %VERSION, name = %NAME, "Starting rust-lavalink node");

    // Initialize tracing subscriber
    config.logging.init()?;

    // Initialize session manager
    let session_config = crate::session::SessionConfig {
        default_id: config.session.default_id.clone(),
        timeout_seconds: config.session.timeout_seconds,
    };
    let session_manager = std::sync::Arc::new(
        crate::session::SessionManager::new(&session_config).await?,
    );

    // Initialize source manager
    let source_manager = std::sync::Arc::new(
        crate::source::SourceManager::new(&config.lavalink.sources).await?,
    );

    // Initialize metrics
    let metrics_handle = std::sync::Arc::new(
        crate::metrics::PrometheusMetrics::new(&config.metrics).await?,
    );

    // Initialize plugin system
    let plugin_manager = std::sync::Arc::new(
        crate::plugin::PluginLoader::new(&config.plugins).await?,
    );

    // Initialize voice manager
    let voice_manager = std::sync::Arc::new(
        crate::voice::VoiceManager::new().await?,
    );

    // Build the API server
    let api_server = crate::api::ApiServer::new(
        config.server.clone(),
        session_manager.clone(),
        source_manager.clone(),
        metrics_handle.clone(),
        plugin_manager.clone(),
        voice_manager.clone(),
    );

    // Start the server
    api_server.start().await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_version_constant() {
        assert!(!VERSION.is_empty());
        assert!(!NAME.is_empty());
    }
}
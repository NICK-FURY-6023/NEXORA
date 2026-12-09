//! Lavalink v4-compatible audio streaming node.
//!
//! The crate exposes the HTTP/WebSocket server, Lavalink-compatible protocol
//! models, source managers, the audio pipeline, and Discord voice support.

#![deny(unsafe_code)]
#![warn(missing_docs)]

pub mod api;
pub mod audio;
pub mod config;
pub mod events;
pub mod manager;
pub mod playback;
pub mod plugin;
pub mod session;
pub mod source;
pub mod util;
pub mod voice;

pub use api::AppState;
pub use config::Config;

/// Crate version reported by `/version` and `/v4/info`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Build and run the Lavalink-compatible HTTP/WebSocket node.
pub async fn run(config: Config) -> anyhow::Result<()> {
    api::server::run(config).await
}

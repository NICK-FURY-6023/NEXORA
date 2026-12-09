//! Plugin module - dynamic plugin loading, plugin API, built-in sources.

pub mod loader;
pub mod api;
pub mod builtin;

pub use loader::PluginLoader;
pub use api::PluginApi;
pub use builtin::BuiltinPlugins;

use crate::error::Result;

/// Initialize the plugin system.
pub async fn init() -> Result<()> {
    tracing::info!("Initializing plugin system");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_plugin_init() {
        init().await.unwrap();
    }
}
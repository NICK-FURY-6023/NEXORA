//! Manager module - node manager, stats, player registry.

pub mod node;
pub mod stats;
pub mod player;

pub use node::NodeManager;
pub use stats::NodeStats;
pub use player::PlayerRegistry;

use crate::error::Result;

/// Initialize the manager subsystem.
pub async fn init() -> Result<()> {
    tracing::info!("Initializing manager subsystem");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_manager_init() {
        init().await.unwrap();
    }
}
//! Events module - event types, dispatcher, and handlers.

pub mod dispatcher;
pub mod handler;
pub mod types;

pub use dispatcher::EventDispatcher;
pub use handler::EventHandler;
pub use types::*;

use crate::error::Result;

/// Initialize the events system.
pub async fn init() -> Result<()> {
    tracing::info!("Initializing events system");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_events_init() {
        init().await.unwrap();
    }
}
//! API module - REST and WebSocket endpoints.

pub mod routes;
pub mod handlers;
pub mod models;
pub mod middleware;
pub mod server;

pub use server::ApiServer;
pub use routes::Routes;
pub use handlers::Handlers;
pub use models::*;
pub use middleware::*;

use crate::error::Result;

/// Initialize the API subsystem.
pub async fn init() -> Result<()> {
    tracing::info!("Initializing API subsystem");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_api_init() {
        init().await.unwrap();
    }
}
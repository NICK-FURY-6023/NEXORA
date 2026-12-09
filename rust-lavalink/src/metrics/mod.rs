//! Metrics module - Prometheus metrics and OpenTelemetry tracing.

pub mod prometheus;

pub use prometheus::PrometheusMetrics;

use crate::error::Result;

/// Initialize metrics subsystem.
pub async fn init() -> Result<()> {
    tracing::info!("Initializing metrics subsystem");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_metrics_init() {
        init().await.unwrap();
    }
}
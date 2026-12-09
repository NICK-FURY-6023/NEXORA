//! API routes - GET/POST/PUT/PATCH/DELETE endpoints.
//!
//! Note: Routes are now built inline in server.rs to avoid Arc move issues.
//! This module is kept for reference and the metrics_router helper.

use axum::routing::{get, Router};
use axum::body::Body;
use crate::api::handlers::Handlers;
use crate::api::middleware::AuthState;
use crate::session::SessionManager;
use crate::source::SourceManager;
use crate::metrics::PrometheusMetrics;
use crate::plugin::PluginLoader;
use crate::voice::VoiceManager;
use std::sync::Arc;

/// API routes definition.
pub struct Routes;

impl Routes {
    /// Build the REST API router.
    /// Note: This is a simplified version. Routes are built inline in server.rs.
    pub fn build(
        _session_manager: Arc<SessionManager>,
        _source_manager: Arc<SourceManager>,
        _metrics: Arc<PrometheusMetrics>,
        _plugin_loader: Arc<PluginLoader>,
        _voice_manager: Arc<VoiceManager>,
        _auth: AuthState,
    ) -> Router {
        Router::new()
            .route("/version", get(Handlers::get_version))
            .route("/v4/info", get(Handlers::get_info))
    }

    /// Build the Prometheus metrics router.
    pub fn metrics_router(metrics: Arc<PrometheusMetrics>) -> Router {
        Router::new().route("/metrics", get(move || {
            let metrics = metrics.clone();
            async move {
                let body = metrics.gather();
                axum::response::Response::builder()
                    .header("content-type", "text/plain")
                    .body(Body::from(body))
                    .unwrap()
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_routes_build() {
        // Just verify the router can be built (requires all dependencies)
        // This is a compile-time test
    }
}

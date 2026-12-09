//! Metrics configuration (Prometheus, Sentry, etc.).

use serde::{Deserialize, Serialize};

/// Metrics configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricsConfig {
    /// Enable Prometheus metrics endpoint
    #[serde(default = "default_true")]
    pub prometheus: bool,

    /// Prometheus endpoint path
    #[serde(default = "default_metrics_path")]
    pub path: String,

    /// Sentry DSN (optional)
    #[serde(default)]
    pub sentry_dsn: String,

    /// Sentry environment
    #[serde(default)]
    pub sentry_environment: String,
}

fn default_true() -> bool {
    true
}

fn default_metrics_path() -> String {
    "/metrics".to_string()
}

impl Default for MetricsConfig {
    fn default() -> Self {
        Self {
            prometheus: true,
            path: "/metrics".to_string(),
            sentry_dsn: String::new(),
            sentry_environment: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metrics_default() {
        let config = MetricsConfig::default();
        assert!(config.prometheus);
        assert_eq!(config.path, "/metrics");
    }
}
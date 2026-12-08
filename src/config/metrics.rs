//! Metrics configuration.

use serde::Deserialize;

/// Prometheus exporter configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct PrometheusConfig {
    /// Whether `/metrics` is exposed.
    pub enabled: bool,
}

impl Default for PrometheusConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// Sentry configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct SentryConfig {
    /// Sentry DSN. Empty disables Sentry.
    pub dsn: String,
    /// Deployment environment.
    pub environment: String,
}

impl Default for SentryConfig {
    fn default() -> Self {
        Self {
            dsn: String::new(),
            environment: "production".to_owned(),
        }
    }
}

/// Metrics configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct MetricsConfig {
    /// Whether metrics collection is enabled.
    pub enabled: bool,
    /// Prometheus configuration.
    pub prometheus: PrometheusConfig,
    /// Sentry configuration.
    pub sentry: SentryConfig,
}

impl Default for MetricsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            prometheus: PrometheusConfig::default(),
            sentry: SentryConfig::default(),
        }
    }
}


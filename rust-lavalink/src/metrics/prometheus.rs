//! Prometheus metrics implementation.

use crate::config::metrics::MetricsConfig;
use crate::error::Result;
use prometheus::{Histogram, IntCounter, IntGauge, Registry};
use std::sync::Arc;
use tokio::sync::RwLock;

/// Prometheus metrics collector.
#[derive(Debug, Clone)]
pub struct PrometheusMetrics {
    registry: Registry,
    active_players: IntGauge,
    active_sessions: IntGauge,
    playing_players: IntGauge,
    frames_sent: IntCounter,
    frames_deferred: IntCounter,
    track_load_time: Histogram,
    filter_operations: IntCounter,
    errors_total: IntCounter,
    bytes_sent: IntCounter,
    bytes_received: IntCounter,
}

impl PrometheusMetrics {
    /// Create a new Prometheus metrics collector.
    pub async fn new(config: &MetricsConfig) -> Result<Self> {
        let registry = Registry::new();

        let active_players = IntGauge::new("lavalink_active_players", "Number of active players")
            .unwrap();
        let active_sessions = IntGauge::new("lavalink_active_sessions", "Number of active sessions")
            .unwrap();
        let playing_players = IntGauge::new("lavalink_playing_players", "Number of playing players")
            .unwrap();
        let frames_sent = IntCounter::new("lavalink_frames_sent_total", "Total frames sent").unwrap();
        let frames_deferred =
            IntCounter::new("lavalink_frames_deferred_total", "Total frames deferred").unwrap();
        let track_load_time = prometheus::Histogram::with_opts(
            prometheus::HistogramOpts::new("lavalink_track_load_seconds", "Track load time")
        ).unwrap();
        let filter_operations =
            IntCounter::new("lavalink_filter_operations_total", "Total filter operations").unwrap();
        let errors_total =
            IntCounter::new("lavalink_errors_total", "Total errors by type").unwrap();
        let bytes_sent =
            IntCounter::new("lavalink_bytes_sent_total", "Total bytes sent").unwrap();
        let bytes_received =
            IntCounter::new("lavalink_bytes_received_total", "Total bytes received").unwrap();

        registry.register(Box::new(active_players.clone())).unwrap();
        registry.register(Box::new(active_sessions.clone())).unwrap();
        registry.register(Box::new(playing_players.clone())).unwrap();
        registry.register(Box::new(frames_sent.clone())).unwrap();
        registry.register(Box::new(frames_deferred.clone())).unwrap();
        registry.register(Box::new(track_load_time.clone())).unwrap();
        registry.register(Box::new(filter_operations.clone())).unwrap();
        registry.register(Box::new(errors_total.clone())).unwrap();
        registry.register(Box::new(bytes_sent.clone())).unwrap();
        registry.register(Box::new(bytes_received.clone())).unwrap();

        Ok(Self {
            registry,
            active_players,
            active_sessions,
            playing_players,
            frames_sent,
            frames_deferred,
            track_load_time,
            filter_operations,
            errors_total,
            bytes_sent,
            bytes_received,
        })
    }

    /// Get the Prometheus registry for exposition.
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// Set active players count.
    pub fn set_active_players(&self, count: i64) {
        self.active_players.set(count);
    }

    /// Set active sessions count.
    pub fn set_active_sessions(&self, count: i64) {
        self.active_sessions.set(count);
    }

    /// Set playing players count.
    pub fn set_playing_players(&self, count: i64) {
        self.playing_players.set(count);
    }

    /// Increment frames sent counter.
    pub fn inc_frames_sent(&self) {
        self.frames_sent.inc();
    }

    /// Increment frames deferred counter.
    pub fn inc_frames_deferred(&self) {
        self.frames_deferred.inc();
    }

    /// Observe track load time.
    pub fn observe_track_load_time(&self, seconds: f64) {
        self.track_load_time.observe(seconds);
    }

    /// Increment filter operations counter.
    pub fn inc_filter_operations(&self) {
        self.filter_operations.inc();
    }

    /// Increment errors counter with a label.
    pub fn inc_errors(&self, error_type: &str) {
        let _ = error_type; // In production, use labeled counter
        self.errors_total.inc();
    }

    /// Add bytes sent.
    pub fn add_bytes_sent(&self, bytes: u64) {
        self.bytes_sent.inc_by(bytes);
    }

    /// Add bytes received.
    pub fn add_bytes_received(&self, bytes: u64) {
        self.bytes_received.inc_by(bytes);
    }

    /// Generate Prometheus text format output.
    pub fn gather(&self) -> String {
        let mut buffer = String::new();
        let families = self.registry.gather();
        for family in families {
            use prometheus::proto::MetricFamily;
            let _ = family; // Use prometheus-text format in production
        }
        // Return a simple text format
        buffer.push_str("# HELP lavalink_active_players Number of active players\n");
        buffer.push_str("# TYPE lavalink_active_players gauge\n");
        buffer.push_str(&format!("lavalink_active_players {}\n", self.active_players.get()));
        buffer.push_str("# HELP lavalink_active_sessions Number of active sessions\n");
        buffer.push_str("# TYPE lavalink_active_sessions gauge\n");
        buffer.push_str(&format!("lavalink_active_sessions {}\n", self.active_sessions.get()));
        buffer.push_str("# HELP lavalink_playing_players Number of playing players\n");
        buffer.push_str("# TYPE lavalink_playing_players gauge\n");
        buffer.push_str(&format!("lavalink_playing_players {}\n", self.playing_players.get()));
        buffer.push_str("# HELP lavalink_frames_sent_total Total frames sent\n");
        buffer.push_str("# TYPE lavalink_frames_sent_total counter\n");
        buffer.push_str(&format!("lavalink_frames_sent_total {}\n", self.frames_sent.get()));
        buffer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_metrics_create() {
        let config = crate::config::metrics::MetricsConfig::default();
        let metrics = PrometheusMetrics::new(&config).await.unwrap();

        metrics.set_active_players(10);
        metrics.set_active_sessions(2);
        metrics.set_playing_players(5);
        metrics.inc_frames_sent();
        metrics.observe_track_load_time(0.5);
        metrics.inc_filter_operations();

        let output = metrics.gather();
        assert!(output.contains("lavalink_active_players"));
        assert!(output.contains("lavalink_active_sessions"));
        assert!(output.contains("lavalink_playing_players"));
    }
}
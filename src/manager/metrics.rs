//! Prometheus metrics.

use prometheus::{Encoder, IntCounterVec, IntGauge, Opts, Registry, TextEncoder};

/// Node metric collection.
pub struct Metrics {
    registry: Registry,
    active_players: IntGauge,
    active_sessions: IntGauge,
    http_requests: IntCounterVec,
    track_load_duration: prometheus::Histogram,
    errors: IntCounterVec,
    frames_sent: IntGauge,
    frames_deferred: IntGauge,
}

impl Metrics {
    /// Create and register the default metric set.
    ///
    /// # Errors
    ///
    /// Returns an error when metric registration fails.
    pub fn new() -> anyhow::Result<Self> {
        let registry = Registry::new();
        let active_players = IntGauge::with_opts(Opts::new(
            "lavalink_active_players",
            "Current number of active players",
        ))?;
        let active_sessions = IntGauge::with_opts(Opts::new(
            "lavalink_active_sessions",
            "Current number of active sessions",
        ))?;
        let http_requests = IntCounterVec::new(
            Opts::new(
                "lavalink_http_requests_total",
                "HTTP requests by route and status",
            ),
            &["method", "route", "status"],
        )?;
        let track_load_duration =
            prometheus::Histogram::with_opts(prometheus::HistogramOpts::new(
                "lavalink_track_load_duration_seconds",
                "Track load duration in seconds",
            ))?;
        let errors = IntCounterVec::new(
            Opts::new("lavalink_errors_total", "Errors by category"),
            &["category"],
        )?;
        let frames_sent =
            IntGauge::with_opts(Opts::new("lavalink_frames_sent_total", "Audio frames sent"))?;
        let frames_deferred = IntGauge::with_opts(Opts::new(
            "lavalink_frames_deferred_total",
            "Audio frames deferred by backpressure",
        ))?;
        registry.register(Box::new(active_players.clone()))?;
        registry.register(Box::new(active_sessions.clone()))?;
        registry.register(Box::new(http_requests.clone()))?;
        registry.register(Box::new(track_load_duration.clone()))?;
        registry.register(Box::new(errors.clone()))?;
        registry.register(Box::new(frames_sent.clone()))?;
        registry.register(Box::new(frames_deferred.clone()))?;
        Ok(Self {
            registry,
            active_players,
            active_sessions,
            http_requests,
            track_load_duration,
            errors,
            frames_sent,
            frames_deferred,
        })
    }

    /// Set active player count.
    pub fn set_active_players(&self, value: i64) {
        self.active_players.set(value);
    }

    /// Set active session count.
    pub fn set_active_sessions(&self, value: i64) {
        self.active_sessions.set(value);
    }

    /// Record an HTTP request.
    pub fn record_http(&self, method: &str, route: &str, status: u16) {
        self.http_requests
            .with_label_values(&[method, route, &status.to_string()])
            .inc();
    }

    /// Observe track-load duration.
    pub fn observe_track_load(&self, seconds: f64) {
        self.track_load_duration.observe(seconds);
    }

    /// Record an error.
    pub fn record_error(&self, category: &str) {
        self.errors.with_label_values(&[category]).inc();
    }

    /// Set frame counters.
    pub fn set_frames(&self, sent: i64, deferred: i64) {
        self.frames_sent.set(sent);
        self.frames_deferred.set(deferred);
    }

    /// Encode metrics in Prometheus text format.
    ///
    /// # Errors
    ///
    /// Returns an error when metric encoding fails.
    pub fn encode(&self) -> anyhow::Result<String> {
        let families = self.registry.gather();
        let mut buffer = Vec::new();
        TextEncoder::new().encode(&families, &mut buffer)?;
        Ok(String::from_utf8(buffer)?)
    }
}

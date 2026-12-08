//! Node statistics.

use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Instant,
};

use serde::Serialize;

/// Atomic node counters.
#[derive(Debug, Default)]
pub struct NodeStats {
    started_at: Option<Instant>,
    frames_sent: AtomicU64,
    frames_deferred: AtomicU64,
    track_loads: AtomicU64,
    track_load_nanos: AtomicU64,
    errors: AtomicU64,
}

impl NodeStats {
    /// Create counters and mark the node as started.
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            started_at: Some(Instant::now()),
            ..Self::default()
        })
    }

    /// Record a sent audio frame.
    pub fn frame_sent(&self) {
        self.frames_sent.fetch_add(1, Ordering::Relaxed);
    }

    /// Record a deferred audio frame.
    pub fn frame_deferred(&self) {
        self.frames_deferred.fetch_add(1, Ordering::Relaxed);
    }

    /// Record a completed track load.
    pub fn track_loaded(&self, elapsed: std::time::Duration) {
        self.track_loads.fetch_add(1, Ordering::Relaxed);
        self.track_load_nanos
            .fetch_add(elapsed.as_nanos() as u64, Ordering::Relaxed);
    }

    /// Record an error.
    pub fn error(&self) {
        self.errors.fetch_add(1, Ordering::Relaxed);
    }

    /// Snapshot the counters.
    #[must_use]
    pub fn snapshot(&self, playing_players: usize, total_players: usize) -> StatsSnapshot {
        StatsSnapshot {
            uptime_ms: self
                .started_at
                .map_or(0, |start| start.elapsed().as_millis() as u64),
            playing_players,
            total_players,
            frames_sent: self.frames_sent.load(Ordering::Relaxed),
            frames_deferred: self.frames_deferred.load(Ordering::Relaxed),
            track_loads: self.track_loads.load(Ordering::Relaxed),
            average_track_load_ms: {
                let loads = self.track_loads.load(Ordering::Relaxed);
                if loads == 0 {
                    0.0
                } else {
                    self.track_load_nanos.load(Ordering::Relaxed) as f64
                        / loads as f64
                        / 1_000_000.0
                }
            },
            errors: self.errors.load(Ordering::Relaxed),
        }
    }
}

/// Serializable node statistics.
#[derive(Debug, Clone, Serialize)]
pub struct StatsSnapshot {
    /// Node uptime in milliseconds.
    pub uptime_ms: u64,
    /// Number of actively playing players.
    pub playing_players: usize,
    /// Total number of players.
    pub total_players: usize,
    /// Audio frames sent.
    pub frames_sent: u64,
    /// Audio frames deferred by backpressure.
    pub frames_deferred: u64,
    /// Number of loaded tracks.
    pub track_loads: u64,
    /// Average track-load duration.
    pub average_track_load_ms: f64,
    /// Number of errors.
    pub errors: u64,
}

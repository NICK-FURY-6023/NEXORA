//! Node statistics.

use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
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
    last_cpu: Mutex<Option<CpuSample>>,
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
        let cpu = self.cpu_usage();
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
            memory: memory_usage(),
            cpu,
        }
    }

    /// Sample CPU load against the previous sample.
    fn cpu_usage(&self) -> CpuUsage {
        let cores = std::thread::available_parallelism().map_or(1, |value| value.get() as i32);
        let idle = CpuUsage {
            cores,
            system_load: 0.0,
            lavalink_load: 0.0,
        };
        let Some(sample) = read_cpu_sample() else {
            return idle;
        };
        let mut guard = self
            .last_cpu
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let Some(previous) = guard.replace(sample) else {
            return idle;
        };
        let total = sample.total.saturating_sub(previous.total);
        if total == 0 {
            return idle;
        }
        let idle_delta = sample.idle.saturating_sub(previous.idle);
        let process_delta = sample.process.saturating_sub(previous.process);
        CpuUsage {
            cores,
            system_load: (1.0 - idle_delta as f64 / total as f64).clamp(-1.0, 1.0),
            lavalink_load: (process_delta as f64 / total as f64).clamp(-1.0, 1.0),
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
    /// Memory usage of the node.
    pub memory: MemoryUsage,
    /// CPU usage of the node.
    pub cpu: CpuUsage,
}

/// Frame statistics.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct FrameStats {
    /// Frames sent to Discord.
    pub sent: i64,
    /// Frames that were nulled.
    pub nulled: i64,
    /// Frames that were deficit.
    pub deficit: i64,
}

/// Memory statistics, in bytes.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct MemoryUsage {
    /// Free memory.
    pub free: i64,
    /// Used memory.
    pub used: i64,
    /// Allocated memory.
    pub allocated: i64,
    /// Reservable memory.
    pub reservable: i64,
}

/// CPU statistics.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct CpuUsage {
    /// Number of available cores.
    pub cores: i32,
    /// System load in the `-1.0..=1.0` range.
    #[serde(rename = "systemLoad")]
    pub system_load: f64,
    /// Lavalink load in the `-1.0..=1.0` range.
    #[serde(rename = "lavalinkLoad")]
    pub lavalink_load: f64,
}

/// Lavalink v4 statistics payload.
#[derive(Debug, Clone, Serialize)]
pub struct StatsPayload {
    /// Frame statistics.
    #[serde(rename = "frameStats")]
    pub frame_stats: FrameStats,
    /// Number of players.
    pub players: i32,
    /// Number of playing players.
    #[serde(rename = "playingPlayers")]
    pub playing_players: i32,
    /// Node uptime in milliseconds.
    pub uptime: i64,
    /// Memory statistics.
    pub memory: MemoryUsage,
    /// CPU statistics.
    pub cpu: CpuUsage,
}

impl StatsSnapshot {
    /// Convert the internal snapshot into the v4 wire payload.
    #[must_use]
    pub fn payload(&self) -> StatsPayload {
        StatsPayload {
            frame_stats: FrameStats {
                sent: self.frames_sent as i64,
                nulled: 0,
                deficit: self.frames_deferred as i64,
            },
            players: self.total_players as i32,
            playing_players: self.playing_players as i32,
            uptime: self.uptime_ms as i64,
            memory: self.memory,
            cpu: self.cpu,
        }
    }
}

/// CPU counters sampled from the operating system.
#[derive(Debug, Clone, Copy)]
struct CpuSample {
    /// Total jiffies across all cores.
    total: u64,
    /// Idle jiffies across all cores.
    idle: u64,
    /// Jiffies consumed by this process.
    process: u64,
}

/// Read CPU counters from the Linux proc filesystem.
fn read_cpu_sample() -> Option<CpuSample> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    let line = stat.lines().next()?;
    let mut fields = line.split_whitespace();
    if fields.next()? != "cpu" {
        return None;
    }
    let mut total = 0_u64;
    let mut idle = 0_u64;
    for (index, value) in fields.enumerate() {
        let value: u64 = value.parse().ok()?;
        total = total.saturating_add(value);
        // Fields 3 and 4 are `idle` and `iowait`.
        if index == 3 || index == 4 {
            idle = idle.saturating_add(value);
        }
    }
    Some(CpuSample {
        total,
        idle,
        process: read_process_jiffies()?,
    })
}

/// Read the CPU jiffies consumed by this process.
fn read_process_jiffies() -> Option<u64> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    // The command name may contain spaces, so start after the closing parenthesis.
    let rest = stat.rsplit_once(") ")?.1;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    // `utime` and `stime` are the 14th and 15th fields, index 11 and 12 here.
    let utime: u64 = fields.get(11)?.parse().ok()?;
    let stime: u64 = fields.get(12)?.parse().ok()?;
    Some(utime.saturating_add(stime))
}

/// Read resident and available memory from the Linux proc filesystem.
fn memory_usage() -> MemoryUsage {
    let used = read_kib_field("/proc/self/status", "VmRSS:").unwrap_or(0) * 1024;
    let free = read_kib_field("/proc/meminfo", "MemAvailable:").unwrap_or(0) * 1024;
    MemoryUsage {
        free: free as i64,
        used: used as i64,
        allocated: used as i64,
        reservable: 0,
    }
}

/// Read a kilobyte-valued field from a proc file.
fn read_kib_field(path: &str, key: &str) -> Option<u64> {
    let content = std::fs::read_to_string(path).ok()?;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            return rest.split_whitespace().next()?.parse::<u64>().ok();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_uses_the_v4_field_names() {
        let snapshot = StatsSnapshot {
            uptime_ms: 1_000,
            playing_players: 2,
            total_players: 3,
            frames_sent: 10,
            frames_deferred: 4,
            track_loads: 1,
            average_track_load_ms: 1.0,
            errors: 0,
            memory: MemoryUsage {
                free: 1,
                used: 2,
                allocated: 2,
                reservable: 0,
            },
            cpu: CpuUsage {
                cores: 4,
                system_load: 0.5,
                lavalink_load: 0.25,
            },
        };
        let encoded = serde_json::to_value(snapshot.payload()).expect("payload should serialize");
        assert_eq!(encoded["players"], 3);
        assert_eq!(encoded["playingPlayers"], 2);
        assert_eq!(encoded["uptime"], 1_000);
        assert_eq!(encoded["frameStats"]["sent"], 10);
        assert_eq!(encoded["cpu"]["systemLoad"], 0.5);
        assert_eq!(encoded["cpu"]["lavalinkLoad"], 0.25);
        assert_eq!(encoded["memory"]["used"], 2);
    }
}

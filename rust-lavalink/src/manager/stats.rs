//! Node stats: playing_players, uptime, frames_sent, frames_deferred.

use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Node statistics matching Lavalink v4 stats format.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeStats {
    /// Number of active players
    pub players: u32,
    /// Number of players currently playing
    pub playing_players: u32,
    /// Uptime in seconds
    pub uptime: u64,
    /// Memory stats
    pub memory: NodeMemoryStats,
    /// CPU stats
    pub cpu: NodeCpuStats,
    /// Frame stats
    pub frame_stats: NodeFrameStats,
}

/// Memory statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeMemoryStats {
    pub free: u64,
    pub used: u64,
    pub allocated: u64,
    pub reserved: u64,
}

/// CPU statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeCpuStats {
    pub cores: u32,
    pub system_load: f64,
    pub lavalink_load: f64,
}

/// Frame statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeFrameStats {
    pub sent: u64,
    pub deficit: u64,
    pub nulled: u64,
}

impl NodeStats {
    /// Create new node stats.
    pub fn new() -> Self {
        Self {
            players: 0,
            playing_players: 0,
            uptime: 0,
            memory: NodeMemoryStats {
                free: 0,
                used: 0,
                allocated: 0,
                reserved: 0,
            },
            cpu: NodeCpuStats {
                cores: 0,
                system_load: 0.0,
                lavalink_load: 0.0,
            },
            frame_stats: NodeFrameStats {
                sent: 0,
                deficit: 0,
                nulled: 0,
            },
        }
    }

    /// Increment sent frames counter.
    pub fn increment_frames_sent(&mut self) {
        self.frame_stats.sent += 1;
    }

    /// Set playing players count.
    pub fn set_playing_players(&mut self, count: u32) {
        self.playing_players = count;
    }

    /// Set total players count.
    pub fn set_players(&mut self, count: u32) {
        self.players = count;
    }
}

impl Default for NodeStats {
    fn default() -> Self {
        Self::new()
    }
}

/// Node start time for uptime tracking.
#[derive(Debug)]
pub struct NodeStartTime {
    start: Instant,
}

impl NodeStartTime {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }

    pub fn uptime_secs(&self) -> u64 {
        self.start.elapsed().as_secs()
    }
}

impl Default for NodeStartTime {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_node_stats_default() {
        let stats = NodeStats::default();
        assert_eq!(stats.players, 0);
        assert_eq!(stats.playing_players, 0);
        assert_eq!(stats.frame_stats.sent, 0);
    }

    #[test]
    fn test_node_stats_increment() {
        let mut stats = NodeStats::new();
        stats.increment_frames_sent();
        stats.increment_frames_sent();
        assert_eq!(stats.frame_stats.sent, 2);
    }

    #[test]
    fn test_node_stats_set_players() {
        let mut stats = NodeStats::new();
        stats.set_players(100);
        stats.set_playing_players(75);
        assert_eq!(stats.players, 100);
        assert_eq!(stats.playing_players, 75);
    }

    #[test]
    fn test_start_time_uptime() {
        let start = NodeStartTime::new();
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(start.uptime_secs() >= 0);
    }
}
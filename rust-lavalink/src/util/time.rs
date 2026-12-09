//! Time utilities for position tracking and timing.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Track playback position with pause support.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionTracker {
    /// Position when last paused/stopped (in ms)
    base_position: u64,
    /// Timestamp when playback started/resumed
    start_time: Option<Instant>,
    /// Whether currently playing
    playing: bool,
}

impl PositionTracker {
    /// Create a new position tracker at position 0.
    pub fn new() -> Self {
        Self {
            base_position: 0,
            start_time: None,
            playing: false,
        }
    }

    /// Create a position tracker starting at a given position.
    pub fn at(position_ms: u64) -> Self {
        Self {
            base_position: position_ms,
            start_time: None,
            playing: false,
        }
    }

    /// Start playback from current base position.
    pub fn start(&mut self) {
        self.start_time = Some(Instant::now());
        self.playing = true;
    }

    /// Pause playback and update base position.
    pub fn pause(&mut self) -> u64 {
        if let Some(start) = self.start_time.take() {
            self.base_position += start.elapsed().as_millis() as u64;
        }
        self.playing = false;
        self.base_position
    }

    /// Resume playback from current base position.
    pub fn resume(&mut self) {
        self.start_time = Some(Instant::now());
        self.playing = true;
    }

    /// Seek to a new position.
    pub fn seek(&mut self, position_ms: u64) {
        self.base_position = position_ms;
        self.start_time = Some(Instant::now());
        self.playing = true;
    }

    /// Get current position in milliseconds.
    pub fn position(&self) -> u64 {
        if self.playing {
            if let Some(start) = self.start_time {
                self.base_position + start.elapsed().as_millis() as u64
            } else {
                self.base_position
            }
        } else {
            self.base_position
        }
    }

    /// Whether playback is currently active.
    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Reset to position 0 and stop.
    pub fn reset(&mut self) {
        self.base_position = 0;
        self.start_time = None;
        self.playing = false;
    }
}

impl Default for PositionTracker {
    fn default() -> Self {
        Self::new()
    }
}

/// Frame timing utility for 50 packets/sec (20ms per frame).
#[derive(Debug, Clone)]
pub struct FrameTimer {
    /// Interval between frames
    interval: Duration,
    /// Next frame deadline
    next_deadline: Instant,
}

impl FrameTimer {
    /// Create a new frame timer for 50 fps (20ms per frame).
    pub fn new() -> Self {
        Self {
            interval: Duration::from_millis(20),
            next_deadline: Instant::now(),
        }
    }

    /// Create a frame timer with custom interval.
    pub fn with_interval(interval: Duration) -> Self {
        Self {
            interval,
            next_deadline: Instant::now(),
        }
    }

    /// Wait until the next frame is due.
    pub fn tick(&mut self) {
        let now = Instant::now();
        if now < self.next_deadline {
            std::thread::sleep(self.next_deadline - now);
        }
        self.next_deadline += self.interval;
        while self.next_deadline < Instant::now() {
            self.next_deadline += self.interval;
        }
    }

    /// Get the interval duration.
    pub fn interval(&self) -> Duration {
        self.interval
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_position_tracker() {
        let mut tracker = PositionTracker::new();
        assert_eq!(tracker.position(), 0);
        assert!(!tracker.is_playing());

        tracker.start();
        assert!(tracker.is_playing());

        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(tracker.position() >= 100);

        let paused = tracker.pause();
        assert!(paused >= 100);
        assert!(!tracker.is_playing());

        tracker.resume();
        assert!(tracker.is_playing());

        tracker.seek(5000);
        assert_eq!(tracker.position(), 5000);
    }

    #[test]
    fn test_frame_timer() {
        let mut timer = FrameTimer::new();
        assert_eq!(timer.interval(), Duration::from_millis(20));

        let start = Instant::now();
        timer.tick();
        let elapsed = start.elapsed();
        assert!(elapsed < Duration::from_millis(100));
    }

    #[test]
    fn test_unix_timestamp() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        assert!(now > 1_000_000_000_000);
    }
}
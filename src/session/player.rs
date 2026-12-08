//! Per-guild player state.

use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

use super::{filters::Filters, track::Track};

/// Discord voice connection state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceState {
    /// Discord voice channel identifier.
    pub channel_id: u64,
    /// Discord voice session identifier.
    pub session_id: String,
    /// Voice connection token.
    pub token: String,
    /// Voice server endpoint.
    pub endpoint: String,
    /// Discord user identifier used by the voice gateway.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    /// Whether the bot is muted.
    #[serde(default)]
    pub self_mute: bool,
    /// Whether the bot is deafened.
    #[serde(default)]
    pub self_deaf: bool,
}

/// Public player state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerState {
    /// Current track, if any.
    pub track: Option<Track>,
    /// Current playback volume.
    pub volume: u16,
    /// Current position in milliseconds.
    pub position: u64,
    /// Whether playback is paused.
    pub paused: bool,
    /// Whether a voice connection is active.
    pub connected: bool,
    /// Current filters.
    pub filters: Filters,
}

/// Internal player state.
#[derive(Debug)]
pub struct Player {
    /// Discord guild identifier.
    pub guild_id: u64,
    /// Current track.
    pub track: Option<Track>,
    /// Queued tracks.
    pub queue: VecDeque<Track>,
    /// Current volume, 0-1000.
    pub volume: u16,
    /// Current position in milliseconds.
    pub position: u64,
    /// Whether playback is paused.
    pub paused: bool,
    /// Whether a voice connection is active.
    pub connected: bool,
    /// Active filters.
    pub filters: Filters,
    /// Voice state, if connected.
    pub voice: Option<VoiceState>,
    /// Timestamp of the last position update.
    pub position_updated_at: Instant,
    /// Whether the player is currently playing.
    pub playing: AtomicBool,
    /// Monotonic generation used to cancel stale playback tasks.
    pub generation: AtomicU64,
    /// Voice RTP source identifier.
    pub ssrc: u32,
}

impl Player {
    /// Create a player.
    #[must_use]
    pub fn new(guild_id: u64, default_volume: u16) -> Self {
        Self {
            guild_id,
            track: None,
            queue: VecDeque::new(),
            volume: default_volume,
            position: 0,
            paused: false,
            connected: false,
            filters: Filters::default(),
            voice: None,
            position_updated_at: Instant::now(),
            playing: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            ssrc: rand::random::<u32>(),
        }
    }

    /// Update the stored position to account for elapsed playback time.
    pub fn refresh_position(&mut self) {
        if self.playing.load(Ordering::Acquire) && !self.paused {
            let elapsed = self.position_updated_at.elapsed();
            self.position = self.position.saturating_add(elapsed.as_millis() as u64);
        }
        self.position_updated_at = Instant::now();
    }

    /// Set the current playback position.
    pub fn seek(&mut self, position: u64) {
        self.position = position;
        self.position_updated_at = Instant::now();
    }

    /// Set the paused state and reset the position clock.
    pub fn set_paused(&mut self, paused: bool) {
        self.refresh_position();
        self.paused = paused;
        self.playing
            .store(!paused && self.track.is_some(), Ordering::Release);
    }

    /// Mark the player as playing or stopped.
    pub fn set_playing(&self, playing: bool) {
        self.playing.store(playing, Ordering::Release);
    }

    /// Increment and return the playback generation.
    pub fn next_generation(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// Snapshot the public player state.
    #[must_use]
    pub fn state(&self) -> PlayerState {
        PlayerState {
            track: self.track.clone(),
            volume: self.volume,
            position: self.position,
            paused: self.paused,
            connected: self.connected,
            filters: self.filters.clone(),
        }
    }
}

/// Shared player handle.
pub type SharedPlayer = Arc<parking_lot::Mutex<Player>>;

/// A duration represented in milliseconds.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Milliseconds(pub u64);

impl From<Duration> for Milliseconds {
    fn from(duration: Duration) -> Self {
        Self(duration.as_millis() as u64)
    }
}


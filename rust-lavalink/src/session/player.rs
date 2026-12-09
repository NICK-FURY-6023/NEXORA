//! Player state: guild_id, voice_state, volume, filters, track, position, paused.

use crate::audio::filters::FilterChain;
use crate::error::{LavalinkError, Result};
use crate::session::track::Track;
use crate::util::time::PositionTracker;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;

/// Voice state for a player connection to Discord.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceState {
    /// Voice channel ID
    pub channel_id: Option<String>,
    /// Whether self is muted
    pub self_mute: bool,
    /// Whether self is deafened
    pub self_deaf: bool,
    /// Whether self video is enabled
    pub self_video: bool,
    /// Whether to suppress
    pub suppress: bool,
    /// Session ID from Discord voice
    pub session_id: Option<String>,
    /// Voice token
    pub token: Option<String>,
    /// Endpoint port
    pub endpoint_port: Option<u16>,
    /// Connected flag
    pub connected: bool,
}

impl Default for VoiceState {
    fn default() -> Self {
        Self {
            channel_id: None,
            self_mute: false,
            self_deaf: false,
            self_video: false,
            suppress: false,
            session_id: None,
            token: None,
            endpoint_port: None,
            connected: false,
        }
    }
}

/// Player filter configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlayerFilters {
    /// Equalizer bands
    #[serde(default)]
    pub equalizer: Vec<EqualizerBand>,
    /// Timescale settings
    #[serde(default)]
    pub timescale: Option<Timescale>,
    /// Tremolo settings
    #[serde(default)]
    pub tremolo: Option<Tremolo>,
    /// Vibrato settings
    #[serde(default)]
    pub vibrato: Option<Vibrato>,
    /// Rotation settings
    #[serde(default)]
    pub rotation: Option<Rotation>,
    /// Channel mix settings
    #[serde(default)]
    pub channel_mix: Option<ChannelMix>,
    /// Low pass filter
    #[serde(default)]
    pub low_pass: Option<LowPass>,
    /// Distortion settings
    #[serde(default)]
    pub distortion: Option<Distortion>,
    /// Compression settings
    #[serde(default)]
    pub compression: Option<Compression>,
}

/// Equalizer band configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EqualizerBand {
    pub band: u32,
    pub gain: f32,
}

/// Timescale settings (speed, pitch, rate).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Timescale {
    pub speed: f32,
    pub pitch: f32,
    pub rate: f32,
}

/// Tremolo settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tremolo {
    pub frequency: f32,
    pub depth: f32,
}

/// Vibrato settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vibrato {
    pub frequency: f32,
    pub depth: f32,
}

/// Rotation settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rotation {
    pub frequency_hz: f32,
}

/// Channel mix settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelMix {
    pub left_to_left: f32,
    pub left_to_right: f32,
    pub right_to_left: f32,
    pub right_to_right: f32,
}

/// Low pass filter settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LowPass {
    pub smoothing: f32,
}

/// Distortion settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Distortion {
    pub distortion: f32,
    pub dry_wet: f32,
}

/// Compression settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Compression {
    pub threshold: f32,
    pub makeup_gain: f32,
    pub attack: f32,
    pub release: f32,
    pub ratio: f32,
    pub knee: f32,
}

/// Player state.
#[derive(Debug)]
pub struct Player {
    /// Guild ID
    pub guild_id: String,
    /// Voice state
    pub voice_state: Arc<RwLock<VoiceState>>,
    /// Volume (0-1000)
    pub volume: AtomicU64,
    /// Filters
    pub filters: Arc<RwLock<PlayerFilters>>,
    /// Current track
    pub track: Arc<RwLock<Option<Track>>>,
    /// Position tracker
    pub position: Arc<RwLock<PositionTracker>>,
    /// Whether paused
    pub paused: Arc<RwLock<bool>>,
    /// Whether playing
    pub playing: Arc<RwLock<bool>>,
    /// Filter chain
    pub filter_chain: Arc<RwLock<Option<FilterChain>>>,
    /// Voice server endpoint
    pub endpoint: Arc<RwLock<Option<String>>>,
}

impl Player {
    /// Create a new player for a guild.
    pub fn new(guild_id: String) -> Self {
        Self {
            guild_id,
            voice_state: Arc::new(RwLock::new(VoiceState::default())),
            volume: AtomicU64::new(100),
            filters: Arc::new(RwLock::new(PlayerFilters::default())),
            track: Arc::new(RwLock::new(None)),
            position: Arc::new(RwLock::new(PositionTracker::new())),
            paused: Arc::new(RwLock::new(false)),
            playing: Arc::new(RwLock::new(false)),
            filter_chain: Arc::new(RwLock::new(None)),
            endpoint: Arc::new(RwLock::new(None)),
        }
    }

    /// Get the current volume.
    pub fn volume(&self) -> u64 {
        self.volume.load(Ordering::Relaxed)
    }

    /// Set the volume.
    pub fn set_volume(&self, volume: u64) {
        self.volume.store(volume.min(1000), Ordering::Relaxed);
    }

    /// Check if the player is playing.
    pub fn is_playing(&self) -> bool {
        match self.playing.try_read() {
            Ok(guard) => *guard,
            Err(_) => false,
        }
    }

    /// Check if the player is paused.
    pub fn is_paused(&self) -> bool {
        match self.paused.try_read() {
            Ok(guard) => *guard,
            Err(_) => false,
        }
    }

    /// Get current position in milliseconds.
    pub async fn position(&self) -> u64 {
        self.position.read().await.position()
    }

    /// Get the current track.
    pub async fn current_track(&self) -> Option<Track> {
        self.track.read().await.clone()
    }

    /// Set the current track.
    pub async fn set_track(&self, track: Option<Track>) {
        let is_some = track.is_some();
        *self.track.write().await = track;
        if is_some {
            self.position.write().await.reset();
            *self.playing.write().await = true;
            *self.paused.write().await = false;
        } else {
            *self.playing.write().await = false;
            *self.paused.write().await = false;
        }
    }

    /// Pause playback.
    pub async fn pause(&self) -> Result<()> {
        if !*self.playing.read().await {
            return Err(LavalinkError::InvalidInput(
                "Player is not playing".to_string(),
            ));
        }
        self.position.write().await.pause();
        *self.paused.write().await = true;
        *self.playing.write().await = false;
        Ok(())
    }

    /// Resume playback.
    pub async fn resume(&self) -> Result<()> {
        if !*self.paused.read().await {
            return Err(LavalinkError::InvalidInput(
                "Player is not paused".to_string(),
            ));
        }
        self.position.write().await.resume();
        *self.paused.write().await = false;
        *self.playing.write().await = true;
        Ok(())
    }

    /// Stop playback.
    pub async fn stop(&self) -> Result<()> {
        self.position.write().await.reset();
        *self.paused.write().await = false;
        *self.playing.write().await = false;
        self.set_track(None).await;
        Ok(())
    }

    /// Destroy the player and clean up resources.
    pub async fn destroy(&self) -> Result<()> {
        self.stop().await?;
        self.voice_state.write().await.connected = false;
        Ok(())
    }

    /// Connect to a voice channel.
    pub async fn connect(&self, voice_state: VoiceState) -> Result<()> {
        *self.voice_state.write().await = voice_state;
        self.voice_state.write().await.connected = true;
        Ok(())
    }

    /// Disconnect from voice channel.
    pub async fn disconnect(&self) -> Result<()> {
        let mut vs = self.voice_state.write().await;
        vs.connected = false;
        vs.channel_id = None;
        vs.session_id = None;
        vs.token = None;
        vs.endpoint_port = None;
        Ok(())
    }

    /// Seek to a position.
    pub async fn seek(&self, position_ms: u64) -> Result<()> {
        self.position.write().await.seek(position_ms);
        Ok(())
    }

    /// Get player stats.
    pub async fn stats(&self) -> PlayerStats {
        PlayerStats {
            guild_id: self.guild_id.clone(),
            playing: self.is_playing(),
            paused: self.is_paused(),
            position: self.position().await,
            volume: self.volume(),
            connected: self.voice_state.read().await.connected,
        }
    }
}

/// Player statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerStats {
    pub guild_id: String,
    pub playing: bool,
    pub paused: bool,
    pub position: u64,
    pub volume: u64,
    pub connected: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_player_create() {
        let player = Player::new("guild123".to_string());
        assert_eq!(player.guild_id, "guild123");
        assert_eq!(player.volume(), 100);
        assert!(!player.is_playing());
        assert!(!player.is_paused());
    }

    #[tokio::test]
    async fn test_player_volume() {
        let player = Player::new("guild123".to_string());
        player.set_volume(150);
        assert_eq!(player.volume(), 150);

        player.set_volume(2000); // Should clamp to 1000
        assert_eq!(player.volume(), 1000);
    }

    #[tokio::test]
    async fn test_player_pause_resume() {
        let player = Player::new("guild123".to_string());
        player.set_track(Some(Track::new(
            "encoded".to_string(),
            "https://example.com/song".to_string(),
            "Author".to_string(),
            "Title".to_string(),
            300000,
            "youtube".to_string(),
        ))).await;

        player.position.write().await.start();
        player.pause().await.unwrap();
        assert!(player.is_paused());
        assert!(!player.is_playing());

        player.resume().await.unwrap();
        assert!(!player.is_paused());
        assert!(player.is_playing());
    }

    #[tokio::test]
    async fn test_player_connect_disconnect() {
        let player = Player::new("guild123".to_string());
        let voice_state = VoiceState {
            channel_id: Some("channel456".to_string()),
            ..Default::default()
        };

        player.connect(voice_state).await.unwrap();
        assert!(player.voice_state.read().await.connected);

        player.disconnect().await.unwrap();
        assert!(!player.voice_state.read().await.connected);
    }

    #[tokio::test]
    async fn test_player_seek() {
        let player = Player::new("guild123".to_string());
        player.seek(5000).await.unwrap();
        assert_eq!(player.position().await, 5000);
    }

    #[tokio::test]
    async fn test_player_stats() {
        let player = Player::new("guild123".to_string());
        let stats = player.stats().await;
        assert_eq!(stats.guild_id, "guild123");
        assert!(!stats.playing);
        assert!(!stats.paused);
        assert_eq!(stats.position, 0);
        assert_eq!(stats.volume, 100);
        assert!(!stats.connected);
    }
}
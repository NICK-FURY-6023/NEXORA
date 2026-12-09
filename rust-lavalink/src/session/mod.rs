//! Session management module.
//!
//! Session-based player grouping. Each guild gets an isolated player session.

pub mod player;
pub mod track;

pub use player::Player;
pub use player::PlayerStats;
pub use player::PlayerFilters;
pub use player::VoiceState;
pub use player::EqualizerBand;
pub use player::Timescale;
pub use player::Tremolo;
pub use player::Vibrato;
pub use player::Rotation;
pub use player::ChannelMix;
pub use player::LowPass;
pub use player::Distortion;
pub use player::Compression;
pub use track::Track;
pub use track::LoadResult;
pub use track::LoadType;
pub use track::PlaylistInfo;

use crate::error::{LavalinkError, Result};
use crate::util::crypto::now_ms;
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;

/// Session configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionConfig {
    pub default_id: String,
    pub timeout_seconds: u64,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            default_id: "main".to_string(),
            timeout_seconds: 30,
        }
    }
}

/// A session groups players together.
#[derive(Debug)]
pub struct SessionInner {
    id: String,
    created_at: u64,
    last_accessed: AtomicU64,
    players: DashMap<String, Arc<RwLock<Player>>>,
    timeout_seconds: u64,
}

impl SessionInner {
    fn new(id: String, timeout_seconds: u64) -> Self {
        let now = now_ms();
        Self {
            id,
            created_at: now,
            last_accessed: AtomicU64::new(now),
            players: DashMap::new(),
            timeout_seconds,
        }
    }

    fn touch(&self) {
        self.last_accessed
            .store(now_ms(), Ordering::Relaxed);
    }

    fn is_expired(&self) -> bool {
        let now = now_ms();
        let last = self.last_accessed.load(Ordering::Relaxed);
        now.saturating_sub(last) > (self.timeout_seconds * 1000)
    }
}

/// Session statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionStats {
    pub session_id: String,
    pub player_count: usize,
    pub playing_count: usize,
    pub created_at: u64,
}

/// Session manager: creates, gets, and destroys sessions.
#[derive(Debug, Clone)]
pub struct SessionManager {
    sessions: Arc<DashMap<String, Arc<RwLock<SessionInner>>>>,
    config: SessionConfig,
}

impl SessionManager {
    /// Create a new session manager.
    pub async fn new(config: &SessionConfig) -> Result<Self> {
        Ok(Self {
            sessions: Arc::new(DashMap::new()),
            config: config.clone(),
        })
    }

    /// Get or create a session.
    pub async fn get_or_create(&self, session_id: &str) -> Result<Arc<RwLock<SessionInner>>> {
        if let Some(session) = self.sessions.get(session_id) {
            session.read().await.touch();
            return Ok(session.clone());
        }

        let session = Arc::new(RwLock::new(SessionInner::new(
            session_id.to_string(),
            self.config.timeout_seconds,
        )));
        self.sessions.insert(session_id.to_string(), session.clone());
        Ok(session)
    }

    /// Get a session by ID.
    pub async fn get(&self, session_id: &str) -> Result<Arc<RwLock<SessionInner>>> {
        self.sessions
            .get(session_id)
            .map(|s| {
                let s_clone = s.clone();
                tokio::spawn(async move {
                    s_clone.read().await.touch();
                });
                s.clone()
            })
            .ok_or_else(|| LavalinkError::SessionNotFound(session_id.to_string()))
    }

    /// Destroy a session and all its players.
    pub async fn destroy(&self, session_id: &str) -> Result<()> {
        if let Some((_, session)) = self.sessions.remove(session_id) {
            let session = session.read().await;
            for player_entry in session.players.iter() {
                let player = player_entry.value();
                let mut p = player.write().await;
                p.destroy().await?;
            }
        }
        Ok(())
    }

    /// Get or create a player within a session.
    pub async fn get_or_create_player(
        &self,
        session_id: &str,
        guild_id: &str,
    ) -> Result<Arc<RwLock<Player>>> {
        let session = self.get_or_create(session_id).await?;

        let existing = {
            let session_guard = session.read().await;
            session_guard.players.get(guild_id).map(|p| p.clone())
        };
        if let Some(player) = existing {
            return Ok(player);
        }

        let player = Arc::new(RwLock::new(Player::new(guild_id.to_string())));
        session.write().await.players.insert(guild_id.to_string(), player.clone());
        Ok(player)
    }

    /// Get a player by session and guild ID.
    pub async fn get_player(
        &self,
        session_id: &str,
        guild_id: &str,
    ) -> Result<Arc<RwLock<Player>>> {
        let session = self.get(session_id).await?;
        let player_clone = {
            let guard = session.read().await;
            guard.players.get(guild_id).map(|p| p.clone())
        };
        player_clone.ok_or_else(|| LavalinkError::PlayerNotFound(guild_id.to_string()))
    }

    /// Destroy a player.
    pub async fn destroy_player(
        &self,
        session_id: &str,
        guild_id: &str,
    ) -> Result<()> {
        let session = self.get(session_id).await?;
        if let Some((_, player)) = session.write().await.players.remove(guild_id) {
            let mut p = player.write().await;
            p.destroy().await?;
        }
        Ok(())
    }

    /// List all players in a session.
    pub async fn list_players(
        &self,
        session_id: &str,
    ) -> Result<Vec<Arc<RwLock<Player>>>> {
        let session = self.get(session_id).await?;
        let session_guard = session.read().await;
        Ok(session_guard
            .players
            .iter()
            .map(|p| p.value().clone())
            .collect())
    }

    /// Get session stats.
    pub async fn session_stats(&self, session_id: &str) -> Result<SessionStats> {
        let session = self.get(session_id).await?;
        let s = session.read().await;
        let players: Vec<_> = s.players.iter().map(|p| p.value().clone()).collect();
        let mut playing = 0;
        for p in players {
            if p.read().await.is_playing() {
                playing += 1;
            }
        }

        Ok(SessionStats {
            session_id: s.id.clone(),
            player_count: s.players.len(),
            playing_count: playing,
            created_at: s.created_at,
        })
    }

    /// Clean up expired sessions.
    pub async fn cleanup_expired(&self) {
        let mut expired = Vec::new();
        for entry in self.sessions.iter() {
            if entry.value().read().await.is_expired() {
                expired.push(entry.key().clone());
            }
        }

        for session_id in expired {
            let _ = self.destroy(&session_id).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_session_create_and_get() {
        let config = SessionConfig::default();
        let manager = SessionManager::new(&config).await.unwrap();

        let session = manager.get_or_create("test-session").await.unwrap();
        assert_eq!(session.read().await.id, "test-session");

        let session2 = manager.get("test-session").await.unwrap();
        assert_eq!(session2.read().await.id, "test-session");
        assert!(std::sync::Arc::ptr_eq(&session, &session2));
    }

    #[tokio::test]
    async fn test_player_create_in_session() {
        let config = SessionConfig::default();
        let manager = SessionManager::new(&config).await.unwrap();

        let player = manager
            .get_or_create_player("test-session", "guild123")
            .await
            .unwrap();
        assert_eq!(player.read().await.guild_id, "guild123");

        // Getting again should return same player
        let player2 = manager
            .get_player("test-session", "guild123")
            .await
            .unwrap();
        assert!(std::sync::Arc::ptr_eq(&player, &player2));
    }

    #[tokio::test]
    async fn test_session_not_found() {
        let config = SessionConfig::default();
        let manager = SessionManager::new(&config).await.unwrap();

        let result = manager.get("nonexistent").await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_player_not_found() {
        let config = SessionConfig::default();
        let manager = SessionManager::new(&config).await.unwrap();

        manager.get_or_create("test-session").await.unwrap();
        let result = manager.get_player("test-session", "nonexistent").await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_session_stats() {
        let config = SessionConfig::default();
        let manager = SessionManager::new(&config).await.unwrap();

        manager
            .get_or_create_player("test-session", "guild1")
            .await
            .unwrap();
        manager
            .get_or_create_player("test-session", "guild2")
            .await
            .unwrap();

        let stats = manager.session_stats("test-session").await.unwrap();
        assert_eq!(stats.player_count, 2);
        assert_eq!(stats.playing_count, 0);
    }
}
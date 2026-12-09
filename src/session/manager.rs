//! Session registry and lifecycle management.

use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

use dashmap::DashMap;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

use super::{
    filters::Filters,
    player::{Player, PlayerState},
    track::Track,
};

/// A logical Lavalink session.
#[derive(Debug)]
pub struct Session {
    /// Session identifier.
    pub id: String,
    /// Players in this session.
    pub players: DashMap<u64, Arc<parking_lot::Mutex<Player>>>,
    /// Whether clients may resume this session.
    resuming: AtomicBool,
    /// Resume timeout.
    timeout_ms: AtomicU64,
    /// Last time this session was active.
    pub last_active: RwLock<Instant>,
    /// Number of connected WebSocket clients.
    pub websocket_connections: AtomicU64,
}

impl Session {
    /// Create a session.
    #[must_use]
    pub fn new(id: impl Into<String>, timeout: Duration) -> Self {
        Self {
            id: id.into(),
            players: DashMap::new(),
            resuming: AtomicBool::new(false),
            timeout_ms: AtomicU64::new(timeout.as_millis() as u64),
            last_active: RwLock::new(Instant::now()),
            websocket_connections: AtomicU64::new(0),
        }
    }

    /// Mark the session as recently active.
    pub fn touch(&self) {
        *self.last_active.write() = Instant::now();
    }

    /// Enable or disable resumption.
    pub fn set_resuming(&self, resuming: bool) {
        self.resuming.store(resuming, Ordering::Release);
        self.touch();
    }

    /// Whether clients may resume this session.
    #[must_use]
    pub fn is_resuming(&self) -> bool {
        self.resuming.load(Ordering::Acquire)
    }

    /// Set the resume timeout.
    pub fn set_timeout(&self, timeout: Duration) {
        self.timeout_ms
            .store(timeout.as_millis() as u64, Ordering::Release);
        self.touch();
    }

    /// Current resume timeout.
    #[must_use]
    pub fn timeout(&self) -> Duration {
        Duration::from_millis(self.timeout_ms.load(Ordering::Acquire))
    }

    /// Whether the session has exceeded its resume timeout.
    #[must_use]
    pub fn is_expired(&self) -> bool {
        self.is_resuming()
            && self.websocket_connections.load(Ordering::Acquire) == 0
            && self.last_active.read().elapsed() >= self.timeout()
    }

    /// Public state of all players.
    #[must_use]
    pub fn player_states(&self) -> Vec<PlayerState> {
        self.players
            .iter()
            .map(|entry| entry.value().lock().state())
            .collect()
    }
}

/// Serializable session snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSnapshot {
    /// Session identifier.
    pub id: String,
    /// Whether the session can be resumed.
    pub resuming: bool,
    /// Session timeout in milliseconds.
    pub timeout_ms: u64,
    /// Player states.
    pub players: Vec<SessionPlayerSnapshot>,
}

/// Serializable player snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionPlayerSnapshot {
    /// Guild identifier.
    pub guild_id: u64,
    /// Current track.
    pub track: Option<Track>,
    /// Volume.
    pub volume: u16,
    /// Position in milliseconds.
    pub position: u64,
    /// Paused state.
    pub paused: bool,
    /// Connected state.
    pub connected: bool,
    /// Filters.
    pub filters: Filters,
}

/// Thread-safe session manager.
#[derive(Debug)]
pub struct SessionManager {
    sessions: DashMap<String, Arc<Session>>,
    default_timeout: Duration,
    default_volume: u16,
}

impl SessionManager {
    /// Create a session manager.
    #[must_use]
    pub fn new(default_timeout: Duration, default_volume: u16) -> Self {
        Self {
            sessions: DashMap::new(),
            default_timeout,
            default_volume,
        }
    }

    /// Get or create a session.
    pub fn get_or_create(&self, id: &str) -> Arc<Session> {
        if let Some(session) = self.sessions.get(id) {
            session.touch();
            return Arc::clone(session.value());
        }
        let session = Arc::new(Session::new(id, self.default_timeout));
        let inserted = self.sessions.entry(id.to_owned()).or_insert(session);
        inserted.touch();
        Arc::clone(inserted.value())
    }

    /// Get an existing session.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<Arc<Session>> {
        self.sessions.get(id).map(|entry| Arc::clone(entry.value()))
    }

    /// Remove a session and all its players.
    pub fn destroy(&self, id: &str) -> bool {
        self.sessions.remove(id).is_some()
    }

    /// Remove expired resumable sessions and return their identifiers.
    pub fn remove_expired(&self) -> Vec<String> {
        let expired = self
            .sessions
            .iter()
            .filter(|entry| entry.value().is_expired())
            .map(|entry| entry.key().clone())
            .collect::<Vec<_>>();
        for id in &expired {
            self.sessions.remove(id);
        }
        expired
    }

    /// List players belonging to expired resumable sessions.
    #[must_use]
    pub fn expired_players(&self) -> Vec<(String, u64)> {
        self.sessions
            .iter()
            .filter(|entry| entry.value().is_expired())
            .flat_map(|entry| {
                entry
                    .value()
                    .players
                    .iter()
                    .map(|player| (entry.key().clone(), *player.key()))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// Number of active sessions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.sessions.len()
    }

    /// Whether no sessions exist.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }

    /// Get or create a player.
    pub fn get_or_create_player(
        &self,
        session_id: &str,
        guild_id: u64,
    ) -> Arc<parking_lot::Mutex<Player>> {
        let session = self.get_or_create(session_id);
        if let Some(player) = session.players.get(&guild_id) {
            return Arc::clone(player.value());
        }
        let player = Arc::new(parking_lot::Mutex::new(Player::new(
            guild_id,
            self.default_volume,
        )));
        let inserted = session.players.entry(guild_id).or_insert(player);
        Arc::clone(inserted.value())
    }

    /// Get an existing player.
    #[must_use]
    pub fn get_player(
        &self,
        session_id: &str,
        guild_id: u64,
    ) -> Option<Arc<parking_lot::Mutex<Player>>> {
        self.sessions
            .get(session_id)?
            .players
            .get(&guild_id)
            .map(|entry| Arc::clone(entry.value()))
    }

    /// Remove a player.
    pub fn remove_player(&self, session_id: &str, guild_id: u64) -> bool {
        self.sessions
            .get(session_id)
            .is_some_and(|session| session.players.remove(&guild_id).is_some())
    }

    /// Total player count across all sessions.
    #[must_use]
    pub fn player_count(&self) -> usize {
        self.sessions
            .iter()
            .map(|entry| entry.value().players.len())
            .sum()
    }

    /// Number of players that are actively playing a track.
    #[must_use]
    pub fn playing_player_count(&self) -> usize {
        let mut count = 0;
        for entry in self.sessions.iter() {
            for player in entry.value().players.iter() {
                let player = player.value().lock();
                if player.playing.load(Ordering::Acquire) && !player.paused {
                    count += 1;
                }
            }
        }
        count
    }

    /// Snapshot all sessions.
    #[must_use]
    pub fn snapshots(&self) -> HashMap<String, SessionSnapshot> {
        self.sessions
            .iter()
            .map(|entry| {
                let session = entry.value();
                let players = session
                    .players
                    .iter()
                    .map(|player| {
                        let player = player.value().lock();
                        SessionPlayerSnapshot {
                            guild_id: player.guild_id,
                            track: player.track.clone(),
                            volume: player.volume,
                            position: player.position,
                            paused: player.paused,
                            connected: player.connected,
                            filters: player.filters.clone(),
                        }
                    })
                    .collect();
                (
                    entry.key().clone(),
                    SessionSnapshot {
                        id: session.id.clone(),
                        resuming: session.is_resuming(),
                        timeout_ms: session.timeout().as_millis() as u64,
                        players,
                    },
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_is_isolated_per_guild() {
        let manager = SessionManager::new(Duration::from_secs(30), 100);
        let first = manager.get_or_create_player("main", 1);
        let second = manager.get_or_create_player("main", 2);
        first.lock().volume = 25;
        assert_eq!(second.lock().volume, 100);
        assert_eq!(manager.player_count(), 2);
    }

    #[test]
    fn expired_session_is_removed() {
        let manager = SessionManager::new(Duration::from_millis(1), 100);
        let session = manager.get_or_create("resume");
        session.set_resuming(true);
        std::thread::sleep(Duration::from_millis(3));
        assert_eq!(manager.remove_expired(), vec!["resume".to_owned()]);
    }
}

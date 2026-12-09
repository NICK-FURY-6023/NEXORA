//! Global player registry.

use crate::error::{LavalinkError, Result};
use dashmap::DashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Global player registry - tracks all players across all sessions.
pub struct PlayerRegistry {
    players: Arc<DashMap<String, Arc<RwLock<crate::session::Player>>>>,
}

impl PlayerRegistry {
    /// Create a new player registry.
    pub fn new() -> Self {
        Self {
            players: Arc::new(DashMap::new()),
        }
    }

    /// Register a player.
    pub fn register(&self, guild_id: String, player: Arc<RwLock<crate::session::Player>>) {
        self.players.insert(guild_id, player);
    }

    /// Get a player by guild ID.
    pub fn get(&self, guild_id: &str) -> Option<Arc<RwLock<crate::session::Player>>> {
        self.players.get(guild_id).map(|p| p.clone())
    }

    /// Remove a player.
    pub fn remove(&self, guild_id: &str) -> Option<Arc<RwLock<crate::session::Player>>> {
        self.players.remove(guild_id).map(|(_, p)| p)
    }

    /// Get total player count.
    pub fn count(&self) -> usize {
        self.players.len()
    }

    /// Get all guild IDs.
    pub fn guild_ids(&self) -> Vec<String> {
        self.players.iter().map(|p| p.key().clone()).collect()
    }
}

impl Default for PlayerRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_player_registry() {
        let registry = PlayerRegistry::new();
        assert_eq!(registry.count(), 0);

        let player = Arc::new(tokio::sync::RwLock::new(
            crate::session::Player::new("guild1".to_string()),
        ));
        registry.register("guild1".to_string(), player.clone());

        assert_eq!(registry.count(), 1);
        assert!(registry.get("guild1").is_some());
        assert!(registry.get("nonexistent").is_none());

        let removed = registry.remove("guild1");
        assert!(removed.is_some());
        assert_eq!(registry.count(), 0);
    }
}
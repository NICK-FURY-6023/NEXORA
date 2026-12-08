//! Global player registry.

use dashmap::DashMap;

/// Tracks player ownership by guild and source IP.
#[derive(Debug, Default)]
pub struct PlayerManager {
    owners: DashMap<u64, String>,
}

impl PlayerManager {
    /// Associate a guild with a source IP.
    pub fn claim(&self, guild_id: u64, source_ip: &str) {
        self.owners.insert(guild_id, source_ip.to_owned());
    }

    /// Release a guild.
    pub fn release(&self, guild_id: u64) {
        self.owners.remove(&guild_id);
    }

    /// Number of players owned by an IP.
    #[must_use]
    pub fn count_for_ip(&self, source_ip: &str) -> usize {
        self.owners
            .iter()
            .filter(|entry| entry.value() == source_ip)
            .count()
    }

    /// Number of registered players.
    #[must_use]
    pub fn len(&self) -> usize {
        self.owners.len()
    }

    /// Whether no players are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.owners.is_empty()
    }
}


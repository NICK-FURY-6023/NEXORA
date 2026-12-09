//! Voice module - Discord voice gateway, UDP, DAVE encryption, protocol.

pub mod discord;
pub mod udp;
pub mod encryption;
pub mod protocol;

pub use discord::DiscordVoiceClient;
pub use encryption::{DaveEncryption, VoiceEncryptionKey};
pub use protocol::{VoiceOpCode, VoicePacket};

use crate::error::{LavalinkError, Result};
use std::sync::Arc;
use tokio::sync::RwLock;
use dashmap::DashMap;

/// Voice manager - manages voice connections for all players.
#[derive(Debug, Clone)]
pub struct VoiceManager {
    connections: Arc<DashMap<String, Arc<RwLock<VoiceConnection>>>>,
}

impl VoiceManager {
    /// Create a new voice manager.
    pub async fn new() -> Result<Self> {
        Ok(Self {
            connections: Arc::new(DashMap::new()),
        })
    }

    /// Create a voice connection for a guild.
    pub async fn connect(
        &self,
        guild_id: &str,
        channel_id: &str,
        endpoint: &str,
        port: u16,
        token: &str,
        session_id: &str,
    ) -> Result<Arc<RwLock<VoiceConnection>>> {
        let connection = Arc::new(RwLock::new(VoiceConnection {
            guild_id: guild_id.to_string(),
            channel_id: channel_id.to_string(),
            endpoint: endpoint.to_string(),
            port,
            token: token.to_string(),
            session_id: session_id.to_string(),
            connected: true,
            speaking: false,
            encryption: None,
            udp_socket: None,
        }));
        self.connections.insert(guild_id.to_string(), connection.clone());
        Ok(connection)
    }

    /// Get a voice connection by guild ID.
    pub fn get_connection(&self, guild_id: &str) -> Option<Arc<RwLock<VoiceConnection>>> {
        self.connections.get(guild_id).map(|c| c.clone())
    }

    /// Disconnect a voice connection.
    pub async fn disconnect(&self, guild_id: &str) -> Result<()> {
        if let Some((_, conn)) = self.connections.remove(guild_id) {
            let mut c = conn.write().await;
            c.connected = false;
        }
        Ok(())
    }

    /// Set encryption for a voice connection.
    pub async fn set_encryption(
        &self,
        guild_id: &str,
        encryption: DaveEncryption,
    ) -> Result<()> {
        if let Some(conn) = self.get_connection(guild_id) {
            let mut c = conn.write().await;
            c.encryption = Some(encryption);
        }
        Ok(())
    }

    /// Set speaking state.
    pub async fn set_speaking(&self, guild_id: &str, speaking: bool) -> Result<()> {
        if let Some(conn) = self.get_connection(guild_id) {
            let mut c = conn.write().await;
            c.speaking = speaking;
        }
        Ok(())
    }
}

impl Default for VoiceManager {
    fn default() -> Self {
        Self {
            connections: Arc::new(DashMap::new()),
        }
    }
}

/// An active voice connection.
#[derive(Debug)]
pub struct VoiceConnection {
    pub guild_id: String,
    pub channel_id: String,
    pub endpoint: String,
    pub port: u16,
    pub token: String,
    pub session_id: String,
    pub connected: bool,
    pub speaking: bool,
    pub encryption: Option<DaveEncryption>,
    pub udp_socket: Option<std::net::SocketAddr>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_voice_manager_connect() {
        let manager = VoiceManager::new().await.unwrap();
        let conn = manager
            .connect("guild1", "channel1", "discord.com", 443, "token123", "session123")
            .await
            .unwrap();
        assert!(conn.read().await.connected);
        assert_eq!(conn.read().await.guild_id, "guild1");
    }

    #[tokio::test]
    async fn test_voice_manager_get_connection() {
        let manager = VoiceManager::new().await.unwrap();
        manager
            .connect("guild1", "channel1", "discord.com", 443, "token", "session")
            .await
            .unwrap();

        let conn = manager.get_connection("guild1");
        assert!(conn.is_some());
        assert!(manager.get_connection("nonexistent").is_none());
    }

    #[tokio::test]
    async fn test_voice_manager_disconnect() {
        let manager = VoiceManager::new().await.unwrap();
        manager
            .connect("guild1", "channel1", "discord.com", 443, "token", "session")
            .await
            .unwrap();

        manager.disconnect("guild1").await.unwrap();
        assert!(manager.get_connection("guild1").is_none());
    }

    #[tokio::test]
    async fn test_voice_manager_set_speaking() {
        let manager = VoiceManager::new().await.unwrap();
        manager
            .connect("guild1", "channel1", "discord.com", 443, "token", "session")
            .await
            .unwrap();

        manager.set_speaking("guild1", true).await.unwrap();
        assert!(manager.get_connection("guild1").unwrap().read().await.speaking);

        manager.set_speaking("guild1", false).await.unwrap();
        assert!(!manager.get_connection("guild1").unwrap().read().await.speaking);
    }
}
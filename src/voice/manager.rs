//! Per-guild Discord voice connection manager.

use std::sync::Arc;

use dashmap::DashMap;
use tokio::{sync::mpsc, task::JoinHandle};
use tracing::{error, warn};

use crate::{
    playback::VoiceTransport,
    session::player::VoiceState,
    voice::discord::{create_udp_sender, VoiceError, VoiceGatewayClient},
};

#[derive(Debug)]
struct VoiceConnection {
    packets: mpsc::Sender<Vec<u8>>,
    task: JoinHandle<()>,
}

/// Owns active Discord voice connections.
#[derive(Debug, Default)]
pub struct VoiceManager {
    connections: DashMap<u64, VoiceConnection>,
}

impl VoiceManager {
    /// Create an empty voice manager.
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Connect a guild to Discord voice.
    ///
    /// # Errors
    ///
    /// Returns an error when required voice state is missing or malformed.
    pub fn connect(&self, guild_id: u64, voice: &VoiceState) -> Result<(), VoiceError> {
        self.disconnect(guild_id);
        let client = VoiceGatewayClient::new(
            guild_id,
            voice.user_id.clone(),
            voice.session_id.clone(),
            voice.token.clone(),
            voice.endpoint.clone(),
        )?;
        let (packets, mut receiver) = mpsc::channel::<Vec<u8>>(512);
        let task = tokio::spawn(async move {
            let info = match client.connect().await {
                Ok(info) => info,
                Err(error) => {
                    error!(%guild_id, %error, "Discord voice gateway handshake failed");
                    return;
                }
            };
            let mut sender = match create_udp_sender(&info).await {
                Ok(sender) => sender,
                Err(error) => {
                    error!(%guild_id, %error, "Discord voice UDP setup failed");
                    return;
                }
            };
            while let Some(packet) = receiver.recv().await {
                if let Err(error) = sender.send_opus(&packet).await {
                    warn!(%guild_id, %error, "failed to send Discord voice packet");
                    break;
                }
            }
        });
        self.connections
            .insert(guild_id, VoiceConnection { packets, task });
        Ok(())
    }

    /// Queue an encoded Opus packet for transmission.
    pub async fn send_packet(&self, guild_id: u64, packet: Vec<u8>) -> bool {
        let sender = self
            .connections
            .get(&guild_id)
            .map(|connection| connection.packets.clone());
        match sender {
            Some(sender) => sender.send(packet).await.is_ok(),
            None => false,
        }
    }

    /// Disconnect a guild's voice connection.
    pub fn disconnect(&self, guild_id: u64) {
        if let Some((_, connection)) = self.connections.remove(&guild_id) {
            connection.task.abort();
        }
    }

    /// Number of active voice connections.
    #[must_use]
    pub fn len(&self) -> usize {
        self.connections.len()
    }

    /// Whether no voice connections are active.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.connections.is_empty()
    }
}

#[async_trait::async_trait]
impl VoiceTransport for VoiceManager {
    async fn queue_packet(&self, guild_id: u64, packet: Vec<u8>) -> bool {
        self.send_packet(guild_id, packet).await
    }
}

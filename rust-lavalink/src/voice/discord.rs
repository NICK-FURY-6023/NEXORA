//! Discord voice gateway client.

use crate::error::{LavalinkError, Result};
use futures::{SinkExt, StreamExt};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::WebSocketStream;
use url::Url;

/// Discord voice gateway client.
pub struct DiscordVoiceClient {
    ws: Option<WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>>,
}

impl DiscordVoiceClient {
    /// Create a new voice gateway client.
    pub fn new() -> Self {
        Self { ws: None }
    }

    /// Connect to Discord voice gateway.
    pub async fn connect(&mut self, endpoint: &str) -> Result<()> {
        let url = Url::parse(&format!("wss://{}", endpoint))
            .map_err(|e| LavalinkError::VoiceGateway(format!("Invalid endpoint URL: {}", e)))?;

        let (ws_stream, _) = connect_async(url)
            .await
            .map_err(|e| LavalinkError::VoiceGateway(format!("WebSocket connection failed: {}", e)))?;

        self.ws = Some(ws_stream);
        Ok(())
    }

    /// Send a voice opcode.
    pub async fn send_op(&mut self, op: u8, data: serde_json::Value) -> Result<()> {
        let ws = self.ws.as_mut().ok_or_else(|| {
            LavalinkError::VoiceGateway("Not connected to voice gateway".to_string())
        })?;

        let payload = serde_json::json!({
            "op": op,
            "d": data
        });

        ws.send(tokio_tungstenite::tungstenite::Message::Text(
            serde_json::to_string(&payload).unwrap(),
        ))
        .await
        .map_err(|e| LavalinkError::VoiceGateway(format!("Send failed: {}", e)))?;

        Ok(())
    }

    /// Receive a voice opcode.
    pub async fn receive_op(&mut self) -> Result<serde_json::Value> {
        let ws = self.ws.as_mut().ok_or_else(|| {
            LavalinkError::VoiceGateway("Not connected to voice gateway".to_string())
        })?;

        let msg = ws.next().await.ok_or_else(|| {
            LavalinkError::VoiceGateway("WebSocket stream ended".to_string())
        })?;

        match msg {
            Ok(tokio_tungstenite::tungstenite::Message::Text(text)) => {
                serde_json::from_str(&text)
                    .map_err(|e| LavalinkError::VoiceGateway(format!("JSON parse failed: {}", e)))
            }
            _ => Err(LavalinkError::VoiceGateway("Unexpected message type".to_string())),
        }
    }

    /// Disconnect from voice gateway.
    pub async fn disconnect(&mut self) -> Result<()> {
        if let Some(mut ws) = self.ws.take() {
            ws.close(None)
                .await
                .map_err(|e| LavalinkError::VoiceGateway(format!("Close failed: {}", e)))?;
        }
        Ok(())
    }
}

impl Default for DiscordVoiceClient {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_voice_client_create() {
        let client = DiscordVoiceClient::new();
        assert!(client.ws.is_none());
    }
}
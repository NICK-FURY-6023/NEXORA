// Example Rust client for rust-lavalink WebSocket API
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use futures::SinkExt;
use futures::StreamExt;

pub struct LavalinkClient {
    ws: tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
}

impl LavalinkClient {
    pub async fn connect(url: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let (ws, _) = connect_async(url).await?;
        Ok(Self { ws })
    }

    pub async fn identify(&mut self, server_id: &str, session_id: &str) -> Result<(), Box<dyn std::error::Error>> {
        let payload = serde_json::json!({
            "op": "identify",
            "serverId": server_id,
            "sessionId": session_id,
            "timeout": 30000,
            "resumed": false
        });
        self.ws.send(Message::Text(serde_json::to_string(&payload)?)).await?;
        Ok(())
    }

    pub async fn play(&mut self, guild_id: &str, track: &str) -> Result<(), Box<dyn std::error::Error>> {
        let payload = serde_json::json!({
            "op": "play",
            "guildId": guild_id,
            "track": track
        });
        self.ws.send(Message::Text(serde_json::to_string(&payload)?)).await?;
        Ok(())
    }

    pub async fn listen(&mut self) {
        while let Some(msg) = self.ws.next().await {
            match msg {
                Ok(Message::Text(text)) => {
                    println!("Received: {}", text);
                }
                Ok(Message::Close(_)) => break,
                Err(e) => {
                    eprintln!("Error: {}", e);
                    break;
                }
                _ => {}
            }
        }
    }
}

#[tokio::main]
async fn main() {
    println!("rust-lavalink example client");
    println!("Connect to: ws://localhost:2333/v4/websocket");
}
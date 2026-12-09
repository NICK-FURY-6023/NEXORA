//! Discord voice gateway client.

use std::{net::SocketAddr, time::Duration};

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use thiserror::Error;
use tokio::net::TcpStream;
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};

use crate::voice::{
    encryption::RtpEncryptor,
    protocol::{
        VoiceClientOp, VoiceIdentify, VoiceProtocolData, VoiceSelectProtocol, VoiceServerEvent,
    },
    select::{select_opus_mode, VoiceEndpoint},
    udp::RtpSender,
};

/// Voice gateway failure.
#[derive(Debug, Error)]
pub enum VoiceError {
    /// The Discord voice endpoint is missing or malformed.
    #[error("invalid Discord voice endpoint: {0}")]
    Endpoint(String),
    /// The voice gateway connection failed.
    #[error("Discord voice gateway failed: {0}")]
    Gateway(String),
    /// The gateway did not provide the required UDP allocation.
    #[error("Discord voice gateway did not provide a UDP allocation")]
    MissingAllocation,
    /// The gateway did not provide an RTP encryption key.
    #[error("Discord voice gateway did not provide an RTP key")]
    MissingKey,
    /// The gateway handshake timed out.
    #[error("Discord voice gateway handshake timed out")]
    Timeout,
    /// A required voice user identifier was not supplied.
    #[error("Discord user ID is required for voice gateway identification")]
    MissingUserId,
    /// UDP transport failed.
    #[error("Discord voice UDP transport failed: {0}")]
    Udp(String),
}

/// Information required to start Discord UDP audio.
#[derive(Debug, Clone)]
pub struct VoiceConnectionInfo {
    /// RTP source identifier.
    pub ssrc: u32,
    /// Public IP address allocated by Discord.
    pub ip: String,
    /// Public UDP port allocated by Discord.
    pub port: u16,
    /// RTP encryption key.
    pub secret_key: Vec<u8>,
    /// Remote UDP endpoint.
    pub endpoint: String,
}

/// Discord voice gateway client.
#[derive(Debug)]
pub struct VoiceGatewayClient {
    guild_id: u64,
    user_id: String,
    session_id: String,
    token: String,
    endpoint: String,
}

impl VoiceGatewayClient {
    /// Create a voice gateway client.
    ///
    /// # Errors
    ///
    /// Returns an error when required identifiers are missing.
    pub fn new(
        guild_id: u64,
        user_id: Option<String>,
        session_id: String,
        token: String,
        endpoint: String,
    ) -> Result<Self, VoiceError> {
        let user_id = user_id.ok_or(VoiceError::MissingUserId)?;
        if endpoint.trim().is_empty() {
            return Err(VoiceError::Endpoint("endpoint is empty".to_owned()));
        }
        Ok(Self {
            guild_id,
            user_id,
            session_id,
            token,
            endpoint,
        })
    }

    /// Connect to the voice gateway and complete the UDP allocation handshake.
    ///
    /// # Errors
    ///
    /// Returns an error when the gateway rejects the connection or does not
    /// provide a usable voice allocation.
    pub async fn connect(&self) -> Result<VoiceConnectionInfo, VoiceError> {
        let gateway_url = gateway_url(&self.endpoint)?;
        let (mut socket, _) = connect_async(gateway_url)
            .await
            .map_err(|error| VoiceError::Gateway(error.to_string()))?;
        let identify = VoiceClientOp::Identify(VoiceIdentify {
            server_id: self.guild_id.to_string(),
            user_id: self.user_id.clone(),
            session_id: self.session_id.clone(),
            token: self.token.clone(),
        });
        send_json(&mut socket, &identify).await?;

        let handshake = async {
            let mut heartbeat_at = tokio::time::Instant::now() + Duration::from_secs(3_600);
            let mut heartbeat_nonce = 0_u64;
            let mut allocation = None;
            loop {
                tokio::select! {
                    message = socket.next() => {
                        let Some(message) = message else {
                            return Err(VoiceError::Gateway("connection closed".to_owned()));
                        };
                        let message = message
                            .map_err(|error| VoiceError::Gateway(error.to_string()))?;
                        match message {
                            Message::Text(text) => {
                                let event: VoiceServerEvent = serde_json::from_str(text.as_str())
                                    .map_err(|error| VoiceError::Gateway(error.to_string()))?;
                                match event {
                                    VoiceServerEvent::Hello(hello) => {
                                        heartbeat_at = tokio::time::Instant::now()
                                            + Duration::from_millis(hello.heartbeat_interval.max(100));
                                    }
                                    VoiceServerEvent::Ready(ready) => {
                                        select_opus_mode(&ready.modes)
                                            .map_err(|error| VoiceError::Gateway(error.to_string()))?;
                                        let select = VoiceClientOp::SelectProtocol(VoiceSelectProtocol {
                                            protocol: "udp".to_owned(),
                                            data: VoiceProtocolData {
                                                address: ready.ip.clone(),
                                                port: ready.port,
                                                mode: "opus".to_owned(),
                                            },
                                        });
                                        send_json(&mut socket, &select).await?;
                                        allocation = Some((ready.ssrc, ready.ip, ready.port));
                                    }
                                    VoiceServerEvent::SessionDescription(description) => {
                                        if description.mode != "opus" {
                                            return Err(VoiceError::Gateway(format!(
                                                "unsupported voice mode: {}",
                                                description.mode
                                            )));
                                        }
                                        if description.secret_key.len() != 32 {
                                            return Err(VoiceError::MissingKey);
                                        }
                                        let endpoint = description
                                            .endpoint
                                            .unwrap_or_else(|| self.endpoint.clone());
                                        let (ssrc, ip, port) = allocation.ok_or(VoiceError::MissingAllocation)?;
                                        return Ok(VoiceConnectionInfo {
                                            ssrc,
                                            ip,
                                            port,
                                            secret_key: description.secret_key,
                                            endpoint,
                                        });
                                    }
                                    VoiceServerEvent::HeartbeatAck
                                    | VoiceServerEvent::Resumed
                                    | VoiceServerEvent::Other => {}
                                }
                            }
                            Message::Close(_) => {
                                return Err(VoiceError::Gateway("connection closed".to_owned()));
                            }
                            Message::Ping(payload) => {
                                socket.send(Message::Pong(payload)).await
                                    .map_err(|error| VoiceError::Gateway(error.to_string()))?;
                            }
                            Message::Binary(_) | Message::Pong(_) | Message::Frame(_) => {}
                        }
                    }
                    _ = tokio::time::sleep_until(heartbeat_at) => {
                        heartbeat_nonce = heartbeat_nonce.wrapping_add(1);
                        send_json(&mut socket, &VoiceClientOp::Heartbeat(json!(heartbeat_nonce))).await?;
                        heartbeat_at = tokio::time::Instant::now() + Duration::from_secs(5);
                    }
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(15), handshake)
            .await
            .map_err(|_| VoiceError::Timeout)?
    }
}

async fn send_json<T, S>(socket: &mut WebSocketStream<S>, value: &T) -> Result<(), VoiceError>
where
    T: serde::Serialize,
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let text =
        serde_json::to_string(value).map_err(|error| VoiceError::Gateway(error.to_string()))?;
    socket
        .send(Message::Text(text.into()))
        .await
        .map_err(|error| VoiceError::Gateway(error.to_string()))
}

fn gateway_url(endpoint: &str) -> Result<String, VoiceError> {
    let parsed =
        VoiceEndpoint::parse(endpoint).map_err(|error| VoiceError::Endpoint(error.to_string()))?;
    Ok(format!(
        "wss://{}/?v=4&encoding=json&voice=true",
        parsed.host
    ))
}

/// Create a UDP sender for a completed voice allocation.
///
/// # Errors
///
/// Returns an error when the endpoint or UDP socket is invalid.
pub async fn create_udp_sender(info: &VoiceConnectionInfo) -> Result<RtpSender, VoiceError> {
    let target: SocketAddr = format!("{}:{}", info.ip, info.port)
        .parse()
        .map_err(|error| VoiceError::Udp(format!("invalid Discord UDP target: {error}")))?;
    let mut sender = RtpSender::bind(target, info.ssrc)
        .await
        .map_err(|error| VoiceError::Udp(error.to_string()))?;
    let encryptor =
        RtpEncryptor::new(&info.secret_key).map_err(|error| VoiceError::Udp(error.to_string()))?;
    sender.set_encryptor(encryptor);
    Ok(sender)
}

#[allow(dead_code)]
fn _tls_stream_type(_: MaybeTlsStream<TcpStream>) {}

#[allow(dead_code)]
fn _value_type(_: Value) {}

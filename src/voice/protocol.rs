//! Discord voice gateway protocol messages.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Client-side voice gateway operation.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "op")]
pub enum VoiceClientOp {
    /// Identify a voice connection.
    #[serde(rename = "1")]
    Identify(VoiceIdentify),
    /// Select a voice transport protocol.
    #[serde(rename = "1")]
    SelectProtocol(VoiceSelectProtocol),
    /// Resume a previous voice gateway session.
    #[serde(rename = "7")]
    Resume(VoiceResume),
    /// Send a gateway heartbeat.
    #[serde(rename = "3")]
    Heartbeat(Value),
}

/// Voice gateway identification payload.
#[derive(Debug, Clone, Serialize)]
pub struct VoiceIdentify {
    /// Discord guild identifier.
    pub server_id: String,
    /// Discord user identifier.
    pub user_id: String,
    /// Discord voice session identifier.
    pub session_id: String,
    /// Discord voice token.
    pub token: String,
}

/// Voice transport selection payload.
#[derive(Debug, Clone, Serialize)]
pub struct VoiceSelectProtocol {
    /// Transport protocol.
    pub protocol: String,
    /// Transport-specific data.
    pub data: VoiceProtocolData,
}

/// UDP voice transport data.
#[derive(Debug, Clone, Serialize)]
pub struct VoiceProtocolData {
    /// Public IP address.
    pub address: String,
    /// Public UDP port.
    pub port: u16,
    /// Voice codec mode.
    pub mode: String,
}

/// Voice gateway resume payload.
#[derive(Debug, Clone, Serialize)]
pub struct VoiceResume {
    /// Discord guild identifier.
    pub server_id: String,
    /// Discord user identifier.
    pub user_id: String,
    /// Discord voice session identifier.
    pub session_id: String,
    /// Discord voice token.
    pub token: String,
}

/// Server-side voice gateway event.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", content = "d")]
pub enum VoiceServerEvent {
    /// Gateway heartbeat interval and requested nonce.
    #[serde(rename = "8")]
    Hello(VoiceHello),
    /// Voice connection allocation.
    #[serde(rename = "2")]
    Ready(VoiceReady),
    /// RTP encryption and endpoint assignment.
    #[serde(rename = "4")]
    SessionDescription(VoiceSessionDescription),
    /// Gateway heartbeat acknowledgement.
    #[serde(rename = "6")]
    HeartbeatAck,
    /// Voice session resumed.
    #[serde(rename = "9")]
    Resumed,
    /// Generic gateway event.
    #[serde(other)]
    Other,
}

/// Voice gateway hello payload.
#[derive(Debug, Clone, Deserialize)]
pub struct VoiceHello {
    /// Heartbeat interval in milliseconds.
    pub heartbeat_interval: u64,
}

/// Voice UDP allocation payload.
#[derive(Debug, Clone, Deserialize)]
pub struct VoiceReady {
    /// Voice UDP source identifier.
    pub ssrc: u32,
    /// Public IP address.
    pub ip: String,
    /// Public UDP port.
    pub port: u16,
    /// Supported voice modes.
    pub modes: Vec<String>,
}

/// Voice session description payload.
#[derive(Debug, Clone, Deserialize)]
pub struct VoiceSessionDescription {
    /// Selected voice mode.
    pub mode: String,
    /// RTP encryption key.
    pub secret_key: Vec<u8>,
    /// Voice UDP endpoint.
    pub endpoint: Option<String>,
}

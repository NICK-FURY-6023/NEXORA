//! Discord voice WebSocket protocol: identify, resume, select_protocol, etc.

use serde::{Deserialize, Serialize};

/// Voice WebSocket opcodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::Display)]
#[repr(u8)]
pub enum VoiceOpCode {
    Identify = 0,
    SelectProtocol = 1,
    Ready = 2,
    Heartbeat = 3,
    SessionDescription = 4,
    Speaking = 5,
    HeartbeatAck = 6,
    Resume = 7,
    Hello = 8,
    Resumed = 9,
    ClientDisconnect = 13,
}

impl VoiceOpCode {
    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Voice protocol packet.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoicePacket {
    pub op: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub d: Option<serde_json::Value>,
}

/// Identify payload sent to Discord voice gateway.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceIdentify {
    pub server_id: String,
    pub user_id: String,
    pub session_id: String,
    pub token: String,
}

/// Select protocol payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSelectProtocol {
    pub protocol: String,
    pub data: VoiceSelectProtocolData,
}

/// Select protocol data.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSelectProtocolData {
    pub address: String,
    pub port: u16,
    pub mode: String,
}

/// Ready payload from Discord voice gateway.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceReady {
    pub ssrc: u32,
    pub ip: String,
    pub port: u16,
    pub modes: Vec<String>,
    pub heartbeat_interval: u64,
}

/// Session description payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSessionDescription {
    pub mode: String,
    pub secret_key: Vec<u8>,
}

/// Speaking payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSpeaking {
    pub speaking: bool,
    pub delay: u32,
    pub ssrc: u32,
}

/// Hello payload from Discord voice gateway.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceHello {
    pub heartbeat_interval: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_voice_opcode_serialization() {
        assert_eq!(VoiceOpCode::Identify.as_u8(), 0);
        assert_eq!(VoiceOpCode::SelectProtocol.as_u8(), 1);
        assert_eq!(VoiceOpCode::Ready.as_u8(), 2);
        assert_eq!(VoiceOpCode::Heartbeat.as_u8(), 3);
        assert_eq!(VoiceOpCode::SessionDescription.as_u8(), 4);
        assert_eq!(VoiceOpCode::Speaking.as_u8(), 5);
    }

    #[test]
    fn test_voice_identify_serialization() {
        let identify = VoiceIdentify {
            server_id: "guild123".to_string(),
            user_id: "user456".to_string(),
            session_id: "session789".to_string(),
            token: "voice_token".to_string(),
        };
        let json = serde_json::to_string(&identify).unwrap();
        assert!(json.contains("guild123"));
        assert!(json.contains("voice_token"));
    }

    #[test]
    fn test_voice_ready_serialization() {
        let ready = VoiceReady {
            ssrc: 12345,
            ip: "1.2.3.4".to_string(),
            port: 443,
            modes: vec!["xsalsa20_poly1305".to_string()],
            heartbeat_interval: 40000,
        };
        let json = serde_json::to_string(&ready).unwrap();
        assert!(json.contains("12345"));
        assert!(json.contains("xsalsa20_poly1305"));
    }
}
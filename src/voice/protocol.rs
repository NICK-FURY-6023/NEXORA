//! Discord voice gateway protocol messages.

use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

/// Client-side voice gateway operation.
#[derive(Debug, Clone)]
pub enum VoiceClientOp {
    /// Identify a voice connection.
    Identify(VoiceIdentify),
    /// Select a voice transport protocol.
    SelectProtocol(VoiceSelectProtocol),
    /// Resume a previous voice gateway session.
    Resume(VoiceResume),
    /// Send a gateway heartbeat.
    Heartbeat(Value),
}

impl Serialize for VoiceClientOp {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(None)?;
        match self {
            Self::Identify(identify) => {
                map.serialize_entry("op", "1")?;
                map.serialize_entry("server_id", &identify.server_id)?;
                map.serialize_entry("user_id", &identify.user_id)?;
                map.serialize_entry("session_id", &identify.session_id)?;
                map.serialize_entry("token", &identify.token)?;
            }
            Self::SelectProtocol(selection) => {
                map.serialize_entry("op", "1")?;
                map.serialize_entry("protocol", &selection.protocol)?;
                map.serialize_entry("data", &selection.data)?;
            }
            Self::Resume(resume) => {
                map.serialize_entry("op", "7")?;
                map.serialize_entry("server_id", &resume.server_id)?;
                map.serialize_entry("user_id", &resume.user_id)?;
                map.serialize_entry("session_id", &resume.session_id)?;
                map.serialize_entry("token", &resume.token)?;
            }
            Self::Heartbeat(nonce) => {
                map.serialize_entry("op", "3")?;
                map.serialize_entry("nonce", nonce)?;
            }
        }
        map.end()
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identify_and_protocol_selection_use_distinct_payloads() {
        let identify = VoiceClientOp::Identify(VoiceIdentify {
            server_id: "guild".to_owned(),
            user_id: "user".to_owned(),
            session_id: "session".to_owned(),
            token: "token".to_owned(),
        });
        let identify_json = serde_json::to_value(identify).expect("identify JSON");
        assert_eq!(identify_json["op"], "1");
        assert_eq!(identify_json["server_id"], "guild");
        assert_eq!(identify_json["token"], "token");

        let selection = VoiceClientOp::SelectProtocol(VoiceSelectProtocol {
            protocol: "udp".to_owned(),
            data: VoiceProtocolData {
                address: "203.0.113.1".to_owned(),
                port: 40_100,
                mode: "opus".to_owned(),
            },
        });
        let selection_json = serde_json::to_value(selection).expect("selection JSON");
        assert_eq!(selection_json["op"], "1");
        assert_eq!(selection_json["protocol"], "udp");
        assert_eq!(selection_json["data"]["port"], 40_100);
        assert!(selection_json.get("server_id").is_none());
    }
}

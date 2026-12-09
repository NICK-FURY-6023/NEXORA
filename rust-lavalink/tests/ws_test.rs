use rust_lavalink::ws::*;
// WebSocket protocol tests would go here
// Since the full WebSocket server requires axum, these are unit tests for the protocol types

#[test]
fn test_voice_opcode_serialization() {
    use crate::voice::protocol::VoiceOpCode;
    assert_eq!(VoiceOpCode::Identify.as_u8(), 0);
    assert_eq!(VoiceOpCode::SelectProtocol.as_u8(), 1);
    assert_eq!(VoiceOpCode::Ready.as_u8(), 2);
    assert_eq!(VoiceOpCode::Heartbeat.as_u8(), 3);
    assert_eq!(VoiceOpCode::SessionDescription.as_u8(), 4);
    assert_eq!(VoiceOpCode::Speaking.as_u8(), 5);
}

#[test]
fn test_voice_identify_serialization() {
    use crate::voice::protocol::VoiceIdentify;
    let identify = VoiceIdentify {
        server_id: "guild123".to_string(),
        user_id: "user456".to_string(),
        session_id: "session789".to_string(),
        token: "voice_token".to_string(),
    };
    let json = serde_json::to_string(&identify).unwrap();
    let deserialized: VoiceIdentify = serde_json::from_str(&json).unwrap();
    assert_eq!(identify.server_id, deserialized.server_id);
    assert_eq!(identify.token, deserialized.token);
}

#[test]
fn test_voice_ready_serialization() {
    use crate::voice::protocol::VoiceReady;
    let ready = VoiceReady {
        ssrc: 12345,
        ip: "1.2.3.4".to_string(),
        port: 443,
        modes: vec!["xsalsa20_poly1305".to_string()],
        heartbeat_interval: 40000,
    };
    let json = serde_json::to_string(&ready).unwrap();
    let deserialized: VoiceReady = serde_json::from_str(&json).unwrap();
    assert_eq!(ready.ssrc, deserialized.ssrc);
    assert_eq!(ready.port, deserialized.port);
}

#[test]
fn test_voice_speaking_serialization() {
    use crate::voice::protocol::VoiceSpeaking;
    let speaking = VoiceSpeaking {
        speaking: true,
        delay: 0,
        ssrc: 12345,
    };
    let json = serde_json::to_string(&speaking).unwrap();
    assert!(json.contains("true"));
    assert!(json.contains("12345"));
}
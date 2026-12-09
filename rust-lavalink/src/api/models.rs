//! API models - request/response JSON models matching Lavalink v4 schema.

use serde::{Deserialize, Serialize};

/// Player update request (PATCH /v4/sessions/{sessionId}/players/{guildId}).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerUpdateRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filters: Option<crate::session::PlayerFilters>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice: Option<VoiceUpdateRequest>,
}

/// Voice update request.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceUpdateRequest {
    pub channel_id: String,
    pub session_id: String,
    pub token: String,
}

/// Connect request.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectRequest {
    pub channel_id: String,
    pub session_id: String,
    pub token: String,
}

/// Pause request.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PauseRequest {
    pub paused: bool,
}

/// Seek request.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeekRequest {
    pub position: u64,
}

/// Volume request.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeRequest {
    pub volume: u32,
}

/// Filters request.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FiltersRequest {
    pub filters: crate::session::PlayerFilters,
}

/// Play request (WebSocket op: play).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayRequest {
    pub track: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<u32>,
}

/// WebSocket identify payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentifyPayload {
    pub server_id: String,
    pub session_id: String,
    #[serde(default = "default_timeout")]
    pub timeout: u64,
    #[serde(default = "default_resumed")]
    pub resumed: bool,
}

fn default_timeout() -> u64 {
    30000
}

fn default_resumed() -> bool {
    false
}

/// WebSocket ready payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadyPayload {
    pub session_resumed: bool,
    pub session_id: String,
    pub last_position: Option<u64>,
    pub op_cache_size: u32,
}

/// Server info response (GET /v4/info).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    pub version: String,
    pub resumable: bool,
    pub resumption_timeout: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git: Option<GitInfo>,
    pub build_time: Option<String>,
    pub jvm: bool,
}

/// Git info.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitInfo {
    pub commit: String,
    pub branch: String,
}

/// Version response (GET /version).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionResponse {
    pub version: String,
    pub build: Option<String>,
}

/// Session response (GET /v4/sessions/{sessionId}).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionResponse {
    pub session_id: String,
    pub created_at: u64,
    pub player_count: u32,
}

/// Session stats response (GET /v4/sessions/{sessionId}/stats).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStatsResponse {
    pub session_id: String,
    pub player_count: u32,
    pub playing_count: u32,
    pub created_at: u64,
}

/// Player response (GET /v4/sessions/{sessionId}/players/{guildId}).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerResponse {
    pub guild_id: String,
    pub connected: bool,
    pub playing: bool,
    pub paused: bool,
    pub position: u64,
    pub volume: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track: Option<crate::session::Track>,
}

/// Error response matching Lavalink v4 schema.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorResponse {
    pub status: u16,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exception: Option<crate::error::ExceptionDetail>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_identify_payload_serialization() {
        let payload = IdentifyPayload {
            server_id: "node1".to_string(),
            session_id: "main".to_string(),
            timeout: 30000,
            resumed: false,
        };
        let json = serde_json::to_string(&payload).unwrap();
        assert!(json.contains("node1"));
        assert!(json.contains("main"));
        assert!(json.contains("30000"));
    }

    #[test]
    fn test_ready_payload_serialization() {
        let payload = ReadyPayload {
            session_resumed: false,
            session_id: "main".to_string(),
            last_position: None,
            op_cache_size: 0,
        };
        let json = serde_json::to_string(&payload).unwrap();
        assert!(json.contains("false"));
        assert!(json.contains("main"));
    }

    #[test]
    fn test_server_info_serialization() {
        let info = ServerInfo {
            version: "4.0.0".to_string(),
            resumable: true,
            resumption_timeout: 60,
            git: Some(GitInfo {
                commit: "abc123".to_string(),
                branch: "main".to_string(),
            }),
            build_time: None,
            jvm: false,
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("4.0.0"));
        assert!(json.contains("abc123"));
    }

    #[test]
    fn test_error_response_serialization() {
        let error = ErrorResponse {
            status: 404,
            message: "Player not found".to_string(),
            exception: None,
        };
        let json = serde_json::to_string(&error).unwrap();
        assert!(json.contains("404"));
        assert!(json.contains("Player not found"));
    }
}
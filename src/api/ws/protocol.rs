//! WebSocket identification and resume protocol.

use serde::{Deserialize, Serialize};

/// Client identification payload.
#[derive(Debug, Clone, Deserialize)]
pub struct Identify {
    /// Client-provided server identifier.
    #[serde(rename = "serverId")]
    pub server_id: String,
    /// Session identifier.
    #[serde(rename = "sessionId")]
    pub session_id: String,
    /// Resume timeout in milliseconds.
    #[serde(default = "default_timeout")]
    pub timeout: u64,
    /// Whether the client is attempting to resume.
    #[serde(default)]
    pub resumed: bool,
}

/// Resume key returned to clients.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeKey {
    /// Session identifier.
    pub session_id: String,
    /// Resume token.
    pub resume_key: String,
    /// Resume timeout in milliseconds.
    pub timeout: u64,
}

/// Information about an identified WebSocket client.
#[derive(Debug, Clone)]
pub struct ClientInfo {
    /// Session identifier.
    pub session_id: String,
    /// Client-provided server identifier.
    pub server_id: String,
    /// Whether the connection resumed an existing session.
    pub resumed: bool,
}

const fn default_timeout() -> u64 {
    60_000
}


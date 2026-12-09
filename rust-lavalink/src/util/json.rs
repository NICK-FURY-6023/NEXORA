//! JSON serialization/deserialization utilities matching Lavalink v4 schema exactly.

use serde_json::Value;

/// Lavalink v4 compatible JSON response wrapper.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LavalinkResponse<T> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub op: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
}

/// Create a standard Lavalink event JSON payload.
pub fn event_payload(event_type: &str, guild_id: &str, data: Value) -> Value {
    serde_json::json!({
        "op": "event",
        "type": event_type,
        "guildId": guild_id,
        "data": data
    })
}

/// Create a player update payload.
pub fn player_update_payload(guild_id: &str, data: Value) -> Value {
    serde_json::json!({
        "op": "playerUpdate",
        "guildId": guild_id,
        "data": data
    })
}

/// Create a stats payload.
pub fn stats_payload(data: Value) -> Value {
    serde_json::json!({
        "op": "stats",
        "data": data
    })
}

/// Sanitize a track identifier to prevent injection attacks.
pub fn sanitize_identifier(identifier: &str) -> String {
    identifier
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == '.' || *c == '/' || *c == ':' || *c == '@')
        .collect()
}

/// Validate that a URL is safe (prevents SSRF).
pub fn is_safe_url(url: &str) -> bool {
    if let Ok(parsed) = url::Url::parse(url) {
        matches!(parsed.scheme(), "http" | "https")
            && !parsed.host_str().map_or(true, |h| {
                h == "localhost"
                    || h == "127.0.0.1"
                    || h == "0.0.0.0"
                    || h.starts_with("10.")
                    || h.starts_with("172.16.")
                    || h.starts_with("192.168.")
                    || h.starts_with("169.254.")
            })
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_identifier() {
        let dirty = "../../../etc/passwd";
        let clean = sanitize_identifier(dirty);
        assert!(!clean.contains(".."));
        assert!(!clean.contains("/"));
    }

    #[test]
    fn test_is_safe_url() {
        assert!(is_safe_url("https://example.com/audio.mp3"));
        assert!(is_safe_url("http://example.com/stream"));
        assert!(!is_safe_url("file:///etc/passwd"));
        assert!(!is_safe_url("http://localhost/admin"));
        assert!(!is_safe_url("http://127.0.0.1/admin"));
        assert!(!is_safe_url("not a url"));
    }

    #[test]
    fn test_event_payload() {
        let payload = event_payload("TrackStartEvent", "guild123", serde_json::json!({"track": "abc"}));
        assert_eq!(payload["op"], "event");
        assert_eq!(payload["type"], "TrackStartEvent");
        assert_eq!(payload["guildId"], "guild123");
    }
}
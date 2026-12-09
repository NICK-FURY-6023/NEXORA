//! Event types with exact Lavalink v4 JSON schema.

use serde::{Deserialize, Serialize};

/// Base event structure.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub op: String,
    pub r#type: String,
    pub guild_id: String,
}

/// TrackStartEvent payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackStartEvent {
    pub track: serde_json::Value,
}

/// TrackEndEvent payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackEndEvent {
    pub track: serde_json::Value,
    pub reason: TrackEndReason,
}

/// Track end reason enum.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TrackEndReason {
    #[serde(rename = "FINISHED")]
    Finished,
    #[serde(rename = "LOAD_FAILED")]
    LoadFailed,
    #[serde(rename = "STOPPED")]
    Stopped,
    #[serde(rename = "REPLACE")]
    Replace,
    #[serde(rename = "CLEANUP")]
    Cleanup,
}

/// TrackExceptionEvent payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackExceptionEvent {
    pub track: serde_json::Value,
    pub exception: ExceptionDetail,
}

/// Exception detail for TrackExceptionEvent.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExceptionDetail {
    pub message: String,
    pub severity: ExceptionSeverity,
}

/// Exception severity enum.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExceptionSeverity {
    #[serde(rename = "COMMON")]
    Common,
    #[serde(rename = "SEVERE")]
    Severe,
}

/// TrackStuckEvent payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackStuckEvent {
    pub threshold_ms: u32,
}

/// WebSocketClosedEvent payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebSocketClosedEvent {
    pub code: u32,
    pub reason: String,
    pub by_remote: bool,
}

/// PlayerKillEvent payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerKillEvent {}

/// PlayerUpdateEvent payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerUpdateEvent {
    pub state: PlayerState,
}

/// Player state for PlayerUpdateEvent.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub time: u64,
    pub position: u64,
    pub volume: u32,
    pub paused: bool,
}

/// StatsEvent payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsEvent {
    pub players: u32,
    pub playing_players: u32,
    pub uptime: u64,
    pub memory: StatsMemory,
    pub cpu: StatsCpu,
    pub frame_stats: StatsFrame,
}

/// Stats memory info.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsMemory {
    pub free: u64,
    pub used: u64,
    pub allocated: u64,
    pub reserved: u64,
}

/// Stats CPU info.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsCpu {
    pub cores: u32,
    pub system_load: f64,
    pub lavalink_load: f64,
}

/// Stats frame info.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsFrame {
    pub sent: u64,
    pub deficit: u64,
    pub nulled: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_track_start_event_serialization() {
        let event = TrackStartEvent {
            track: serde_json::json!({"encoded": "abc"}),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("abc"));
    }

    #[test]
    fn test_track_end_reason_serialization() {
        let json = serde_json::to_string(&TrackEndReason::Finished).unwrap();
        assert_eq!(json, "\"FINISHED\"");

        let json = serde_json::to_string(&TrackEndReason::LoadFailed).unwrap();
        assert_eq!(json, "\"LOAD_FAILED\"");
    }

    #[test]
    fn test_track_stuck_event_serialization() {
        let event = TrackStuckEvent { threshold_ms: 2000 };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("2000"));
    }

    #[test]
    fn test_player_update_event_serialization() {
        let event = PlayerUpdateEvent {
            state: PlayerState {
                time: 1000,
                position: 500,
                volume: 100,
                paused: false,
            },
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("100"));
        assert!(json.contains("false"));
    }
}
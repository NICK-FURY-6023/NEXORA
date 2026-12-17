//! Environment-driven configuration for the compatibility server.
//!
//! The password is required and is never logged or defaulted. The first slice
//! runs with all source managers disabled and no route planner/metrics.

use std::net::SocketAddr;

pub const DEFAULT_BIND: &str = "127.0.0.1:23335";

pub const DEFAULT_FILTERS: &[&str] = &[
    "volume",
    "equalizer",
    "karaoke",
    "timescale",
    "tremolo",
    "vibrato",
    "distortion",
    "rotation",
    "channelMix",
    "lowPass",
];

/// Approved Slice 3 hardening limits. These are Rust decisions, not Lavalink
/// 4.3.0 behavior; each is overridable via `LAVALINK_WS_*` environment vars.
#[derive(Debug, Clone)]
pub struct WsConfig {
    pub max_connections: usize,
    pub writer_queue_messages: usize,
    pub writer_queue_bytes: usize,
    pub slow_client_ms: u64,
    pub max_message_bytes: usize,
    pub max_frame_bytes: usize,
    pub auth_max_failures: u32,
    pub auth_window_secs: u64,
    pub replay_queue_events: usize,
    pub replay_queue_bytes: usize,
    pub claim_lapse_ms: u64,
    pub ping_interval_secs: u64,
    /// 0 means disabled (approved default).
    pub idle_timeout_secs: u64,
}

impl Default for WsConfig {
    fn default() -> Self {
        Self {
            max_connections: 256,
            writer_queue_messages: 256,
            writer_queue_bytes: 1024 * 1024,
            slow_client_ms: 10_000,
            max_message_bytes: 64 * 1024,
            max_frame_bytes: 16 * 1024,
            auth_max_failures: 10,
            auth_window_secs: 300,
            replay_queue_events: 128,
            replay_queue_bytes: 1024 * 1024,
            claim_lapse_ms: 10_000,
            ping_interval_secs: 30,
            idle_timeout_secs: 0,
        }
    }
}

impl WsConfig {
    fn from_env() -> Result<Self, String> {
        let d = Self::default();
        Ok(Self {
            max_connections: env_u64("LAVALINK_WS_MAX_CONNECTIONS", d.max_connections as u64)?
                as usize,
            writer_queue_messages: env_u64(
                "LAVALINK_WS_WRITER_QUEUE_MESSAGES",
                d.writer_queue_messages as u64,
            )? as usize,
            writer_queue_bytes: env_u64(
                "LAVALINK_WS_WRITER_QUEUE_BYTES",
                d.writer_queue_bytes as u64,
            )? as usize,
            slow_client_ms: env_u64("LAVALINK_WS_SLOW_CLIENT_MS", d.slow_client_ms)?,
            max_message_bytes: env_u64("LAVALINK_WS_MAX_MESSAGE_BYTES", d.max_message_bytes as u64)?
                as usize,
            max_frame_bytes: env_u64("LAVALINK_WS_MAX_FRAME_BYTES", d.max_frame_bytes as u64)?
                as usize,
            auth_max_failures: env_u64("LAVALINK_WS_AUTH_MAX_FAILURES", d.auth_max_failures as u64)?
                as u32,
            auth_window_secs: env_u64("LAVALINK_WS_AUTH_WINDOW_SECS", d.auth_window_secs)?,
            replay_queue_events: env_u64(
                "LAVALINK_WS_REPLAY_QUEUE_EVENTS",
                d.replay_queue_events as u64,
            )? as usize,
            replay_queue_bytes: env_u64(
                "LAVALINK_WS_REPLAY_QUEUE_BYTES",
                d.replay_queue_bytes as u64,
            )? as usize,
            claim_lapse_ms: env_u64("LAVALINK_WS_CLAIM_LAPSE_MS", d.claim_lapse_ms)?,
            ping_interval_secs: env_u64("LAVALINK_WS_PING_INTERVAL_SECS", d.ping_interval_secs)?,
            idle_timeout_secs: env_u64("LAVALINK_WS_IDLE_TIMEOUT_SECS", d.idle_timeout_secs)?,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub password: String,
    pub all_sources_disabled: bool,
    pub player_update_interval_secs: u64,
    pub connect_timeout_ms: u64,
    pub filters: Vec<String>,
    pub ws: WsConfig,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let bind_addr = std::env::var("LAVALINK_BIND")
            .unwrap_or_else(|_| DEFAULT_BIND.to_owned())
            .parse::<SocketAddr>()
            .map_err(|_| "LAVALINK_BIND must be a host:port address".to_owned())?;

        let password = std::env::var("LAVALINK_PASSWORD")
            .map_err(|_| "LAVALINK_PASSWORD is required".to_owned())?;
        if password.is_empty() {
            return Err("LAVALINK_PASSWORD must not be empty".to_owned());
        }

        let all_sources_disabled = env_bool("LAVALINK_ALL_SOURCES_DISABLED", true)?;
        let player_update_interval_secs = env_u64("LAVALINK_PLAYER_UPDATE_INTERVAL_SECS", 5)?;
        let connect_timeout_ms = env_u64("LAVALINK_CONNECT_TIMEOUT_MS", 3000)?;
        let ws = WsConfig::from_env()?;

        Ok(Self {
            bind_addr,
            password,
            all_sources_disabled,
            player_update_interval_secs,
            connect_timeout_ms,
            filters: DEFAULT_FILTERS
                .iter()
                .map(|value| (*value).to_owned())
                .collect(),
            ws,
        })
    }
}

fn env_bool(key: &str, default: bool) -> Result<bool, String> {
    match std::env::var(key) {
        Ok(value) => match value.to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" => Ok(false),
            _ => Err(format!("{key} must be a boolean")),
        },
        Err(std::env::VarError::NotPresent) => Ok(default),
        Err(error) => Err(format!("read {key}: {error}")),
    }
}

fn env_u64(key: &str, default: u64) -> Result<u64, String> {
    match std::env::var(key) {
        Ok(value) => value
            .parse::<u64>()
            .map_err(|_| format!("{key} must be a non-negative integer")),
        Err(std::env::VarError::NotPresent) => Ok(default),
        Err(error) => Err(format!("read {key}: {error}")),
    }
}

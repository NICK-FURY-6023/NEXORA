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
    pub max_sessions: usize,
    pub max_resumable_sessions: usize,
    pub max_players: usize,
    pub max_players_per_session: usize,
    pub max_inbound_messages: u32,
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
            max_sessions: 10_000,
            max_resumable_sessions: 2_000,
            max_players: 1_024,
            max_players_per_session: 32,
            max_inbound_messages: 64,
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

fn env_lookup(key: &str) -> Result<Option<String>, String> {
    match std::env::var(key) {
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(error) => Err(format!("read {key}: {error}")),
    }
}

fn bounded_u64(
    key: &str,
    get: &impl Fn(&str) -> Result<Option<String>, String>,
    default: u64,
    min: u64,
    max: u64,
) -> Result<u64, String> {
    let value = match get(key)? {
        Some(raw) => raw
            .parse::<u64>()
            .map_err(|_| format!("{key} must be a non-negative integer"))?,
        None => default,
    };
    if value < min || value > max {
        return Err(format!("{key} must be between {min} and {max}"));
    }
    Ok(value)
}

impl WsConfig {
    fn parse(get: &impl Fn(&str) -> Result<Option<String>, String>) -> Result<Self, String> {
        let d = Self::default();
        let max_connections = bounded_u64(
            "LAVALINK_WS_MAX_CONNECTIONS",
            get,
            d.max_connections as u64,
            1,
            65_536,
        )? as usize;
        let max_sessions = bounded_u64(
            "LAVALINK_WS_MAX_SESSIONS",
            get,
            d.max_sessions as u64,
            1,
            1_000_000,
        )? as usize;
        let max_resumable_sessions = bounded_u64(
            "LAVALINK_WS_MAX_RESUMABLE_SESSIONS",
            get,
            d.max_resumable_sessions as u64,
            1,
            1_000_000,
        )? as usize;
        if max_resumable_sessions > max_sessions {
            return Err(
                "LAVALINK_WS_MAX_RESUMABLE_SESSIONS must not exceed LAVALINK_WS_MAX_SESSIONS"
                    .to_owned(),
            );
        }
        let max_players = bounded_u64(
            "LAVALINK_MAX_PLAYERS",
            get,
            d.max_players as u64,
            1,
            1_000_000,
        )? as usize;
        let max_players_per_session = bounded_u64(
            "LAVALINK_MAX_PLAYERS_PER_SESSION",
            get,
            d.max_players_per_session as u64,
            1,
            1_000_000,
        )? as usize;
        if max_players_per_session > max_players {
            return Err(
                "LAVALINK_MAX_PLAYERS_PER_SESSION must not exceed LAVALINK_MAX_PLAYERS".to_owned(),
            );
        }
        let max_inbound_messages = bounded_u64(
            "LAVALINK_WS_MAX_INBOUND_MESSAGES",
            get,
            d.max_inbound_messages as u64,
            1,
            1_000_000,
        )? as u32;
        let writer_queue_messages = bounded_u64(
            "LAVALINK_WS_WRITER_QUEUE_MESSAGES",
            get,
            d.writer_queue_messages as u64,
            1,
            65_536,
        )? as usize;
        let writer_queue_bytes = bounded_u64(
            "LAVALINK_WS_WRITER_QUEUE_BYTES",
            get,
            d.writer_queue_bytes as u64,
            1,
            256 * 1024 * 1024,
        )? as usize;
        let slow_client_ms = bounded_u64(
            "LAVALINK_WS_SLOW_CLIENT_MS",
            get,
            d.slow_client_ms,
            1,
            600_000,
        )?;
        let max_message_bytes = bounded_u64(
            "LAVALINK_WS_MAX_MESSAGE_BYTES",
            get,
            d.max_message_bytes as u64,
            1,
            16 * 1024 * 1024,
        )? as usize;
        let max_frame_bytes = bounded_u64(
            "LAVALINK_WS_MAX_FRAME_BYTES",
            get,
            d.max_frame_bytes as u64,
            1,
            16 * 1024 * 1024,
        )? as usize;
        if max_frame_bytes > max_message_bytes {
            return Err(
                "LAVALINK_WS_MAX_FRAME_BYTES must not exceed LAVALINK_WS_MAX_MESSAGE_BYTES"
                    .to_owned(),
            );
        }
        let auth_max_failures = bounded_u64(
            "LAVALINK_WS_AUTH_MAX_FAILURES",
            get,
            d.auth_max_failures as u64,
            1,
            1_000_000,
        )? as u32;
        let auth_window_secs = bounded_u64(
            "LAVALINK_WS_AUTH_WINDOW_SECS",
            get,
            d.auth_window_secs,
            1,
            86_400,
        )?;
        let replay_queue_events = bounded_u64(
            "LAVALINK_WS_REPLAY_QUEUE_EVENTS",
            get,
            d.replay_queue_events as u64,
            0,
            1_000_000,
        )? as usize;
        let replay_queue_bytes = bounded_u64(
            "LAVALINK_WS_REPLAY_QUEUE_BYTES",
            get,
            d.replay_queue_bytes as u64,
            0,
            256 * 1024 * 1024,
        )? as usize;
        let claim_lapse_ms = bounded_u64(
            "LAVALINK_WS_CLAIM_LAPSE_MS",
            get,
            d.claim_lapse_ms,
            1,
            600_000,
        )?;
        let ping_interval_secs = bounded_u64(
            "LAVALINK_WS_PING_INTERVAL_SECS",
            get,
            d.ping_interval_secs,
            1,
            3_600,
        )?;
        let idle_timeout_secs = bounded_u64(
            "LAVALINK_WS_IDLE_TIMEOUT_SECS",
            get,
            d.idle_timeout_secs,
            0,
            86_400,
        )?;
        Ok(Self {
            max_connections,
            max_sessions,
            max_resumable_sessions,
            max_players,
            max_players_per_session,
            max_inbound_messages,
            writer_queue_messages,
            writer_queue_bytes,
            slow_client_ms,
            max_message_bytes,
            max_frame_bytes,
            auth_max_failures,
            auth_window_secs,
            replay_queue_events,
            replay_queue_bytes,
            claim_lapse_ms,
            ping_interval_secs,
            idle_timeout_secs,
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
        Self::parse(&env_lookup)
    }

    fn parse(get: &impl Fn(&str) -> Result<Option<String>, String>) -> Result<Self, String> {
        let bind_addr = get("LAVALINK_BIND")?
            .unwrap_or_else(|| DEFAULT_BIND.to_owned())
            .parse::<SocketAddr>()
            .map_err(|_| "LAVALINK_BIND must be a host:port address".to_owned())?;

        let password =
            get("LAVALINK_PASSWORD")?.ok_or_else(|| "LAVALINK_PASSWORD is required".to_owned())?;
        if password.is_empty() {
            return Err("LAVALINK_PASSWORD must not be empty".to_owned());
        }

        let all_sources_disabled = env_bool(get, "LAVALINK_ALL_SOURCES_DISABLED", true)?;
        let player_update_interval_secs =
            bounded_u64("LAVALINK_PLAYER_UPDATE_INTERVAL_SECS", get, 5, 1, 3_600)?;
        let connect_timeout_ms = bounded_u64("LAVALINK_CONNECT_TIMEOUT_MS", get, 3000, 1, 600_000)?;
        let ws = WsConfig::parse(get)?;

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

fn env_bool(
    get: &impl Fn(&str) -> Result<Option<String>, String>,
    key: &str,
    default: bool,
) -> Result<bool, String> {
    match get(key)? {
        Some(value) => match value.to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" => Ok(false),
            _ => Err(format!("{key} must be a boolean")),
        },
        None => Ok(default),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn parse_ws(pairs: &[(&str, &str)]) -> Result<WsConfig, String> {
        let map: HashMap<&str, &str> = pairs.iter().copied().collect();
        WsConfig::parse(&|key| Ok(map.get(key).map(|value| (*value).to_owned())))
    }

    #[test]
    fn defaults_and_zero_or_extreme_values() {
        let d = parse_ws(&[]).expect("defaults");
        assert_eq!(d.max_connections, 256);
        assert_eq!(d.max_sessions, 10_000);
        assert_eq!(d.max_resumable_sessions, 2_000);
        assert_eq!(d.max_players, 1_024);
        assert_eq!(d.max_players_per_session, 32);
        assert_eq!(d.max_inbound_messages, 64);
        assert_eq!(d.auth_max_failures, 10);
        assert_eq!(d.auth_window_secs, 300);
        assert_eq!(d.ping_interval_secs, 30);
        assert_eq!(d.idle_timeout_secs, 0);

        let positive_keys = [
            "LAVALINK_WS_MAX_CONNECTIONS",
            "LAVALINK_WS_WRITER_QUEUE_MESSAGES",
            "LAVALINK_WS_WRITER_QUEUE_BYTES",
            "LAVALINK_WS_SLOW_CLIENT_MS",
            "LAVALINK_WS_MAX_MESSAGE_BYTES",
            "LAVALINK_WS_MAX_FRAME_BYTES",
            "LAVALINK_WS_AUTH_MAX_FAILURES",
            "LAVALINK_WS_AUTH_WINDOW_SECS",
            "LAVALINK_WS_CLAIM_LAPSE_MS",
            "LAVALINK_WS_PING_INTERVAL_SECS",
        ];
        for key in positive_keys {
            assert!(parse_ws(&[(key, "0")]).is_err(), "{key}=0");
            assert!(
                parse_ws(&[(key, "18446744073709551615")]).is_err(),
                "{key}=u64::MAX"
            );
        }
        assert!(parse_ws(&[("LAVALINK_WS_MAX_SESSIONS", "0")]).is_err());
        assert!(parse_ws(&[("LAVALINK_WS_MAX_SESSIONS", "not-a-number")]).is_err());
        assert!(parse_ws(&[("LAVALINK_WS_MAX_RESUMABLE_SESSIONS", "0")]).is_err());
        assert!(parse_ws(&[("LAVALINK_WS_MAX_SESSIONS", "18446744073709551615")]).is_err());
        assert!(
            parse_ws(&[("LAVALINK_WS_MAX_RESUMABLE_SESSIONS", "18446744073709551615")]).is_err()
        );
        assert!(parse_ws(&[
            ("LAVALINK_WS_MAX_SESSIONS", "10"),
            ("LAVALINK_WS_MAX_RESUMABLE_SESSIONS", "11"),
        ])
        .is_err());
        assert!(parse_ws(&[
            ("LAVALINK_WS_MAX_SESSIONS", "10"),
            ("LAVALINK_WS_MAX_RESUMABLE_SESSIONS", "10"),
        ])
        .is_ok());
        assert!(parse_ws(&[("LAVALINK_WS_MAX_CONNECTIONS", "65537")]).is_err());
        assert!(parse_ws(&[("LAVALINK_WS_MAX_CONNECTIONS", "not-a-number")]).is_err());
        assert!(parse_ws(&[
            ("LAVALINK_WS_MAX_MESSAGE_BYTES", "1024"),
            ("LAVALINK_WS_MAX_FRAME_BYTES", "2048"),
        ])
        .is_err());
        assert!(parse_ws(&[
            ("LAVALINK_WS_REPLAY_QUEUE_EVENTS", "0"),
            ("LAVALINK_WS_REPLAY_QUEUE_BYTES", "0"),
            ("LAVALINK_WS_IDLE_TIMEOUT_SECS", "0"),
        ])
        .is_ok());
        assert!(parse_ws(&[("LAVALINK_WS_IDLE_TIMEOUT_SECS", "18446744073709551615")]).is_err());
        let max = parse_ws(&[
            ("LAVALINK_WS_MAX_CONNECTIONS", "65536"),
            ("LAVALINK_WS_AUTH_WINDOW_SECS", "86400"),
            ("LAVALINK_WS_PING_INTERVAL_SECS", "3600"),
        ])
        .expect("boundaries");
        assert_eq!(max.max_connections, 65_536);
        assert_eq!(max.auth_window_secs, 86_400);
    }

    #[test]
    fn top_level_env_validation_rejects_zero_and_extreme() {
        let parse = |extra: &[(&str, &str)]| {
            let mut map: HashMap<String, String> = HashMap::new();
            map.insert("LAVALINK_PASSWORD".to_owned(), "secret".to_owned());
            for (key, value) in extra {
                map.insert((*key).to_owned(), (*value).to_owned());
            }
            Config::parse(&|key| Ok(map.get(key).cloned()))
        };
        assert!(parse(&[]).is_ok());
        assert!(parse(&[("LAVALINK_PLAYER_UPDATE_INTERVAL_SECS", "0")]).is_err());
        assert!(parse(&[(
            "LAVALINK_PLAYER_UPDATE_INTERVAL_SECS",
            "18446744073709551615"
        )])
        .is_err());
        assert!(parse(&[("LAVALINK_CONNECT_TIMEOUT_MS", "0")]).is_err());
        assert!(parse(&[("LAVALINK_WS_MAX_CONNECTIONS", "0")]).is_err());
    }
}

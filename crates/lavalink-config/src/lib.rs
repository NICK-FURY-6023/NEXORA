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

#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub password: String,
    pub all_sources_disabled: bool,
    pub player_update_interval_secs: u64,
    pub connect_timeout_ms: u64,
    pub filters: Vec<String>,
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

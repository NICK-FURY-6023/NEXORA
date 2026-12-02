// Zero-config startup: all knobs come from the environment (or built-in defaults).

use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;
use base64::Engine;

const DEFAULT_PORT: u16 = 8080;
const DEFAULT_BIND: &str = "127.0.0.1";
const DEFAULT_SESSION_TIMEOUT: u64 = 60;

#[derive(Clone)]
pub struct Config {
    pub bind: String,
    pub port: u16,
    pub password: Option<String>,
    pub session_timeout: u64,
    pub voice_enabled: bool,
    pub data_dir: PathBuf,
    pub log_level: String,
}

impl Config {
    pub fn from_env() -> Self {
        let password = env::var("NEXORA_SERVER_PASSWORD").ok();
        let port: u16 = env::var("NEXORA_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(DEFAULT_PORT);
        let bind = env::var("NEXORA_BIND").unwrap_or_else(|_| DEFAULT_BIND.to_string());
        let session_timeout: u64 = env::var("NEXORA_SESSION_TIMEOUT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(DEFAULT_SESSION_TIMEOUT);
        let voice_enabled = env::var("NEXORA_VOICE").unwrap_or_else(|_| "1".to_string()) != "0";
        let data_dir = env::var("NEXORA_DATA_DIR")
            .unwrap_or_else(|_| ".data".to_string())
            .into();

        Self {
            bind,
            port,
            password,
            session_timeout,
            voice_enabled,
            data_dir,
            log_level: env::var("NEXORA_LOG").unwrap_or_else(|_| "info".to_string()),
        }
    }

    pub fn addr(&self) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], self.port))
    }
}

/// Random first-run bearer password when the caller wants a credential.
pub fn first_run_password() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).unwrap();
    base64::engine::general_purpose::STANDARD.encode(&bytes)
}

/// Unique, filesystem-safe session id.
pub(crate) fn session_id() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).unwrap();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&bytes)
}

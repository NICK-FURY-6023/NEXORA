//! Session configuration.

use serde::{Deserialize, Serialize};

/// Session configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionConfig {
    /// Default session ID
    #[serde(default = "default_session_id")]
    pub default_id: String,

    /// Session timeout in seconds
    #[serde(default = "default_session_timeout")]
    pub timeout_seconds: u64,
}

fn default_session_id() -> String {
    "main".to_string()
}

fn default_session_timeout() -> u64 {
    30
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            default_id: default_session_id(),
            timeout_seconds: default_session_timeout(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_config_default() {
        let config = SessionConfig::default();
        assert_eq!(config.default_id, "main");
        assert_eq!(config.timeout_seconds, 30);
    }
}
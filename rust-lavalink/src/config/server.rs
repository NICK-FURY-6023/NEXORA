//! Server configuration (host, port, password, address, SSL, CORS, rate limiting).

use serde::{Deserialize, Serialize};

/// Server configuration matching Lavalink v4 server block.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// Bind address
    pub host: String,
    /// Bind port
    pub port: u16,
    /// Public address (for cluster communication)
    pub address: String,
    /// Password for authentication
    pub password: String,
    /// Enable SSL/TLS
    #[serde(default)]
    pub ssl: SslConfig,
    /// CORS configuration
    #[serde(default)]
    pub cors: CorsConfig,
    /// Rate limiting configuration
    #[serde(default)]
    pub rate_limit: RateLimitConfig,
}

/// SSL/TLS configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SslConfig {
    /// Enable SSL
    #[serde(default)]
    pub enabled: bool,
    /// Path to certificate file
    #[serde(default)]
    pub certificate: String,
    /// Path to private key file
    #[serde(default)]
    pub key: String,
    /// Let's Encrypt auto-renewal
    #[serde(default)]
    pub lets_encrypt: bool,
}

impl Default for SslConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            certificate: String::new(),
            key: String::new(),
            lets_encrypt: false,
        }
    }
}

/// CORS configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorsConfig {
    /// Enable CORS
    #[serde(default)]
    pub enabled: bool,
    /// Allowed origins
    #[serde(default)]
    pub allowed_origins: Vec<String>,
}

impl Default for CorsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            allowed_origins: vec!["*".to_string()],
        }
    }
}

/// Rate limiting configuration
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RateLimitConfig {
    /// Enable rate limiting
    #[serde(default)]
    pub enabled: bool,
    /// Requests per second per IP
    #[serde(default = "default_req_per_sec")]
    pub requests_per_second: u32,
    /// Max burst
    #[serde(default = "default_burst")]
    pub burst: u32,
}

fn default_req_per_sec() -> u32 {
    100
}

fn default_burst() -> u32 {
    200
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 2333,
            address: String::new(),
            password: "youshallnotpass".to_string(),
            ssl: SslConfig::default(),
            cors: CorsConfig::default(),
            rate_limit: RateLimitConfig::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_server_default() {
        let config = ServerConfig::default();
        assert_eq!(config.host, "0.0.0.0");
        assert_eq!(config.port, 2333);
        assert_eq!(config.password, "youshallnotpass");
    }
}
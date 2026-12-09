//! Error types matching Lavalink v4 schema exactly.
//!
//! Lavalink v4 error responses include: severity, message, and optional exception details.

use thiserror::Error;

/// Severity levels for Lavalink errors, matching the v4 API schema.
#[derive(Debug, Clone, PartialEq, Eq, strum::Display, strum::EnumString)]
pub enum ErrorSeverity {
    /// Common error - expected, recoverable
    Common,
    /// Severe error - unexpected, may require intervention
    Severe,
}

impl serde::Serialize for ErrorSeverity {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            ErrorSeverity::Common => serializer.serialize_str("COMMON"),
            ErrorSeverity::Severe => serializer.serialize_str("SEVERE"),
        }
    }
}

impl<'de> serde::Deserialize<'de> for ErrorSeverity {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        match s.as_str() {
            "COMMON" => Ok(ErrorSeverity::Common),
            "SEVERE" => Ok(ErrorSeverity::Severe),
            _ => Err(serde::de::Error::custom(format!("Unknown severity: {}", s))),
        }
    }
}

/// Exception details for Lavalink error responses.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExceptionDetail {
    /// The error message
    pub message: String,
    /// Severity of the error
    #[serde(rename = "severity")]
    pub severity: ErrorSeverity,
    /// Optional cause exception
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<Box<ExceptionDetail>>,
}

/// Main Lavalink error type.
#[derive(Debug, Error)]
pub enum LavalinkError {
    /// Configuration error
    #[error("Configuration error: {0}")]
    Config(String),

    /// Audio decoding error
    #[error("Audio decode error: {0}")]
    AudioDecode(String),

    /// Audio encoding error
    #[error("Audio encode error: {0}")]
    AudioEncode(String),

    /// Filter processing error
    #[error("Filter error: {0}")]
    Filter(String),

    /// Voice gateway error
    #[error("Voice gateway error: {0}")]
    VoiceGateway(String),

    /// Voice UDP error
    #[error("Voice UDP error: {0}")]
    VoiceUdp(String),

    /// Encryption error (DAVE)
    #[error("Encryption error: {0}")]
    Encryption(String),

    /// Source loading error
    #[error("Source error: {0}")]
    Source(String),

    /// Session management error
    #[error("Session error: {0}")]
    Session(String),

    /// Player not found
    #[error("Player not found for guild: {0}")]
    PlayerNotFound(String),

    /// Session not found
    #[error("Session not found: {0}")]
    SessionNotFound(String),

    /// WebSocket error
    #[error("WebSocket error: {0}")]
    WebSocket(String),

    /// HTTP client error
    #[error("HTTP error: {0}")]
    Http(String),

    /// IO error
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// Serde JSON error
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// Serde YAML error
    #[error("YAML error: {0}")]
    Yaml(#[from] serde_yaml::Error),

    /// TLS error
    #[error("TLS error: {0}")]
    Tls(String),

    /// Plugin error
    #[error("Plugin error: {0}")]
    Plugin(String),

    /// Rate limit exceeded
    #[error("Rate limit exceeded")]
    RateLimitExceeded,

    /// Authentication failed
    #[error("Authentication failed")]
    AuthFailed,

    /// Invalid input
    #[error("Invalid input: {0}")]
    InvalidInput(String),

    /// Internal error
    #[error("Internal error: {0}")]
    Internal(String),

    /// Not implemented yet
    #[error("Not implemented: {0}")]
    NotImplemented(String),
}

impl From<LavalinkError> for ExceptionDetail {
    fn from(err: LavalinkError) -> Self {
        let (message, severity) = match err {
            LavalinkError::AuthFailed => ("Authentication failed".to_string(), ErrorSeverity::Severe),
            LavalinkError::RateLimitExceeded => ("Rate limit exceeded".to_string(), ErrorSeverity::Common),
            LavalinkError::PlayerNotFound(_) => ("Player not found".to_string(), ErrorSeverity::Common),
            LavalinkError::SessionNotFound(_) => ("Session not found".to_string(), ErrorSeverity::Common),
            LavalinkError::InvalidInput(msg) => (msg, ErrorSeverity::Common),
            LavalinkError::AudioDecode(msg) => (msg, ErrorSeverity::Common),
            LavalinkError::AudioEncode(msg) => (msg, ErrorSeverity::Common),
            LavalinkError::VoiceGateway(msg) => (msg, ErrorSeverity::Severe),
            LavalinkError::Encryption(msg) => (msg, ErrorSeverity::Severe),
            LavalinkError::Config(msg) => (msg, ErrorSeverity::Severe),
            LavalinkError::Source(msg) => (msg, ErrorSeverity::Common),
            LavalinkError::Session(msg) => (msg, ErrorSeverity::Common),
            LavalinkError::Filter(msg) => (msg, ErrorSeverity::Common),
            LavalinkError::WebSocket(msg) => (msg, ErrorSeverity::Common),
            LavalinkError::Http(msg) => (msg, ErrorSeverity::Common),
            LavalinkError::Tls(msg) => (msg, ErrorSeverity::Severe),
            LavalinkError::Plugin(msg) => (msg, ErrorSeverity::Common),
            LavalinkError::Io(e) => (e.to_string(), ErrorSeverity::Common),
            LavalinkError::Json(e) => (e.to_string(), ErrorSeverity::Common),
            LavalinkError::Yaml(e) => (e.to_string(), ErrorSeverity::Common),
            LavalinkError::NotImplemented(msg) => (msg, ErrorSeverity::Common),
            LavalinkError::Internal(msg) => (msg, ErrorSeverity::Severe),
            LavalinkError::VoiceUdp(msg) => (msg, ErrorSeverity::Common),
        };

        ExceptionDetail {
            message,
            severity,
            cause: None,
        }
    }
}

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

/// Result type alias for Lavalink operations.
pub type Result<T> = std::result::Result<T, LavalinkError>;

impl IntoResponse for LavalinkError {
    fn into_response(self) -> Response {
        let (status, error_detail) = match &self {
            LavalinkError::AuthFailed => (StatusCode::UNAUTHORIZED, "Authentication failed"),
            LavalinkError::RateLimitExceeded => (StatusCode::TOO_MANY_REQUESTS, "Rate limit exceeded"),
            LavalinkError::PlayerNotFound(_) => (StatusCode::NOT_FOUND, "Player not found"),
            LavalinkError::SessionNotFound(_) => (StatusCode::NOT_FOUND, "Session not found"),
            LavalinkError::InvalidInput(_) => (StatusCode::BAD_REQUEST, "Invalid input"),
            _ => (StatusCode::INTERNAL_SERVER_ERROR, "Internal error"),
        };

        let body = json!({
            "status": status.as_u16(),
            "message": error_detail,
            "exception": {
                "message": error_detail,
                "severity": "COMMON"
            }
        });

        (status, Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_serialization() {
        let err = LavalinkError::AuthFailed;
        let detail: ExceptionDetail = err.into();
        assert_eq!(detail.message, "Authentication failed");
        assert_eq!(detail.severity, ErrorSeverity::Severe);
    }

    #[test]
    fn test_error_severity_serialization() {
        let json = serde_json::to_string(&ErrorSeverity::Common).unwrap();
        assert_eq!(json, "\"COMMON\"");

        let json = serde_json::to_string(&ErrorSeverity::Severe).unwrap();
        assert_eq!(json, "\"SEVERE\"");
    }
}
//! Lavalink-compatible HTTP and protocol error types.

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use thiserror::Error;

/// Severity of a Lavalink exception.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// A normal, expected failure.
    Common,
    /// A failure that may indicate invalid or unexpected client input.
    Suspicious,
    /// A server or protocol failure.
    Fault,
}

/// Lavalink-compatible exception payload.
///
/// Mirrors the upstream `Exception` object: `message`, `severity` and `cause`.
#[derive(Debug, Clone, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct LavalinkException {
    /// Human-readable error message.
    #[serde(default, deserialize_with = "null_to_empty")]
    pub message: String,
    /// Error severity.
    pub severity: Severity,
    /// Root cause of the failure.
    #[serde(default, deserialize_with = "null_to_empty")]
    pub cause: String,
}

impl LavalinkException {
    /// Create a common exception.
    #[must_use]
    pub fn common(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            severity: Severity::Common,
            cause: String::new(),
        }
    }

    /// Create a suspicious exception.
    #[must_use]
    pub fn suspicious(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            severity: Severity::Suspicious,
            cause: String::new(),
        }
    }

    /// Create a fault exception.
    #[must_use]
    pub fn fault(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            severity: Severity::Fault,
            cause: String::new(),
        }
    }

    /// Attach a root cause.
    #[must_use]
    pub fn with_cause(mut self, cause: impl Into<String>) -> Self {
        self.cause = cause.into();
        self
    }
}

/// Deserialize `null` as an empty string.
fn null_to_empty<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

/// Error returned by REST and WebSocket handlers.
#[derive(Debug, Error)]
pub enum ApiError {
    /// Invalid client request.
    #[error("{0}")]
    BadRequest(String),
    /// Authentication failed.
    #[error("{0}")]
    Unauthorized(String),
    /// Resource was not found.
    #[error("{0}")]
    NotFound(String),
    /// A conflict with current resource state.
    #[error("{0}")]
    Conflict(String),
    /// Request rate limit was exceeded.
    #[error("{0}")]
    RateLimited(String),
    /// The client is not permitted to access this resource.
    #[error("{0}")]
    Forbidden(String),
    /// Internal server failure.
    #[error("{0}")]
    Internal(String),
    /// Lavalink-compatible exception.
    #[error("{0}")]
    Exception(#[from] LavalinkException),
}

impl ApiError {
    /// HTTP status corresponding to this error.
    #[must_use]
    pub fn status(&self) -> StatusCode {
        match self {
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::RateLimited(_) => StatusCode::TOO_MANY_REQUESTS,
            Self::Forbidden(_) => StatusCode::FORBIDDEN,
            Self::Internal(_) | Self::Exception(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// Human-readable message for this error.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Exception(exception) => exception.message.clone(),
            Self::BadRequest(message)
            | Self::Unauthorized(message)
            | Self::NotFound(message)
            | Self::Conflict(message)
            | Self::RateLimited(message)
            | Self::Forbidden(message)
            | Self::Internal(message) => message.clone(),
        }
    }

    /// Convert this error into Lavalink's exception payload.
    #[must_use]
    pub fn exception(&self) -> LavalinkException {
        match self {
            Self::Exception(exception) => exception.clone(),
            _ => LavalinkException::common(self.message()),
        }
    }

    /// Convert this error into Lavalink's error response body.
    #[must_use]
    pub fn body(&self, path: &str) -> Value {
        let status = self.status();
        json!({
            "timestamp": chrono::Utc::now().timestamp_millis(),
            "status": status.as_u16(),
            "error": status.canonical_reason().unwrap_or("Error"),
            "message": self.message(),
            "path": path,
        })
    }
}

/// Marker extension carrying the error body so a middleware layer can attach
/// the request path.
#[derive(Debug, Clone)]
pub struct ErrorBody(pub Value);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();
        let body = self.body("");
        let mut response = (status, Json(body.clone())).into_response();
        response.extensions_mut().insert(ErrorBody(body));
        response
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(error: anyhow::Error) -> Self {
        Self::Internal(error.to_string())
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(error: serde_json::Error) -> Self {
        Self::Internal(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rest_error_body_matches_the_upstream_shape() {
        let error = ApiError::NotFound("Session not found".to_owned());
        let body = error.body("/v4/sessions/main/players/1");
        assert_eq!(body["status"], 404);
        assert_eq!(body["error"], "Not Found");
        assert_eq!(body["message"], "Session not found");
        assert_eq!(body["path"], "/v4/sessions/main/players/1");
        assert!(body["timestamp"].is_i64());
    }

    #[test]
    fn exception_payload_matches_the_upstream_shape() {
        let exception = LavalinkException::fault("boom").with_cause("root");
        let encoded = serde_json::to_value(&exception).expect("exception should serialize");
        assert_eq!(encoded["message"], "boom");
        assert_eq!(encoded["severity"], "fault");
        assert_eq!(encoded["cause"], "root");
    }
}

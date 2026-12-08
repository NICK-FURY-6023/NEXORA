//! Lavalink-compatible HTTP and protocol error types.

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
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
#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[error("{message}")]
pub struct LavalinkException {
    /// Error severity.
    pub severity: Severity,
    /// Human-readable error message.
    pub message: String,
    /// Optional root cause.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
}

impl LavalinkException {
    /// Create a common exception.
    #[must_use]
    pub fn common(message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Common,
            message: message.into(),
            cause: None,
        }
    }

    /// Create a suspicious exception.
    #[must_use]
    pub fn suspicious(message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Suspicious,
            message: message.into(),
            cause: None,
        }
    }

    /// Create a fault exception.
    #[must_use]
    pub fn fault(message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Fault,
            message: message.into(),
            cause: None,
        }
    }

    /// Attach a root cause.
    #[must_use]
    pub fn with_cause(mut self, cause: impl Into<String>) -> Self {
        self.cause = Some(cause.into());
        self
    }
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

    /// Convert this error into Lavalink's error response body.
    #[must_use]
    pub fn body(&self) -> Value {
        let exception = match self {
            Self::Exception(exception) => exception.clone(),
            Self::BadRequest(message)
            | Self::Unauthorized(message)
            | Self::NotFound(message)
            | Self::Conflict(message)
            | Self::RateLimited(message)
            | Self::Forbidden(message)
            | Self::Internal(message) => LavalinkException::common(message.clone()),
        };
        json!({ "error": exception })
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();
        (status, Json(self.body())).into_response()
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

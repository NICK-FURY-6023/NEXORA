//! JSON helpers used by the Lavalink protocol.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{de::DeserializeOwned, Serialize};

use crate::util::error::ApiError;

/// Serialize a value as compact JSON.
pub fn to_vec<T: Serialize>(value: &T) -> Result<Vec<u8>, ApiError> {
    serde_json::to_vec(value).map_err(|error| ApiError::Internal(error.to_string()))
}

/// Serialize a value as an indented JSON string.
pub fn to_string_pretty<T: Serialize>(value: &T) -> Result<String, ApiError> {
    serde_json::to_string_pretty(value).map_err(|error| ApiError::Internal(error.to_string()))
}

/// Deserialize JSON into a typed value.
pub fn from_slice<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, ApiError> {
    serde_json::from_slice(bytes).map_err(|error| ApiError::BadRequest(error.to_string()))
}

/// Encode bytes using standard padded base64.
#[must_use]
pub fn base64_encode(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

/// Decode standard padded base64.
pub fn base64_decode(value: &str) -> Result<Vec<u8>, ApiError> {
    STANDARD
        .decode(value)
        .map_err(|error| ApiError::BadRequest(format!("invalid base64: {error}")))
}

/// URL-safe unpadded base64, useful for identifiers.
#[must_use]
pub fn base64_url_encode(bytes: &[u8]) -> String {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Decode URL-safe base64 with or without padding.
pub fn base64_url_decode(value: &str) -> Result<Vec<u8>, ApiError> {
    use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
    URL_SAFE_NO_PAD
        .decode(value)
        .or_else(|_| URL_SAFE.decode(value))
        .map_err(|error| ApiError::BadRequest(format!("invalid base64url: {error}")))
}


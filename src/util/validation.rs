//! Identifier and URL validation.

use url::Url;

use crate::util::error::ApiError;

/// Validate a Discord snowflake.
///
/// # Errors
///
/// Returns an error for a zero or syntactically invalid snowflake.
pub fn validate_snowflake(value: u64) -> Result<(), ApiError> {
    if value == 0 {
        return Err(ApiError::BadRequest("ID must not be zero".to_owned()));
    }
    Ok(())
}

/// Validate and parse a session identifier.
///
/// # Errors
///
/// Returns an error for an empty or overlong session identifier.
pub fn validate_session_id(value: &str) -> Result<(), ApiError> {
    if value.is_empty() {
        return Err(ApiError::BadRequest(
            "session ID must not be empty".to_owned(),
        ));
    }
    if value.len() > 128 {
        return Err(ApiError::BadRequest(
            "session ID must be at most 128 bytes".to_owned(),
        ));
    }
    if !value
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || "-_:.".contains(character))
    {
        return Err(ApiError::BadRequest(
            "session ID contains unsupported characters".to_owned(),
        ));
    }
    Ok(())
}

/// Parse a source identifier as a URL.
///
/// # Errors
///
/// Returns an error when the identifier is not a valid HTTP(S) URL.
pub fn parse_http_url(value: &str) -> Result<Url, ApiError> {
    let url =
        Url::parse(value).map_err(|error| ApiError::BadRequest(format!("invalid URL: {error}")))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(ApiError::BadRequest(
            "only HTTP and HTTPS URLs are supported".to_owned(),
        ));
    }
    Ok(url)
}

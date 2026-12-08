//! HTTP authentication helpers.

use base64::{engine::general_purpose::STANDARD, Engine as _};

use crate::util::{constant_time_str_eq, error::ApiError};

/// Validate a Lavalink authorization header.
///
/// Lavalink clients traditionally send the password directly in the
/// `Authorization` header. Basic authentication is also accepted when the
/// configured password matches the Basic password component.
///
/// # Errors
///
/// Returns an error when the header is missing or invalid.
pub fn authorize(
    authorization: Option<&str>,
    expected_password: Option<&str>,
) -> Result<(), ApiError> {
    let Some(expected) = expected_password.filter(|password| !password.is_empty()) else {
        return Ok(());
    };
    let provided = authorization
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| ApiError::Unauthorized("missing Authorization header".to_owned()))?;
    if let Some(encoded) = provided
        .strip_prefix("Basic ")
        .or_else(|| provided.strip_prefix("basic "))
    {
        let decoded = STANDARD
            .decode(encoded.trim())
            .map_err(|_| ApiError::Unauthorized("invalid Basic authorization".to_owned()))?;
        let decoded = String::from_utf8(decoded)
            .map_err(|_| ApiError::Unauthorized("invalid Basic authorization".to_owned()))?;
        let password = decoded
            .split_once(':')
            .map(|(_, password)| password)
            .unwrap_or_default();
        if constant_time_str_eq(password, expected) {
            return Ok(());
        }
    }
    if constant_time_str_eq(provided, expected) {
        return Ok(());
    }
    Err(ApiError::Unauthorized(
        "invalid authorization credentials".to_owned(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_direct_and_basic_passwords() {
        assert!(authorize(Some("secret"), Some("secret")).is_ok());
        let basic = STANDARD.encode("anything:secret");
        assert!(authorize(Some(&format!("Basic {basic}")), Some("secret")).is_ok());
        assert!(authorize(Some("wrong"), Some("secret")).is_err());
    }
}

use std::sync::Arc;

use axum::{
    body::Body,
    extract::{Request, State},
    http::{header, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::state::AppState;

fn unauthenticated() -> Response {
    let mut response = (StatusCode::UNAUTHORIZED, Body::empty()).into_response();
    response.headers_mut().insert(
        header::HeaderName::from_static("lavalink-api-version"),
        header::HeaderValue::from_static("4"),
    );
    response
}

fn forbidden() -> Response {
    let mut response = (StatusCode::FORBIDDEN, Body::empty()).into_response();
    response.headers_mut().insert(
        header::HeaderName::from_static("lavalink-api-version"),
        header::HeaderValue::from_static("4"),
    );
    response
}

pub fn constant_time_eq(provided: &str, expected: &str) -> bool {
    let (a, b) = (provided.as_bytes(), expected.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Bearer authentication middleware.
///
/// The reference compares the raw Authorization header to the configured
/// password. Missing -> 401 empty; present but different/empty -> 403 empty.
pub async fn auth(State(state): State<Arc<AppState>>, request: Request, next: Next) -> Response {
    let path = request.uri().path();
    if path == "/error" || path == "/v4/websocket" {
        return next.run(request).await;
    }

    match request.headers().get(header::AUTHORIZATION) {
        None => unauthenticated(),
        Some(value) => {
            let valid = value
                .to_str()
                .ok()
                .is_some_and(|v| constant_time_eq(v, state.config.password.as_str()));
            if valid {
                next.run(request).await
            } else {
                forbidden()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::constant_time_eq;

    #[test]
    fn constant_time_equality_correctness() {
        assert!(constant_time_eq("secret", "secret"));
        assert!(!constant_time_eq("secret", "secreT"));
        assert!(!constant_time_eq("secret", "sec"));
        assert!(!constant_time_eq("", "x"));
        assert!(constant_time_eq("", ""));
    }
}

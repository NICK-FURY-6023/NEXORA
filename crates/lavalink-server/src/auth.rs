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
            let valid = value.to_str().ok() == Some(state.config.password.as_str());
            if valid {
                next.run(request).await
            } else {
                forbidden()
            }
        }
    }
}

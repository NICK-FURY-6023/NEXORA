//! Authentication, allowlist, and rate-limit middleware.

use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
};

use axum::{
    body::Body,
    extract::{ConnectInfo, Request, State},
    middleware::Next,
    response::Response,
};
use serde_json::json;

use crate::{
    api::AppState,
    util::{
        auth::authorize,
        error::{ApiError, ErrorBody},
    },
};

/// Attach the request path to error bodies produced by [`ApiError`].
///
/// Upstream Lavalink reports the requested path alongside the status and
/// message, so the path is filled in here rather than in every handler.
pub async fn error_path_middleware(request: Request, next: Next) -> Response {
    let path = request.uri().path().to_owned();
    let mut response = next.run(request).await;
    let Some(mut body) = response
        .extensions_mut()
        .remove::<ErrorBody>()
        .map(|body| body.0)
    else {
        return response;
    };
    if let Some(object) = body.as_object_mut() {
        object.insert("path".to_owned(), json!(path));
    }
    *response.body_mut() = Body::from(serde_json::to_vec(&body).unwrap_or_default());
    response
}

/// Apply node-wide request security controls.
pub async fn security_middleware(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let path = request.uri().path();
    let is_public = matches!(path, "/health" | "/version");

    if request.method() != axum::http::Method::OPTIONS && !is_public {
        let source_ip = request
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map_or_else(|| "127.0.0.1".to_owned(), |info| info.0.ip().to_string());

        enforce_allowlist(&state, &source_ip)?;

        let authorization = request
            .headers()
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok());
        authorize(authorization, state.config.server.password.as_deref())?;

        if !state.rate_limiter.check(&source_ip) {
            return Err(ApiError::RateLimited(
                "request rate limit exceeded".to_owned(),
            ));
        }
    }

    Ok(next.run(request).await)
}

fn enforce_allowlist(state: &AppState, source_ip: &str) -> Result<(), ApiError> {
    if state.config.server.whitelist.is_empty() {
        return Ok(());
    }
    let source_ip: IpAddr = source_ip
        .parse()
        .map_err(|_| ApiError::Forbidden("client IP address could not be determined".to_owned()))?;
    let allowed = state
        .config
        .server
        .whitelist
        .iter()
        .filter_map(|entry| entry.parse::<IpAddr>().ok())
        .any(|allowed| allowed == source_ip);
    if allowed {
        Ok(())
    } else {
        Err(ApiError::Forbidden(
            "client IP address is not allowed".to_owned(),
        ))
    }
}

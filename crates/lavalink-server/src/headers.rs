use axum::{extract::Request, http::header, middleware::Next, response::Response};

/// Add the compatibility API version header to every response, including errors.
pub async fn add_api_version(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        header::HeaderName::from_static("lavalink-api-version"),
        header::HeaderValue::from_static("4"),
    );
    response
}

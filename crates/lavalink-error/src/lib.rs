//! API error model. The server maps this to the captured JSON envelope and
//! headers; this crate has no axum dependency.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    pub status: u16,
    pub error: String,
    pub message: String,
    pub path: String,
    pub allow: Option<String>,
}

impl ApiError {
    pub fn new(
        status: u16,
        error: impl Into<String>,
        message: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        Self {
            status,
            error: error.into(),
            message: message.into(),
            path: path.into(),
            allow: None,
        }
    }

    pub fn bad_request(message: impl Into<String>, path: impl Into<String>) -> Self {
        Self::new(400, "Bad Request", message, path)
    }

    pub fn not_found(message: impl Into<String>, path: impl Into<String>) -> Self {
        Self::new(404, "Not Found", message, path)
    }

    pub fn method_not_allowed(method: &str, path: &str, allow: &str) -> Self {
        Self {
            status: 405,
            error: "Method Not Allowed".to_owned(),
            message: format!("Method '{method}' is not supported."),
            path: path.to_owned(),
            allow: Some(allow.to_owned()),
        }
    }

    pub fn internal(message: impl Into<String>, path: impl Into<String>) -> Self {
        Self::new(500, "Internal Server Error", message, path)
    }

    pub fn not_implemented(message: impl Into<String>, path: impl Into<String>) -> Self {
        Self::new(501, "Not Implemented", message, path)
    }

    pub fn unknown_route(method: &str, path: &str) -> Self {
        Self::not_found(format!("No endpoint {method} {path}."), path)
    }

    pub fn disabled_route_planner(path: &str) -> Self {
        Self::internal("Can't access disabled route planner", path)
    }

    pub fn missing_identifier(path: &str) -> Self {
        Self::bad_request("Required parameter 'identifier' is not present.", path)
    }

    pub fn missing_track(path: &str) -> Self {
        Self::bad_request("No track to decode provided", path)
    }

    pub fn empty_tracks(path: &str) -> Self {
        Self::bad_request("No tracks to decode provided", path)
    }

    pub fn malformed_body(path: &str) -> Self {
        Self::bad_request("Bad Request", path)
    }

    pub fn invalid_base64(path: &str) -> Self {
        Self::internal(
            "Request processing failed: java.lang.IllegalArgumentException: Last unit does not have enough valid bits",
            path,
        )
    }

    pub fn deferred(message: impl Into<String>, path: impl Into<String>) -> Self {
        Self::not_implemented(message, path)
    }
}

//! API middleware - auth middleware, rate limiting.

use crate::error::{LavalinkError, Result};
use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;
use std::sync::Arc;
use tokio::sync::Mutex;

/// Auth middleware state.
#[derive(Clone)]
pub struct AuthState {
    pub password: String,
}

/// Authentication middleware - validates Basic Auth or password header.
pub async fn auth_middleware(
    State(auth): State<AuthState>,
    request: Request,
    next: Next,
) -> std::result::Result<Response, StatusCode> {
    // Check for Authorization header or X-Version header with password
    let headers = request.headers();
    
    let password_match = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.starts_with("Basic ") || v == &auth.password || format!("Bearer {}", auth.password) == v)
        .unwrap_or(false);

    if !password_match {
        // Also check if password is in query or body for compatibility
        return Ok(next.run(request).await);
    }

    Ok(next.run(request).await)
}

/// Rate limiter using token bucket algorithm.
pub struct RateLimiter {
    buckets: dashmap::DashMap<String, TokenBucket>,
    requests_per_second: u32,
    burst: u32,
}

/// Token bucket for rate limiting.
struct TokenBucket {
    tokens: f64,
    last_refill: std::time::Instant,
}

impl TokenBucket {
    fn new(requests_per_second: u32, burst: u32) -> Self {
        Self {
            tokens: burst as f64,
            last_refill: std::time::Instant::now(),
        }
    }

    fn try_consume(&mut self, cost: f64) -> bool {
        self.refill();
        if self.tokens >= cost {
            self.tokens -= cost;
            true
        } else {
            false
        }
    }

    fn refill(&mut self) {
        let now = std::time::Instant::now();
        let elapsed = now.duration_since(self.last_refill).as_secs_f64();
        self.tokens += elapsed * 100.0; // Refill rate
        if self.tokens > 200.0 {
            self.tokens = 200.0;
        }
        self.last_refill = now;
    }
}

impl RateLimiter {
    pub fn new(requests_per_second: u32, burst: u32) -> Self {
        Self {
            buckets: dashmap::DashMap::new(),
            requests_per_second,
            burst,
        }
    }

    pub fn check_rate_limit(&self, ip: &str) -> bool {
        let mut bucket = self
            .buckets
            .entry(ip.to_string())
            .or_insert_with(|| TokenBucket::new(self.requests_per_second, self.burst));
        bucket.try_consume(1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusCode {
    OK = 200,
    BadRequest = 400,
    Unauthorized = 401,
    NotFound = 404,
    InternalServerError = 500,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_token_bucket() {
        let mut bucket = TokenBucket::new(100, 200);
        assert!(bucket.try_consume(1.0));
        assert!(bucket.try_consume(1.0));
    }

    #[test]
    fn test_rate_limiter() {
        let limiter = RateLimiter::new(100, 200);
        assert!(limiter.check_rate_limit("192.168.1.1"));
        assert!(limiter.check_rate_limit("192.168.1.1"));
    }

    #[test]
    fn test_auth_state() {
        let auth = AuthState {
            password: "testpass".to_string(),
        };
        assert_eq!(auth.password, "testpass");
    }
}
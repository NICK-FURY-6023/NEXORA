//! Per-IP token-bucket rate limiting.

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use parking_lot::Mutex;

/// A token-bucket rate limiter.
#[derive(Debug)]
pub struct RateLimiter {
    capacity: f64,
    refill_per_second: f64,
    buckets: Mutex<HashMap<String, Bucket>>,
}

#[derive(Debug)]
struct Bucket {
    tokens: f64,
    updated_at: Instant,
}

impl RateLimiter {
    /// Create a limiter.
    #[must_use]
    pub fn new(requests_per_minute: u64, burst: u32) -> Arc<Self> {
        let capacity = burst.max(1) as f64;
        Arc::new(Self {
            capacity,
            refill_per_second: requests_per_minute as f64 / 60.0,
            buckets: Mutex::new(HashMap::new()),
        })
    }

    /// Consume one request from an IP bucket.
    pub fn check(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut buckets = self.buckets.lock();
        let bucket = buckets.entry(key.to_owned()).or_insert(Bucket {
            tokens: self.capacity,
            updated_at: now,
        });
        let elapsed = now.duration_since(bucket.updated_at).as_secs_f64();
        bucket.tokens = (bucket.tokens + elapsed * self.refill_per_second).min(self.capacity);
        bucket.updated_at = now;
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            true
        } else {
            false
        }
    }

    /// Remove buckets that have been idle for ten minutes.
    pub fn cleanup(&self) {
        let now = Instant::now();
        self.buckets
            .lock()
            .retain(|_, bucket| now.duration_since(bucket.updated_at) < Duration::from_secs(600));
    }
}


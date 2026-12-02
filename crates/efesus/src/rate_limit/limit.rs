use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use serde_json::json;

use super::KeyBy;
use super::store::Store;
use crate::error::Halt;
use crate::http::{Request, Response};

/// `max` requests per `window` and key. Cloning shares the counters.
#[derive(Clone, Debug)]
pub struct RateLimit {
    name: &'static str,
    max: u64,
    window: Duration,
    key: KeyBy,
    header_prefix: &'static str,
    store: Arc<Store>,
}

impl RateLimit {
    /// `RateLimit::new("login", 5, Duration::from_secs(60))`: 5 per minute per client IP.
    pub fn new(name: &'static str, max: u64, window: Duration) -> Self {
        Self { name, max, window, key: KeyBy::Ip, header_prefix: "RateLimit", store: Arc::new(Store::default()) }
    }

    /// Whose requests count together (default `KeyBy::Ip`).
    pub fn key(mut self, key: KeyBy) -> Self {
        self.key = key;
        self
    }

    /// `X-<prefix>-Limit` / `X-<prefix>-Remaining` (default `RateLimit`).
    pub fn header_prefix(mut self, prefix: &'static str) -> Self {
        self.header_prefix = prefix;
        self
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Counts this request. Over the limit: `429 {"error":"Rate limit exceeded."}` with
    /// `Retry-After` and the limit headers, as a `Halt` to return with `?`.
    pub fn check(&self, req: &Request) -> Result<(), Halt> {
        let hit = self.store.hit(self.key.of(req), self.window, Instant::now());
        if hit.count <= self.max {
            return Ok(());
        }
        tracing::debug!(target: "efesus", limit = self.name, "rate limit exceeded");
        let retry_after = hit.resets_in.as_secs().max(1);
        let response = Response::json(StatusCode::TOO_MANY_REQUESTS, json!({ "error": "Rate limit exceeded." }))
            .header(format!("x-{}-limit", self.header_prefix.to_ascii_lowercase()), self.max.to_string())
            .header(format!("x-{}-remaining", self.header_prefix.to_ascii_lowercase()), "0")
            .header("retry-after", retry_after.to_string());
        Err(Halt::respond(response))
    }
}

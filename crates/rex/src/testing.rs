//! An in-process HTTP client for integration tests. No port is opened.
//!
//! ```ignore
//! let client = app.test_client();   // same as TestClient::new(&app)
//! let res = client.post("/api/v1/users", json!({ "name": "Ada" })).await;
//! assert_eq!(res.status, 201);
//! ```

use axum::body::Body;
use axum::http::{Method, Request as HttpRequest};
use serde_json::Value;
use tower::ServiceExt;

use crate::app::BuiltApp;

pub struct TestClient {
    router: axum::Router,
}

/// A response with the body parsed as JSON (`Value::Null` when empty or not JSON).
#[derive(Debug)]
pub struct TestResponse {
    pub status: u16,
    pub headers: axum::http::HeaderMap,
    pub body: Value,
    pub text: String,
}

impl TestResponse {
    /// The `x-rex-steps` header (needs `AppConfig { steps_header: true, .. }`).
    pub fn steps(&self) -> Vec<String> {
        self.headers
            .get("x-rex-steps")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| serde_json::from_str(v).ok())
            .unwrap_or_default()
    }
}

impl TestClient {
    pub fn new<S: Send + Sync + 'static>(app: &BuiltApp<S>) -> Self {
        Self { router: app.router() }
    }

    pub async fn get(&self, path: &str) -> TestResponse {
        self.send(Method::GET, path, None).await
    }

    pub async fn post(&self, path: &str, body: Value) -> TestResponse {
        self.send(Method::POST, path, Some(body)).await
    }

    pub async fn put(&self, path: &str, body: Value) -> TestResponse {
        self.send(Method::PUT, path, Some(body)).await
    }

    pub async fn delete(&self, path: &str) -> TestResponse {
        self.send(Method::DELETE, path, None).await
    }

    /// Sends raw bytes (for malformed-body tests).
    pub async fn send_raw(&self, method: Method, path: &str, body: impl Into<Body>) -> TestResponse {
        let request = HttpRequest::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json")
            .body(body.into());
        match request {
            Ok(request) => self.call(request).await,
            Err(e) => failed(format!("invalid test request: {e}")),
        }
    }

    async fn send(&self, method: Method, path: &str, body: Option<Value>) -> TestResponse {
        let body = body.map(|b| Body::from(b.to_string())).unwrap_or_else(Body::empty);
        self.send_raw(method, path, body).await
    }

    async fn call(&self, request: HttpRequest<Body>) -> TestResponse {
        let response = match self.router.clone().oneshot(request).await {
            Ok(response) => response,
            Err(never) => match never {},
        };
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        TestResponse { status, headers, body, text }
    }
}

fn failed(message: String) -> TestResponse {
    TestResponse { status: 0, headers: Default::default(), body: Value::Null, text: message }
}

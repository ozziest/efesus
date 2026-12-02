//! An in-process HTTP client for integration tests. No port is opened.
//!
//! ```ignore
//! let client = app.test_client();   // same as TestClient::new(&app)
//! let res = client.post("/api/v1/users", json!({ "name": "Ada" })).await;
//! assert_eq!(res.status, 201);
//!
//! let admin = client.with_header("authorization", "Bearer secret");   // every request sends it
//! assert_eq!(admin.delete("/api/v1/users/1").await.status, 204);
//! ```

use axum::body::Body;
use axum::http::{Method, Request as HttpRequest};
use serde_json::Value;
use tower::ServiceExt;

use crate::app::BuiltApp;

#[derive(Clone)]
pub struct TestClient {
    router: axum::Router,
    headers: Vec<(String, String)>,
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
    /// A response header as text (`None` when missing or not text).
    pub fn header(&self, name: &str) -> Option<String> {
        self.headers.get(name).and_then(|v| v.to_str().ok()).map(str::to_string)
    }

    /// The `x-efesus-steps` header (needs `AppConfig { steps_header: true, .. }`).
    pub fn steps(&self) -> Vec<String> {
        self.headers
            .get("x-efesus-steps")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| serde_json::from_str(v).ok())
            .unwrap_or_default()
    }
}

impl TestClient {
    pub fn new<S: Send + Sync + 'static>(app: &BuiltApp<S>) -> Self {
        Self { router: app.router(), headers: Vec::new() }
    }

    /// A copy of this client that sends `name: value` on every request (e.g. `authorization`).
    pub fn with_header(&self, name: &str, value: &str) -> Self {
        let mut client = self.clone();
        client.headers.push((name.to_string(), value.to_string()));
        client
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

    pub async fn patch(&self, path: &str, body: Value) -> TestResponse {
        self.send(Method::PATCH, path, Some(body)).await
    }

    pub async fn delete(&self, path: &str) -> TestResponse {
        self.send(Method::DELETE, path, None).await
    }

    /// Sends raw bytes as JSON (for malformed-body tests).
    pub async fn send_raw(&self, method: Method, path: &str, body: impl Into<Body>) -> TestResponse {
        self.send_typed(method, path, "application/json", body).await
    }

    /// Sends an `application/x-www-form-urlencoded` body, e.g. `"name=Ada&age=36"`.
    pub async fn send_form(&self, method: Method, path: &str, body: &str) -> TestResponse {
        self.send_typed(method, path, "application/x-www-form-urlencoded", body.to_string()).await
    }

    /// Sends `body` with the given `content-type`.
    pub async fn send_typed(
        &self,
        method: Method,
        path: &str,
        content_type: &str,
        body: impl Into<Body>,
    ) -> TestResponse {
        let mut request = HttpRequest::builder().method(method).uri(path).header("content-type", content_type);
        for (name, value) in &self.headers {
            request = request.header(name.as_str(), value.as_str());
        }
        let request = request.body(body.into());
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

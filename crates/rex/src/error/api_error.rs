use axum::http::StatusCode;
use serde_json::{Map, Value, json};

/// A client-facing error. The body is `{ "error": "<message>" }` unless noted otherwise.
#[derive(Debug, Clone, PartialEq)]
pub struct ApiError {
    pub status: StatusCode,
    pub body: Value,
    /// Logged, never sent to the client (only set by [`ApiError::internal`]).
    pub detail: Option<String>,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self { status, body: json!({ "error": message.into() }), detail: None }
    }

    /// 400
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    /// 401
    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, message)
    }

    /// 403
    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, message)
    }

    /// 404
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, message)
    }

    /// `400 { "errors": { "<field>": ["<message>", ..] } }`
    pub fn validation(errors: Map<String, Value>) -> Self {
        Self { status: StatusCode::BAD_REQUEST, body: json!({ "errors": errors }), detail: None }
    }

    /// 500. The client sees `Internal server error`; `err` is only logged.
    pub fn internal(err: impl std::fmt::Display) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            body: json!({ "error": "Internal server error" }),
            detail: Some(err.to_string()),
        }
    }
}

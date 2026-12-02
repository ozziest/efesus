use serde_json::json;

use super::ApiError;
use crate::http::Response;

/// Why a handler, hook or middleware stopped. Returned with `?` or `Err(..)`.
///
/// | Variant | Response | Transaction |
/// |---|---|---|
/// | `Api` | the error's status and body | rollback |
/// | `Respond` | the given response | commit if status < 400, else rollback |
/// | `Internal` | `500 { "error": "Internal server error" }`, detail is logged | rollback |
#[derive(Debug)]
pub enum Halt {
    Api(ApiError),
    Respond(Response),
    Internal(String),
}

/// What a hook returns: the (possibly changed) context, or why the request stops.
pub type HookResult<C> = Result<C, Halt>;

/// What an event returns. Errors are logged; they never change the response.
pub type TaskResult = Result<(), Halt>;

impl Halt {
    /// Stop the handler and send `response` as is.
    pub fn respond(response: Response) -> Self {
        Halt::Respond(response)
    }

    /// A programmer or infrastructure error. The client sees a generic 500.
    pub fn internal(message: impl Into<String>) -> Self {
        Halt::Internal(message.into())
    }

    pub fn into_response(self) -> Response {
        match self {
            Halt::Api(error) => {
                if let Some(detail) = &error.detail {
                    tracing::error!(target: "efesus", %detail, "internal error");
                }
                Response::json(error.status, error.body)
            }
            Halt::Respond(response) => response,
            Halt::Internal(detail) => {
                tracing::error!(target: "efesus", %detail, "internal error");
                Response::json(
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    json!({ "error": "Internal server error" }),
                )
            }
        }
    }
}

impl From<ApiError> for Halt {
    fn from(error: ApiError) -> Self {
        Halt::Api(error)
    }
}

impl From<sqlx::Error> for Halt {
    fn from(error: sqlx::Error) -> Self {
        Halt::Internal(format!("database error: {error}"))
    }
}

impl std::fmt::Display for Halt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Halt::Api(e) => write!(f, "{} {}", e.status, e.body),
            Halt::Respond(r) => write!(f, "respond {}", r.status),
            Halt::Internal(detail) => write!(f, "internal error: {detail}"),
        }
    }
}

impl std::error::Error for Halt {}

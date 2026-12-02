//! axum integration: route table → `axum::Router`, axum request → `Request`, `Response` → axum.

use std::collections::HashMap;
use std::sync::Arc;

use axum::body::Body as AxumBody;
use axum::extract::Path;
use axum::http::{HeaderName, HeaderValue, Method, StatusCode, header};
use axum::routing::{MethodFilter, MethodRouter};
use serde_json::json;

use super::built::Runtime;
use super::route::Route;
use super::wrapper::run_route;
use crate::error::ApiError;
use crate::http::{Body, Request, Response};
use crate::trace;

pub(crate) fn router<S: Send + Sync + 'static>(routes: &[Arc<Route<S>>], runtime: &Arc<Runtime<S>>) -> axum::Router {
    // axum wants one MethodRouter per path.
    let mut by_path: Vec<(String, MethodRouter)> = Vec::new();
    for route in routes {
        let Some(filter) = method_filter(&route.method) else {
            tracing::error!(target: "efesus", method = %route.method, "unsupported method; route skipped");
            continue;
        };
        let handler = {
            let (route, runtime) = (Arc::clone(route), Arc::clone(runtime));
            move |params: Option<Path<HashMap<String, String>>>, request: axum::extract::Request| {
                let (route, runtime) = (Arc::clone(&route), Arc::clone(&runtime));
                async move { handle(&route, &runtime, params, request).await }
            }
        };
        match by_path.iter_mut().find(|(path, _)| *path == route.path) {
            Some((_, method_router)) => *method_router = std::mem::take(method_router).on(filter, handler),
            None => by_path.push((route.path.clone(), MethodRouter::new().on(filter, handler))),
        }
    }
    let mut router = axum::Router::new();
    for (path, method_router) in by_path {
        router = router.route(&path, method_router.fallback(method_not_allowed));
    }
    let mut router = router.fallback(not_found);
    // Each call wraps the previous result: the last `App::layer(..)` sees the request first.
    for layer in &runtime.layers {
        router = layer(router);
    }
    if runtime.config.powered_by_header { router.layer(axum::middleware::map_response(powered_by)) } else { router }
}

async fn powered_by(mut response: axum::response::Response) -> axum::response::Response {
    response.headers_mut().insert("x-powered-by", HeaderValue::from_static("Efesus"));
    response
}

async fn handle<S: Send + Sync + 'static>(
    route: &Route<S>,
    runtime: &Runtime<S>,
    params: Option<Path<HashMap<String, String>>>,
    request: axum::extract::Request,
) -> axum::response::Response {
    let config = &runtime.config;
    let limits =
        crate::http::UploadLimits { max_files: config.upload_max_files, max_file_size: config.upload_max_file_size };
    let response = match to_request(params, request, config.request_body_limit, &limits).await {
        Ok(req) => {
            let (response, steps) = trace::record(run_route(route, runtime, req)).await;
            if config.steps_header {
                response.header("x-efesus-steps", serde_json::Value::from(steps).to_string())
            } else {
                response
            }
        }
        Err(error) => crate::error::Halt::from(error).into_response(),
    };
    to_axum(response)
}

async fn to_request(
    params: Option<Path<HashMap<String, String>>>,
    request: axum::extract::Request,
    body_limit: usize,
    limits: &crate::http::UploadLimits,
) -> Result<Request, ApiError> {
    let (parts, body) = request.into_parts();
    let peer = parts.extensions.get::<axum::extract::ConnectInfo<std::net::SocketAddr>>().map(|c| c.0.ip());
    let bytes = axum::body::to_bytes(body, body_limit)
        .await
        .map_err(|_| ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, "The request body is too large."))?;
    let content_type =
        parts.headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").trim().to_string();
    let lower = content_type.to_ascii_lowercase();
    let empty = bytes.iter().all(u8::is_ascii_whitespace);
    let req = Request::new(parts.method, parts.uri.path()).with_query(parts.uri.query().unwrap_or(""));
    let mut req = if empty {
        req.with_body(serde_json::Value::Null)
    } else if lower.starts_with("application/x-www-form-urlencoded") {
        req.with_form_body(crate::http::form_body(&bytes).map_err(ApiError::bad_request)?)
    } else if lower.starts_with("multipart/form-data") {
        let (fields, files) = crate::http::parse_multipart(bytes, &content_type, limits).await?;
        req.with_multipart_body(fields, files)
    } else {
        req.with_body(
            serde_json::from_slice(&bytes).map_err(|_| ApiError::bad_request("The request body is not valid JSON."))?,
        )
    }
    .with_headers(parts.headers);
    if let Some(ip) = peer {
        req = req.with_client_ip(ip);
    }
    if let Some(Path(params)) = params {
        req = req.with_params(params);
    }
    Ok(req)
}

fn to_axum(response: Response) -> axum::response::Response {
    let (content_type, body) = match response.body {
        Body::Json(value) => (Some("application/json"), AxumBody::from(value.to_string())),
        Body::Text(text) => (Some("text/plain; charset=utf-8"), AxumBody::from(text)),
        Body::Html(html) => (Some("text/html; charset=utf-8"), AxumBody::from(html)),
        Body::Empty => (None, AxumBody::empty()),
    };
    let mut out = axum::response::Response::new(body);
    *out.status_mut() = response.status;
    if let Some(content_type) = content_type {
        out.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    }
    for (name, value) in response.headers {
        match (HeaderName::from_bytes(name.as_bytes()), HeaderValue::from_str(&value)) {
            (Ok(name), Ok(value)) => {
                out.headers_mut().append(name, value);
            }
            _ => tracing::warn!(target: "efesus", header = %name, "invalid response header dropped"),
        }
    }
    out
}

fn method_filter(method: &Method) -> Option<MethodFilter> {
    match *method {
        Method::GET => Some(MethodFilter::GET),
        Method::POST => Some(MethodFilter::POST),
        Method::PUT => Some(MethodFilter::PUT),
        Method::PATCH => Some(MethodFilter::PATCH),
        Method::DELETE => Some(MethodFilter::DELETE),
        _ => None,
    }
}

async fn not_found() -> axum::response::Response {
    to_axum(Response::json(StatusCode::NOT_FOUND, json!({ "error": "Resource not found" })))
}

async fn method_not_allowed() -> axum::response::Response {
    to_axum(Response::json(StatusCode::METHOD_NOT_ALLOWED, json!({ "error": "Method not allowed" })))
}

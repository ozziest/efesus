use axum::http::Method;

use crate::context::{EndpointInfo, EndpointKind, RequestCtx};
use crate::endpoints::EndpointDef;
use crate::hooks::Slot;

/// One built route: method + path pattern + the endpoint config its handler reads.
pub(crate) struct Route<S> {
    pub method: Method,
    /// axum/matchit syntax: `/api/v1/users/{id}`.
    pub path: String,
    pub info: EndpointInfo,
    /// Resource middlewares, then the endpoint's own.
    pub middleware: Slot<RequestCtx<S>>,
    pub endpoint: EndpointDef<S>,
}

/// `(method, is_item_route)` of each endpoint kind.
pub(crate) fn method_of(kind: EndpointKind) -> (Method, bool) {
    match kind {
        EndpointKind::Insert => (Method::POST, false),
        EndpointKind::Paginate => (Method::GET, false),
        EndpointKind::Show => (Method::GET, true),
        EndpointKind::Update => (Method::PUT, true),
        EndpointKind::Patch => (Method::PATCH, true),
        EndpointKind::Delete => (Method::DELETE, true),
    }
}

/// `/{prefix}/{version}/{resource}`, without empty segments.
pub(crate) fn base_path(prefix: &str, version: &str, resource: &str) -> String {
    let mut path = String::new();
    for segment in [prefix, version, resource] {
        let segment = segment.trim_matches('/');
        if !segment.is_empty() {
            path.push('/');
            path.push_str(segment);
        }
    }
    path
}

pub(crate) fn handler_name(kind: EndpointKind) -> &'static str {
    match kind {
        EndpointKind::Insert => "rex::handlers::insert",
        EndpointKind::Paginate => "rex::handlers::paginate",
        EndpointKind::Show => "rex::handlers::show",
        EndpointKind::Update => "rex::handlers::update",
        EndpointKind::Patch => "rex::handlers::patch",
        EndpointKind::Delete => "rex::handlers::delete",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_segments() {
        assert_eq!(base_path("api", "v1", "users"), "/api/v1/users");
        assert_eq!(base_path("", "v1", "users"), "/v1/users");
        assert_eq!(base_path("/api/", "v1", "users"), "/api/v1/users");
    }
}

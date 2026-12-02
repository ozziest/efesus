use axum::http::Method;

use crate::context::{EndpointInfo, EndpointKind, RequestCtx};
use crate::endpoints::EndpointDef;
use crate::hooks::Slot;
use crate::i18n::Languages;
use crate::parents::Parent;

/// One built route: method + path pattern + the endpoint config its handler reads.
pub(crate) struct Route<S> {
    pub method: Method,
    /// axum/matchit syntax: `/api/v1/users/{id}`.
    pub path: String,
    pub version: &'static str,
    /// The resource path segment, or `""` for a route outside a resource.
    pub resource: &'static str,
    /// `None` for custom routes outside a resource.
    pub info: Option<EndpointInfo>,
    /// The version's languages (English for `App::route`).
    pub languages: Languages,
    /// Resource middlewares, then the endpoint's own.
    pub middleware: Slot<RequestCtx<S>>,
    pub endpoint: EndpointDef<S>,
}

/// Method and path of each endpoint kind, relative to the resource base path.
pub(crate) struct RouteShape {
    pub method: Method,
    /// Adds `/{id}`.
    pub item: bool,
    /// Adds a fixed segment after it, e.g. `all` → `/users/all`.
    pub suffix: Option<&'static str>,
}

pub(crate) fn shape_of(kind: EndpointKind) -> RouteShape {
    let (method, item, suffix) = match kind {
        EndpointKind::Insert => (Method::POST, false, None),
        EndpointKind::Paginate => (Method::GET, false, None),
        EndpointKind::ListAll => (Method::GET, false, Some("all")),
        EndpointKind::Show => (Method::GET, true, None),
        EndpointKind::Update => (Method::PUT, true, None),
        EndpointKind::Patch => (Method::PATCH, true, None),
        EndpointKind::Delete => (Method::DELETE, true, None),
        EndpointKind::ForceDelete => (Method::DELETE, true, Some("force")),
        // Custom routes carry their own method and path; `App::build()` reads them directly.
        EndpointKind::Custom => (Method::GET, false, None),
    };
    RouteShape { method, item, suffix }
}

impl RouteShape {
    /// `base` + `/{id_param}` + `/suffix`.
    pub(crate) fn path(&self, base: &str, id_param: &str) -> String {
        let mut path = base.to_string();
        if self.item {
            path.push_str(&format!("/{{{id_param}}}"));
        }
        if let Some(suffix) = self.suffix {
            path.push('/');
            path.push_str(suffix);
        }
        path
    }
}

/// `/{prefix}/{version}/{parent}/{param}/../{resource}`, without empty segments.
pub(crate) fn base_path(prefix: &str, version: &str, parents: &[Parent], resource: &str) -> String {
    let mut segments: Vec<String> = vec![prefix.to_string(), version.to_string()];
    for parent in parents {
        segments.push(parent.segment.to_string());
        segments.push(format!("{{{}}}", parent.param.unwrap_or("missing_param")));
    }
    segments.push(resource.to_string());
    let mut path = String::new();
    for segment in &segments {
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
        EndpointKind::Insert => "efesus::handlers::insert",
        EndpointKind::Paginate => "efesus::handlers::paginate",
        EndpointKind::ListAll => "efesus::handlers::list_all",
        EndpointKind::Show => "efesus::handlers::show",
        EndpointKind::Update => "efesus::handlers::update",
        EndpointKind::Patch => "efesus::handlers::patch",
        EndpointKind::Delete => "efesus::handlers::delete",
        EndpointKind::ForceDelete => "efesus::handlers::force_delete",
        EndpointKind::Custom => "custom",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_segments() {
        assert_eq!(base_path("api", "v1", &[], "users"), "/api/v1/users");
        assert_eq!(base_path("", "v1", &[], "users"), "/v1/users");
        assert_eq!(base_path("/api/", "v1", &[], "users"), "/api/v1/users");
    }

    #[test]
    fn shapes() {
        assert_eq!(shape_of(EndpointKind::ListAll).path("/api/v1/users", "id"), "/api/v1/users/all");
        assert_eq!(shape_of(EndpointKind::Show).path("/api/v1/users", "user_id"), "/api/v1/users/{user_id}");
        assert_eq!(shape_of(EndpointKind::Insert).path("/api/v1/users", "id"), "/api/v1/users");
    }
}

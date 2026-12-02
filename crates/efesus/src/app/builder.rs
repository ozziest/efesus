use std::convert::Infallible;
use std::sync::Arc;

use axum::response::IntoResponse;
use tower::{Layer, Service};

use super::assemble::Assembly;
use super::built::{BuiltApp, Runtime};
use super::checks;
use super::config::AppConfig;
use super::conflicts::find_conflicts;
use super::layers::{LayerFn, layer_fn};
use super::route::Route;
use super::version::Version;
use crate::db::Database;
use crate::endpoints::EndpointDef;
use crate::error::{BuildError, BuildErrors};
use crate::route::CustomRoute;

/// The application. `S` is your `AppState` (use `()` if you have none).
///
/// ```ignore
/// let app = App::new(config, db, AppState { .. })
///     .version(v1::version())
///     .build()?;            // all startup checks, all errors at once
/// app.run().await
/// ```
pub struct App<S> {
    config: AppConfig,
    db: Database,
    state: S,
    versions: Vec<Version<S>>,
    routes: Vec<CustomRoute<S>>,
    layers: Vec<LayerFn>,
    openapi: Option<&'static str>,
    openapi_base: Option<serde_json::Value>,
    docs_ui: Option<&'static str>,
    routes_endpoint: Option<&'static str>,
}

impl<S: Send + Sync + 'static> App<S> {
    pub fn new(config: AppConfig, db: Database, state: S) -> Self {
        Self {
            config,
            db,
            state,
            versions: Vec::new(),
            routes: Vec::new(),
            layers: Vec::new(),
            openapi: None,
            openapi_base: None,
            docs_ui: None,
            routes_endpoint: None,
        }
    }

    pub fn version(mut self, version: Version<S>) -> Self {
        self.versions.push(version);
        self
    }

    /// A custom route at an absolute path, outside every version: `.route(route::get("/health").handler(health))`.
    pub fn route(mut self, route: CustomRoute<S>) -> Self {
        self.routes.push(route);
        self
    }

    /// A tower layer around the whole HTTP app (every request, 404s and custom routes included):
    /// `.layer(tower_http::cors::CorsLayer::permissive())`. The last call runs first.
    pub fn layer<L>(mut self, layer: L) -> Self
    where
        L: Layer<axum::routing::Route> + Clone + Send + Sync + 'static,
        L::Service: Service<axum::extract::Request> + Clone + Send + Sync + 'static,
        <L::Service as Service<axum::extract::Request>>::Response: IntoResponse + 'static,
        <L::Service as Service<axum::extract::Request>>::Error: Into<Infallible> + 'static,
        <L::Service as Service<axum::extract::Request>>::Future: Send + 'static,
    {
        self.layers.push(layer_fn(layer));
        self
    }

    /// Serves the OpenAPI 3.1 document at `path` (e.g. `"/openapi.json"`), generated from the
    /// builders at build time. Only opened query features are documented. Off by default.
    pub fn openapi(mut self, path: &'static str) -> Self {
        self.openapi = Some(path);
        self
    }

    /// The start of the OpenAPI document (`info`, `servers`, `components`...); Efesus sets
    /// `openapi` and `paths` on top of it.
    pub fn openapi_base(mut self, base: serde_json::Value) -> Self {
        self.openapi_base = Some(base);
        self
    }

    /// Serves an API reference page (Scalar, from the jsDelivr CDN, pinned with its SRI hash) at
    /// `path`, e.g. `"/docs"`, for the document of `.openapi(..)` (required: `EFESUS-E031`).
    /// Off by default. See `efesus::docs_ui` for what keeps the page safe.
    pub fn docs_ui(mut self, path: &'static str) -> Self {
        self.docs_ui = Some(path);
        self
    }

    /// Serves `["GET /api/v1/users", ...]` at `path`. Off by default.
    pub fn routes_endpoint(mut self, path: &'static str) -> Self {
        self.routes_endpoint = Some(path);
        self
    }

    /// Checks the whole configuration and builds the route table. Returns every problem at once.
    pub fn build(self) -> Result<BuiltApp<S>, BuildErrors> {
        let mut assembly = Assembly {
            prefix: self.config.prefix.clone(),
            postgres: matches!(self.db, Database::Postgres(_)),
            errors: Vec::new(),
            routes: Vec::new(),
        };
        let mut names: Vec<&'static str> = Vec::new();
        for version in self.versions {
            assembly.errors.extend(checks::version_name(version.name));
            if names.contains(&version.name) {
                assembly.errors.push(BuildError::new(
                    "EFESUS-E002",
                    version.name,
                    format!("version `{}` is added twice.", version.name),
                    "remove one of the `.version(..)` calls.",
                ));
            }
            names.push(version.name);
            assembly.version(version);
        }
        for route in self.routes {
            assembly.app_route(route);
        }
        // Always generated (once, here), so `efesus openapi` can print it without serving it.
        let openapi = crate::openapi::document(&assembly.routes, self.openapi_base.as_ref());
        if let Some(path) = self.openapi {
            assembly.app_route(CustomRoute::efesus_json(path, "efesus::openapi", openapi.clone()));
        }
        match (self.docs_ui, self.openapi) {
            (Some(docs), Some(document)) => {
                let title = openapi["info"]["title"].as_str().unwrap_or("API Reference");
                let html = crate::docs_ui::page(document, title);
                assembly.app_route(CustomRoute::efesus_html(docs, "efesus::docs_ui", html, crate::docs_ui::headers()));
            }
            (Some(docs), None) => assembly.errors.push(BuildError::new(
                "EFESUS-E031",
                docs,
                "docs_ui shows the OpenAPI document, but the document is not served.",
                "add `.openapi(\"/openapi.json\")` to the App.",
            )),
            _ => {}
        }
        if let Some(path) = self.routes_endpoint {
            let mut list: Vec<String> = assembly.routes.iter().map(|r| format!("{} {}", r.method, r.path)).collect();
            list.push(format!("GET {path}"));
            assembly.app_route(CustomRoute::efesus_json(path, "efesus::routes", serde_json::json!(list)));
        }

        let Assembly { mut errors, routes, .. } = assembly;
        errors.extend(document_checks(&routes, self.openapi_base.as_ref()));
        let pairs: Vec<(String, String)> = routes.iter().map(|r| (r.method.to_string(), r.path.clone())).collect();
        for problem in find_conflicts(&pairs) {
            errors.push(BuildError::new(
                "EFESUS-E030",
                "routes",
                problem,
                "remove the duplicate endpoint or change its resource path / id_param.",
            ));
        }

        if !errors.is_empty() {
            return Err(BuildErrors(errors));
        }
        let runtime = Runtime { db: self.db, state: Arc::new(self.state), config: self.config, layers: self.layers };
        Ok(BuiltApp::new(routes, runtime, openapi))
    }
}

/// EFESUS-E032 and EFESUS-E033: the documentation written by hand fits the routes.
fn document_checks<S: 'static>(routes: &[Route<S>], base: Option<&serde_json::Value>) -> Vec<BuildError> {
    let mut errors = Vec::new();
    for route in routes {
        if let EndpointDef::Custom(custom) = &route.endpoint
            && let Some(doc) = &custom.doc
        {
            let at = format!("{} {}", route.method, route.path);
            errors.extend(super::doc_checks::route_document(&at, &route.path, doc));
        }
    }
    let used = crate::openapi::schemes(routes.iter().flat_map(|r| r.middleware.documentation()));
    errors.extend(super::doc_checks::security_schemes(&used, base));
    errors
}

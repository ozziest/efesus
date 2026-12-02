use std::sync::Arc;

use super::axum_glue;
use super::cli;
use super::config::AppConfig;
use super::explain::{self, RouteInfo};
use super::route::Route;
use crate::db::Database;
use crate::error::Error;

/// What every request of a built app shares.
pub(crate) struct Runtime<S> {
    pub db: Database,
    pub state: Arc<S>,
    pub config: AppConfig,
    /// `App::layer(..)` calls, in order.
    pub layers: Vec<super::layers::LayerFn>,
}

/// A checked application. Serve it, print its routes, or test it.
pub struct BuiltApp<S> {
    routes: Vec<Arc<Route<S>>>,
    runtime: Arc<Runtime<S>>,
    openapi: serde_json::Value,
}

impl<S: Send + Sync + 'static> BuiltApp<S> {
    pub(crate) fn new(routes: Vec<Route<S>>, runtime: Runtime<S>, openapi: serde_json::Value) -> Self {
        Self { routes: routes.into_iter().map(Arc::new).collect(), runtime: Arc::new(runtime), openapi }
    }

    /// The OpenAPI 3.1 document of the app's routes (with `App::openapi_base`), generated at
    /// build whether or not `App::openapi(path)` serves it. `cargo run -- efesus openapi` prints it.
    pub fn openapi(&self) -> &serde_json::Value {
        &self.openapi
    }

    /// Every route with the steps it runs on success (what `efesus routes --explain` prints).
    pub fn routes(&self) -> Vec<RouteInfo> {
        self.routes.iter().map(|r| explain::route_info(r)).collect()
    }

    /// The `--explain` text of one route, e.g. `explain("PUT", "/api/v1/users/{id}")`.
    pub fn explain(&self, method: &str, path: &str) -> Option<String> {
        self.routes().into_iter().find(|r| r.method == method && r.path == path).map(|r| r.explain())
    }

    /// The axum router (for embedding into a larger axum app, or for tests).
    pub fn router(&self) -> axum::Router {
        axum_glue::router(&self.routes, &self.runtime)
    }

    /// An in-process HTTP client for integration tests (no port is opened).
    pub fn test_client(&self) -> crate::testing::TestClient {
        crate::testing::TestClient::new(self)
    }

    pub fn config(&self) -> &AppConfig {
        &self.runtime.config
    }

    /// Listens on `host:port` and serves until the process stops.
    pub async fn serve(self) -> Result<(), Error> {
        let address = format!("{}:{}", self.runtime.config.host, self.runtime.config.port);
        let listener = tokio::net::TcpListener::bind(&address).await.map_err(|e| {
            let hint = match e.kind() {
                std::io::ErrorKind::AddrInUse => {
                    " Another program is using this port. Stop it, or choose another port (AppConfig::port, e.g. APP_PORT=3001)."
                }
                _ => "",
            };
            Error::Config(format!("cannot listen on {address}: {e}.{hint}"))
        })?;
        // Printed regardless of the log level, so a started server is always visible.
        eprintln!("Efesus listens on http://{address}");
        for route in self.routes() {
            tracing::info!(target: "efesus", "{} {}", route.method, route.path);
        }
        // With the peer address, so `ctx.req.client_ip()` (and rate limits by IP) work.
        let service = self.router().into_make_service_with_connect_info::<std::net::SocketAddr>();
        axum::serve(listener, service).await?;
        Ok(())
    }

    /// `cargo run -- efesus routes [--explain "<METHOD> <path>"] [--json]` prints routes and
    /// `cargo run -- efesus openapi` the OpenAPI document, then exits; any other invocation serves.
    pub async fn run(self) -> Result<(), Error> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().map(String::as_str) == Some("efesus") {
            let output = cli::run(&self.routes(), &self.openapi, &args[1..]).map_err(Error::Config)?;
            println!("{output}");
            return Ok(());
        }
        self.serve().await
    }
}

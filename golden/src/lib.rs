//! The golden Rex API project: a small blog API (users, posts).
//!
//! `main.rs` and the tests both call [`build`], so tests exercise exactly the served app.

pub mod app;
pub mod forms;
pub mod health;
pub mod mailer;
pub mod middlewares;
pub mod migrate;
pub mod presets;
pub mod relations;
pub mod rules;
pub mod schema;
pub mod v1;
pub mod views;

use rex::route;
use rex::{AppConfig, BuildErrors, BuiltApp, Database};

use app::{App, AppState};

/// The whole application. Every route is reachable from here (no folder scanning).
pub fn build(config: AppConfig, db: Database, state: AppState) -> Result<BuiltApp<AppState>, BuildErrors> {
    App::new(config, db, state)
        .version(v1::version())
        .route(route::get("/health").handler(health::check)) // outside every version: /health
        .openapi("/openapi.json") // generated from the builders; off unless asked
        .openapi_base(rex::serde_json::json!({ "info": { "title": "Golden blog API", "version": "0.1.0" } }))
        .docs_ui("/docs") // Scalar API reference for /openapi.json
        .build()
}

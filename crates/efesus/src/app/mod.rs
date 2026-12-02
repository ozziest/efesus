//! App assembly: `App` → `Version` → `Resource` → endpoints, then `build()` checks everything
//! at once and produces a `BuiltApp` that can serve, print its routes or be tested.

mod assemble;
mod axum_glue;
mod builder;
mod built;
mod checks;
mod cli;
mod config;
mod conflicts;
mod doc_checks;
mod explain;
mod layers;
mod resource;
mod route;
mod version;
mod wrapper;

pub use builder::App;
pub use built::BuiltApp;
pub use config::AppConfig;
pub use explain::RouteInfo;
pub use resource::Resource;
pub(crate) use route::Route;
pub use version::Version;

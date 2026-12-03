use std::path::Path;

/// `(relative path, content)` of every file of a new project.
pub(super) fn all(name: &str, crate_name: &str, efesus_path: Option<&Path>) -> Vec<(&'static str, String)> {
    let empty_schema = crate::codegen::generate(&[]).ok().and_then(|files| files.into_iter().next()).map(|(_, c)| c);
    vec![
        ("Cargo.toml", cargo_toml(name, efesus_path)),
        ("efesus.toml", EFESUS_TOML.to_string()),
        (".env.example", ENV_EXAMPLE.to_string()),
        (".gitignore", GITIGNORE.to_string()),
        ("LLM.md", include_str!("../../LLM.md").to_string()),
        ("src/main.rs", MAIN_RS.replace("{crate}", crate_name)),
        ("src/lib.rs", LIB_RS.to_string()),
        ("src/app.rs", APP_RS.to_string()),
        ("src/schema/mod.rs", empty_schema.unwrap_or_default()),
        ("src/v1/mod.rs", V1_RS.to_string()),
        ("migrations/README.md", MIGRATIONS.to_string()),
    ]
}

fn cargo_toml(name: &str, efesus_path: Option<&Path>) -> String {
    let efesus = match efesus_path {
        Some(path) => format!(
            "# A local checkout of Efesus.\nefesus = {{ path = \"{}\" }}",
            path.display().to_string().replace('\\', "/")
        ),
        None => format!("efesus = \"{}\"", env!("CARGO_PKG_VERSION")),
    };
    format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"
publish = false

[dependencies]
{efesus}
dotenvy = "0.15"
tokio = {{ version = "1", features = ["rt-multi-thread"] }}
"#
    )
}

const EFESUS_TOML: &str = r#"# Settings for the `efesus` CLI (`efesus schema pull`, `efesus schema check`).
[database]
url_env = "DATABASE_URL"

[schema]
out = "src/schema"
exclude = ["_sqlx_migrations"]
"#;

const ENV_EXAMPLE: &str = "# Copy to .env.
DATABASE_URL=sqlite://app.db
APP_PORT=3000
";

const GITIGNORE: &str = "/target\n*.db*\n.env\n";

const MIGRATIONS: &str = "Efesus has no migration tool. Keep plain SQL files here and apply them with the tool you \
like (sqlx-cli, dbmate, ...), then run `efesus schema pull`.\n";

const MAIN_RS: &str = r#"use {crate}::app::AppState;
use efesus::{AppConfig, Database};

// No `#[tokio::main]`: the runtime is created explicitly.
fn main() -> Result<(), efesus::Error> {
    dotenvy::dotenv().ok();
    efesus::logging::init("info");
    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(run())
}

async fn run() -> Result<(), efesus::Error> {
    let config = AppConfig {
        host: efesus::env::or("APP_HOST", "localhost"),
        port: efesus::env::or("APP_PORT", "3000").parse()?,
        ..AppConfig::default()
    };
    let db = Database::connect(&efesus::env::required("DATABASE_URL")?).await?;
    let app = {crate}::build(config, db, AppState {})?;
    app.run().await // `cargo run -- efesus routes` prints the routes instead of serving
}
"#;

const LIB_RS: &str = r#"//! `main.rs` and the tests both call [`build`], so tests exercise exactly the served app.

pub mod app;
pub mod schema;
pub mod v1;

use efesus::{AppConfig, BuildErrors, BuiltApp, Database};

use app::{App, AppState};

/// The whole application. Every route is reachable from here.
pub fn build(config: AppConfig, db: Database, state: AppState) -> Result<BuiltApp<AppState>, BuildErrors> {
    App::new(config, db, state).version(v1::version()).build()
}
"#;

const APP_RS: &str = r#"//! The project's typed state and its type aliases. Written once; hook signatures then have no
//! generics. Add services (mailer, storage, rate limits) as fields: `ctx.state.mailer`.

pub struct AppState {}

pub type App = efesus::App<AppState>;
pub type Version = efesus::Version<AppState>;
pub type Resource = efesus::Resource<AppState>;

// Endpoint builders: the return types of endpoint functions (`pub fn endpoint() -> Insert`).
pub type Insert = efesus::Insert<AppState>;
pub type Paginate = efesus::Paginate<AppState>;
pub type ListAll = efesus::ListAll<AppState>;
pub type Show = efesus::Show<AppState>;
pub type Update = efesus::Update<AppState>;
pub type Patch = efesus::Patch<AppState>;
pub type Delete = efesus::Delete<AppState>;
pub type ForceDelete = efesus::ForceDelete<AppState>;

pub type RequestCtx = efesus::RequestCtx<AppState>;
pub type BeforeInsert = efesus::BeforeInsert<AppState>;
pub type AfterInsert = efesus::AfterInsert<AppState>;
pub type ListQuery = efesus::ListQuery<AppState>;
pub type PageResult = efesus::PageResult<AppState>;
pub type AllResult = efesus::AllResult<AppState>;
pub type ShowQuery = efesus::ShowQuery<AppState>;
pub type ShowResult = efesus::ShowResult<AppState>;
pub type ItemQuery = efesus::ItemQuery<AppState>;
pub type FoundItem = efesus::FoundItem<AppState>;
pub type BeforeUpdate = efesus::BeforeUpdate<AppState>;
pub type AfterUpdate = efesus::AfterUpdate<AppState>;
pub type BeforeDelete = efesus::BeforeDelete<AppState>;
pub type AfterDelete = efesus::AfterDelete<AppState>;
"#;

const V1_RS: &str = r#"//! API version 1: `/api/v1/..`. Add a resource per table. A resource is a folder, and every
//! endpoint is its own file (LLM.md, section 6):
//!
//! ```ignore
//! // src/v1/users/mod.rs: the table of contents
//! mod insert;     // src/v1/users/insert.rs: pub fn endpoint() -> Insert { insert().form(..) }
//! mod paginate;   // src/v1/users/paginate.rs: pub fn endpoint() -> Paginate { paginate() }
//! pub fn resource() -> Resource {
//!     Resource::new("users", &users::TABLE).add(insert::endpoint()).add(paginate::endpoint())
//! }
//!
//! // here
//! mod users;
//! Version::new("v1").resource(users::resource())
//! ```
//! See LLM.md for the whole API.

use crate::app::Version;

pub fn version() -> Version {
    Version::new("v1")
}
"#;

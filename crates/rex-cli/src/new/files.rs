use std::path::Path;

/// `(relative path, content)` of every file of a new project.
pub(super) fn all(name: &str, crate_name: &str, rex_path: &Path) -> Vec<(&'static str, String)> {
    let empty_schema = crate::codegen::generate(&[]).ok().and_then(|files| files.into_iter().next()).map(|(_, c)| c);
    vec![
        ("Cargo.toml", cargo_toml(name, rex_path)),
        ("rex.toml", REX_TOML.to_string()),
        (".env.example", ENV_EXAMPLE.to_string()),
        (".gitignore", GITIGNORE.to_string()),
        ("LLM.md", include_str!("../../../../LLM.md").to_string()),
        ("src/main.rs", MAIN_RS.replace("{crate}", crate_name)),
        ("src/lib.rs", LIB_RS.to_string()),
        ("src/app.rs", APP_RS.to_string()),
        ("src/schema/mod.rs", empty_schema.unwrap_or_default()),
        ("src/v1/mod.rs", V1_RS.to_string()),
        ("migrations/README.md", MIGRATIONS.to_string()),
    ]
}

fn cargo_toml(name: &str, rex_path: &Path) -> String {
    let path = rex_path.display().to_string().replace('\\', "/");
    format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"
publish = false

[dependencies]
# Rex is not on crates.io yet: this points at a local checkout.
rex = {{ path = "{path}" }}
dotenvy = "0.15"
tokio = {{ version = "1", features = ["rt-multi-thread"] }}
"#
    )
}

const REX_TOML: &str = r#"# Settings for the `rex` CLI (`rex schema pull`, `rex schema check`).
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

const MIGRATIONS: &str = "Rex has no migration tool. Keep plain SQL files here and apply them with the tool you \
like (sqlx-cli, dbmate, ...), then run `rex schema pull`.\n";

const MAIN_RS: &str = r#"use {crate}::app::AppState;
use rex::{AppConfig, Database};

// No `#[tokio::main]`: the runtime is created explicitly.
fn main() -> Result<(), rex::Error> {
    dotenvy::dotenv().ok();
    rex::logging::init("info");
    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(run())
}

async fn run() -> Result<(), rex::Error> {
    let config = AppConfig {
        host: rex::env::or("APP_HOST", "localhost"),
        port: rex::env::or("APP_PORT", "3000").parse()?,
        ..AppConfig::default()
    };
    let db = Database::connect(&rex::env::required("DATABASE_URL")?).await?;
    let app = {crate}::build(config, db, AppState {})?;
    app.run().await // `cargo run -- rex routes` prints the routes instead of serving
}
"#;

const LIB_RS: &str = r#"//! `main.rs` and the tests both call [`build`], so tests exercise exactly the served app.

pub mod app;
pub mod schema;
pub mod v1;

use rex::{AppConfig, BuildErrors, BuiltApp, Database};

use app::{App, AppState};

/// The whole application. Every route is reachable from here.
pub fn build(config: AppConfig, db: Database, state: AppState) -> Result<BuiltApp<AppState>, BuildErrors> {
    App::new(config, db, state).version(v1::version()).build()
}
"#;

const APP_RS: &str = r#"//! The project's typed state and its type aliases. Written once; hook signatures then have no
//! generics. Add services (mailer, storage, rate limits) as fields: `ctx.state.mailer`.

pub struct AppState {}

pub type App = rex::App<AppState>;
pub type Version = rex::Version<AppState>;
pub type Resource = rex::Resource<AppState>;

pub type RequestCtx = rex::RequestCtx<AppState>;
pub type BeforeInsert = rex::BeforeInsert<AppState>;
pub type AfterInsert = rex::AfterInsert<AppState>;
pub type ListQuery = rex::ListQuery<AppState>;
pub type PageResult = rex::PageResult<AppState>;
pub type AllResult = rex::AllResult<AppState>;
pub type ShowQuery = rex::ShowQuery<AppState>;
pub type ShowResult = rex::ShowResult<AppState>;
pub type ItemQuery = rex::ItemQuery<AppState>;
pub type FoundItem = rex::FoundItem<AppState>;
pub type BeforeUpdate = rex::BeforeUpdate<AppState>;
pub type AfterUpdate = rex::AfterUpdate<AppState>;
pub type BeforeDelete = rex::BeforeDelete<AppState>;
pub type AfterDelete = rex::AfterDelete<AppState>;
"#;

const V1_RS: &str = r#"//! API version 1: `/api/v1/..`. Add a resource per table:
//!
//! ```ignore
//! mod users;   // src/v1/users.rs: pub fn resource() -> Resource { Resource::new("users", &users::TABLE).add(..) }
//! Version::new("v1").resource(users::resource())
//! ```
//! See LLM.md for the whole API.

use crate::app::Version;

pub fn version() -> Version {
    Version::new("v1")
}
"#;

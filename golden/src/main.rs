use std::sync::Arc;

use golden::app::AppState;
use golden::mailer::Mailer;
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

    // `cargo run -- migrate` applies migrations/<backend>/*.sql and exits.
    if std::env::args().nth(1).as_deref() == Some("migrate") {
        return golden::migrate::run(&db).await;
    }

    let state = AppState { mailer: Arc::new(Mailer::new()), admin_token: rex::env::required("ADMIN_TOKEN")? };
    let app = golden::build(config, db, state)?;
    app.run().await // `cargo run -- rex routes` prints the routes instead of serving
}

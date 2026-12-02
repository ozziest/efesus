use std::sync::Arc;

use efesus::{AppConfig, Database};
use golden::app::AppState;
use golden::mailer::Mailer;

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

    // `cargo run -- migrate` applies migrations/<backend>/*.sql and exits.
    if std::env::args().nth(1).as_deref() == Some("migrate") {
        return golden::migrate::run(&db).await;
    }

    let state = AppState::new(Arc::new(Mailer::new()), efesus::env::required("ADMIN_TOKEN")?);
    let app = golden::build(config, db, state)?;
    app.run().await // `cargo run -- efesus routes` prints the routes instead of serving
}

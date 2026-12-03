//! Runs each golden test on SQLite and on Postgres (see docker-compose.yml), after the real
//! migrations. `EFESUS_SKIP_POSTGRES=1` runs SQLite only (reported loudly).
#![allow(dead_code)]

use std::future::Future;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use efesus::testing::TestClient;
use efesus::{AppConfig, Database};
use golden::app::AppState;
use golden::mailer::Mailer;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

pub const ADMIN_TOKEN: &str = "test-admin-token";

pub struct Env {
    pub backend: &'static str,
    pub db: Database,
    pub client: TestClient,
    /// `client` plus `Authorization: Bearer <ADMIN_TOKEN>` (for DELETE).
    pub admin: TestClient,
    pub mailer: Arc<Mailer>,
    /// The database URL (to inspect the same database with other tools).
    pub url: String,
}

pub async fn each_backend<F, Fut>(test: F)
where
    F: Fn(Env) -> Fut,
    Fut: Future<Output = ()>,
{
    let dir = tempfile::tempdir().expect("tmp");
    let sqlite_url = format!("sqlite://{}", dir.path().join("golden.db").display());
    let sqlite = Database::connect(&sqlite_url).await.expect("sqlite");
    run("sqlite", sqlite, sqlite_url, &test).await;

    if std::env::var("EFESUS_SKIP_POSTGRES").is_ok_and(|v| v == "1") {
        eprintln!("!!! EFESUS_SKIP_POSTGRES=1: Postgres tests are SKIPPED");
        return;
    }
    let base = std::env::var("EFESUS_TEST_POSTGRES_URL")
        .unwrap_or_else(|_| "postgres://efesus:efesus@localhost:55432/efesus".into());
    let admin = PgPoolOptions::new()
        .max_connections(1)
        .connect(&base)
        .await
        .expect("Postgres is required (docker compose up -d)");
    let schema = format!("efesus_golden_{}", uuid::Uuid::new_v4().simple());
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}"))).execute(&admin).await.expect("schema");
    let options = PgConnectOptions::from_str(&base).expect("url").options([("search_path", schema.as_str())]);
    let pool = PgPoolOptions::new().max_connections(5).connect_with(options).await.expect("pg");
    let url = format!("{base}?options=-c%20search_path%3D{schema}");
    run("postgres", Database::Postgres(pool.clone()), url, &test).await;
    pool.close().await;
    let _ = sqlx::raw_sql(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE"))).execute(&admin).await;
}

async fn run<F, Fut>(backend: &'static str, db: Database, url: String, test: &F)
where
    F: Fn(Env) -> Fut,
    Fut: Future<Output = ()>,
{
    golden::migrate::run(&db).await.expect("migrate");
    let mailer = Arc::new(Mailer::new());
    let state = AppState::new(Arc::clone(&mailer), ADMIN_TOKEN.to_string());
    let app = golden::build(AppConfig::default(), db.clone(), state).expect("build");
    let client = app.test_client();
    let admin = client.with_header("authorization", &format!("Bearer {ADMIN_TOKEN}"));
    test(Env { backend, db, client, admin, mailer, url }).await;
}

/// Waits for something an event does on its own task.
pub async fn eventually(what: &str, check: impl Fn() -> bool) {
    for _ in 0..200 {
        if check() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("timed out waiting for: {what}");
}

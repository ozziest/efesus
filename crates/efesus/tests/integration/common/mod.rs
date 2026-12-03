//! Shared test setup. Every integration test runs once per backend:
//! - SQLite: a fresh database file in a temp dir.
//! - Postgres: a fresh schema in the database at `EFESUS_TEST_POSTGRES_URL`
//!   (default `postgres://efesus:efesus@localhost:55432/efesus`, see docker-compose.yml).
//!
//! Postgres is required. Set `EFESUS_SKIP_POSTGRES=1` to run SQLite only (it is reported loudly).
#![allow(dead_code)]

pub mod schema;

use std::future::Future;
use std::str::FromStr;
use std::time::Duration;

use efesus::Database;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

pub const DEFAULT_PG_URL: &str = "postgres://efesus:efesus@localhost:55432/efesus";

pub struct TestDb {
    pub name: &'static str,
    pub db: Database,
    cleanup: Option<(sqlx::PgPool, String)>,
    _dir: Option<tempfile::TempDir>,
}

impl TestDb {
    /// Runs DDL statements separated by `;`.
    pub async fn exec(&self, sql: &str) {
        for statement in sql.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let result = match &self.db {
                Database::Sqlite(pool) => {
                    sqlx::raw_sql(sqlx::AssertSqlSafe(statement.to_string())).execute(pool).await.map(|_| ())
                }
                Database::Postgres(pool) => {
                    sqlx::raw_sql(sqlx::AssertSqlSafe(statement.to_string())).execute(pool).await.map(|_| ())
                }
            };
            if let Err(e) = result {
                panic!("[{}] DDL failed: {e}\n{statement}", self.name);
            }
        }
    }

    pub async fn count(&self, table: &str) -> i64 {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        match &self.db {
            Database::Sqlite(pool) => sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).fetch_one(pool).await.unwrap_or(-1),
            Database::Postgres(pool) => {
                sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).fetch_one(pool).await.unwrap_or(-1)
            }
        }
    }

    pub fn is_postgres(&self) -> bool {
        matches!(self.db, Database::Postgres(_))
    }

    async fn finish(self) {
        if let Some((admin, schema)) = &self.cleanup {
            self.db_close().await;
            let _ = sqlx::query(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE"))).execute(admin).await;
        }
    }

    async fn db_close(&self) {
        if let Database::Postgres(pool) = &self.db {
            pool.close().await;
        }
    }
}

async fn sqlite() -> TestDb {
    let dir = tempfile::tempdir().expect("temp dir");
    let url = format!("sqlite://{}", dir.path().join("test.db").display());
    let db = Database::connect(&url).await.expect("sqlite connect");
    TestDb { name: "sqlite", db, cleanup: None, _dir: Some(dir) }
}

async fn postgres() -> Option<TestDb> {
    if std::env::var("EFESUS_SKIP_POSTGRES").is_ok_and(|v| v == "1") {
        eprintln!("!!! EFESUS_SKIP_POSTGRES=1: Postgres tests are SKIPPED");
        return None;
    }
    let url = std::env::var("EFESUS_TEST_POSTGRES_URL").unwrap_or_else(|_| DEFAULT_PG_URL.to_string());
    let admin = PgPoolOptions::new().max_connections(2).connect(&url).await.unwrap_or_else(|e| {
        panic!("Postgres is required for integration tests ({url}): {e}\nstart it with `docker compose up -d`, or set EFESUS_SKIP_POSTGRES=1")
    });
    let schema = format!("efesus_t_{}", uuid::Uuid::new_v4().simple());
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}"))).execute(&admin).await.expect("create schema");
    let options = PgConnectOptions::from_str(&url).expect("pg url").options([("search_path", schema.as_str())]);
    let pool = PgPoolOptions::new().max_connections(5).connect_with(options).await.expect("pg connect");
    Some(TestDb { name: "postgres", db: Database::Postgres(pool), cleanup: Some((admin, schema)), _dir: None })
}

/// Runs `test` on SQLite, then on Postgres. `ddl` gets the backend name and returns its DDL.
pub async fn each_backend<F, Fut>(ddl: fn(&str) -> String, test: F)
where
    F: Fn(TestDb) -> Fut,
    Fut: Future<Output = TestDb>,
{
    let mut dbs = vec![sqlite().await];
    if let Some(pg) = postgres().await {
        dbs.push(pg);
    }
    for db in dbs {
        db.exec(&ddl(db.name)).await;
        let db = test(db).await;
        db.finish().await;
    }
}

/// Waits until `check` is true (events run on their own tasks).
pub async fn eventually(what: &str, check: impl Fn() -> bool) {
    for _ in 0..200 {
        if check() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("timed out waiting for: {what}");
}

/// Gives spawned events a moment, to assert that something did NOT happen.
pub async fn settle() {
    tokio::time::sleep(Duration::from_millis(100)).await;
}

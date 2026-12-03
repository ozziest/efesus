//! `efesus schema pull` reads SQLite and Postgres into the same generated code.

use std::process::ExitCode;

use efesus_cli::{codegen, commands, introspect};

const SQLITE_DDL: &str = "
    CREATE TABLE users (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        email VARCHAR(255) NOT NULL,
        age INT,
        score REAL,
        active BOOLEAN NOT NULL,
        bio TEXT,
        external_id UUID,
        settings JSON,
        avatar BLOB,
        created_at TIMESTAMP
    );
    CREATE TABLE tags (id INTEGER PRIMARY KEY, label TEXT NOT NULL);
    CREATE TABLE no_key (name TEXT)";

const PG_DDL: &str = "
    CREATE TABLE users (
        id BIGSERIAL PRIMARY KEY,
        email VARCHAR(255) NOT NULL,
        age INT,
        score DOUBLE PRECISION,
        active BOOLEAN NOT NULL,
        bio TEXT,
        external_id UUID,
        settings JSONB,
        avatar BYTEA,
        created_at TIMESTAMPTZ
    );
    CREATE TABLE tags (id BIGSERIAL PRIMARY KEY, label TEXT NOT NULL);
    CREATE TABLE no_key (name TEXT)";

async fn sqlite_url(dir: &tempfile::TempDir) -> String {
    let url = format!("sqlite://{}?mode=rwc", dir.path().join("t.db").display());
    let pool = sqlx::SqlitePool::connect(&url).await.expect("sqlite");
    sqlx::raw_sql(SQLITE_DDL).execute(&pool).await.expect("ddl");
    pool.close().await;
    url
}

async fn pg_url() -> Option<(String, sqlx::PgPool, String)> {
    if std::env::var("EFESUS_SKIP_POSTGRES").is_ok_and(|v| v == "1") {
        eprintln!("!!! EFESUS_SKIP_POSTGRES=1: Postgres tests are SKIPPED");
        return None;
    }
    let base = std::env::var("EFESUS_TEST_POSTGRES_URL")
        .unwrap_or_else(|_| "postgres://efesus:efesus@localhost:55432/efesus".into());
    let admin = sqlx::PgPool::connect(&base).await.expect("Postgres is required (docker compose up -d)");
    let schema = format!("efesus_cli_{}", uuid::Uuid::new_v4().simple());
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}; SET search_path TO {schema}; {PG_DDL}")))
        .execute(&admin)
        .await
        .expect("ddl");
    Some((format!("{base}?options=-c%20search_path%3D{schema}"), admin, schema))
}

#[tokio::test]
async fn both_backends_generate_the_same_code() {
    let dir = tempfile::tempdir().expect("tmp");
    let sqlite = introspect::read(&sqlite_url(&dir).await, &[]).await.expect("read sqlite");
    assert_eq!(sqlite.problems, ["no_key: skipped, it has no primary key (Efesus needs a single-column primary key)"]);
    let sqlite_files = codegen::generate(&sqlite.tables).expect("codegen");

    let users = &sqlite_files.iter().find(|(n, _)| n == "users.rs").expect("users.rs").1;
    for line in [
        "pub const TABLE: Table = Table::new(\"users\", ID, &[",
        "pub const ID:          Column = Column::new(\"users\", \"id\", ColumnType::BigInt);",
        "pub const EMAIL:       Column = Column::new(\"users\", \"email\", ColumnType::Varchar(255));",
        "pub const AGE:         Column = Column::new(\"users\", \"age\", ColumnType::Integer).nullable();",
        "pub const ACTIVE:      Column = Column::new(\"users\", \"active\", ColumnType::Boolean);",
        "pub const CREATED_AT:  Column = Column::new(\"users\", \"created_at\", ColumnType::Timestamp).nullable();",
    ] {
        assert!(users.contains(line), "missing `{line}` in\n{users}");
    }

    if let Some((url, admin, schema)) = pg_url().await {
        let pg = introspect::read(&url, &[]).await.expect("read pg");
        assert_eq!(pg.problems, sqlite.problems);
        assert_eq!(codegen::generate(&pg.tables).expect("codegen"), sqlite_files, "same schema, same code");
        let _ = sqlx::raw_sql(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE"))).execute(&admin).await;
    }
}

#[tokio::test]
async fn pull_writes_and_check_detects_drift() {
    let dir = tempfile::tempdir().expect("tmp");
    let url = sqlite_url(&dir).await;
    let config = dir.path().join("efesus.toml");
    std::fs::write(&config, format!("[database]\nurl = \"{url}\"\n[schema]\nout = \"gen\"\nexclude = [\"no_key\"]\n"))
        .expect("toml");
    let args = ["--config", config.to_str().unwrap_or_default()];

    assert_eq!(commands::pull(&args).await, Ok(ExitCode::SUCCESS));
    let mut written: Vec<String> = std::fs::read_dir(dir.path().join("gen"))
        .expect("gen")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    written.sort();
    assert_eq!(written, ["mod.rs", "tags.rs", "users.rs"]);
    assert_eq!(commands::check(&args).await, Ok(ExitCode::SUCCESS));

    let pool = sqlx::SqlitePool::connect(&url).await.expect("sqlite");
    sqlx::raw_sql("ALTER TABLE tags ADD COLUMN color TEXT").execute(&pool).await.expect("alter");
    pool.close().await;
    assert_eq!(commands::check(&args).await, Ok(ExitCode::FAILURE), "drift is exit 1");

    std::fs::write(dir.path().join("gen/users.rs"), "// hand written").expect("write");
    let refused = commands::pull(&args).await.err().unwrap_or_default();
    assert!(refused.contains("was not generated by efesus; refusing to overwrite it"), "{refused}");
}

#[tokio::test]
async fn unsupported_types_stop_the_pull() {
    let dir = tempfile::tempdir().expect("tmp");
    let url = format!("sqlite://{}?mode=rwc", dir.path().join("t.db").display());
    let pool = sqlx::SqlitePool::connect(&url).await.expect("sqlite");
    sqlx::raw_sql("CREATE TABLE prices (id INTEGER PRIMARY KEY, amount NUMERIC(10,2))")
        .execute(&pool)
        .await
        .expect("ddl");
    pool.close().await;
    let found = introspect::read(&url, &[]).await.expect("read");
    assert!(found.tables.is_empty());
    assert!(
        found.problems[0].starts_with("prices.amount: `NUMERIC(10,2)` is not supported on SQLite"),
        "{:?}",
        found.problems
    );
}

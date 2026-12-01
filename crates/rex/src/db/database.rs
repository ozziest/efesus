use std::str::FromStr;

use sqlx::postgres::{PgPool, PgPoolOptions};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};

/// Which SQL dialect a pool speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Sqlite,
    Postgres,
}

/// The connection pool. Cheap to clone.
#[derive(Clone, Debug)]
pub enum Database {
    Sqlite(SqlitePool),
    Postgres(PgPool),
}

impl Database {
    /// Connects using the URL scheme: `sqlite:` / `sqlite://` or `postgres://` / `postgresql://`.
    ///
    /// SQLite databases are created if missing and use WAL mode with foreign keys enabled.
    pub async fn connect(url: &str) -> Result<Self, sqlx::Error> {
        if url.starts_with("sqlite:") {
            let options = SqliteConnectOptions::from_str(url)?
                .create_if_missing(true)
                .journal_mode(SqliteJournalMode::Wal)
                .foreign_keys(true);
            Ok(Database::Sqlite(SqlitePoolOptions::new().connect_with(options).await?))
        } else if url.starts_with("postgres://") || url.starts_with("postgresql://") {
            Ok(Database::Postgres(PgPoolOptions::new().connect(url).await?))
        } else {
            Err(sqlx::Error::Configuration(
                "DATABASE_URL must start with `sqlite:`, `postgres://` or `postgresql://`".into(),
            ))
        }
    }

    /// A pool that connects only when a query actually runs. For unit tests of hooks.
    /// Call it inside a Tokio runtime (`#[tokio::test]`).
    pub fn lazy_for_tests() -> Self {
        match SqlitePool::connect_lazy("sqlite::memory:") {
            Ok(pool) => Database::Sqlite(pool),
            // `sqlite::memory:` is a constant, valid URL; parsing it cannot fail in practice.
            Err(_) => Database::Sqlite(SqlitePool::connect_lazy_with(SqliteConnectOptions::new().in_memory(true))),
        }
    }

    pub fn backend(&self) -> Backend {
        match self {
            Database::Sqlite(_) => Backend::Sqlite,
            Database::Postgres(_) => Backend::Postgres,
        }
    }
}

impl From<SqlitePool> for Database {
    fn from(pool: SqlitePool) -> Self {
        Database::Sqlite(pool)
    }
}

impl From<PgPool> for Database {
    fn from(pool: PgPool) -> Self {
        Database::Postgres(pool)
    }
}

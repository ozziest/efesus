//! Migrations are plain SQL per backend (Rex has no migration tool; this uses sqlx's runtime
//! migrator, no macros). After changing them: run `cargo run -- migrate`, then `rex schema pull`.

use std::path::Path;

use rex::Database;
use sqlx::migrate::Migrator;

pub async fn run(db: &Database) -> Result<(), rex::Error> {
    let dir = match db {
        Database::Sqlite(_) => "migrations/sqlite",
        Database::Postgres(_) => "migrations/postgres",
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    let migrator = Migrator::new(path).await.map_err(|e| rex::Error::Config(format!("cannot read migrations: {e}")))?;
    let result = match db {
        Database::Sqlite(pool) => migrator.run(pool).await,
        Database::Postgres(pool) => migrator.run(pool).await,
    };
    result.map_err(|e| rex::Error::Config(format!("migration failed: {e}")))
}

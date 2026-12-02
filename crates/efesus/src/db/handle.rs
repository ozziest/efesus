use sea_query::{PostgresQueryBuilder, QueryStatementWriter, SqliteQueryBuilder, Values};

use super::tx::{Tx, TxHandle};
use super::{Backend, Database};

/// The database handle in every context (`ctx.db`). Cheap to clone.
///
/// Inside an endpoint with `.transaction()` it points at the request transaction; otherwise at
/// the pool. Events always get a pool handle (see [`Db::detached`]).
#[derive(Clone)]
pub struct Db {
    pub(crate) pool: Database,
    pub(crate) tx: Option<TxHandle>,
}

impl Db {
    pub fn new(pool: Database) -> Self {
        Self { pool, tx: None }
    }

    /// A handle whose pool connects only if a query runs. For unit tests of hooks.
    pub fn lazy_for_tests() -> Self {
        Self::new(Database::lazy_for_tests())
    }

    /// Opens a transaction. Returns the request handle and the handle the wrapper keeps.
    pub(crate) async fn begin(pool: &Database) -> Result<(Db, TxHandle), sqlx::Error> {
        let tx = match pool {
            Database::Sqlite(p) => Tx::Sqlite(p.begin().await?),
            Database::Postgres(p) => Tx::Postgres(p.begin().await?),
        };
        let handle = TxHandle::new(tx);
        Ok((Db { pool: pool.clone(), tx: Some(handle.clone()) }, handle))
    }

    /// Same pool, never the transaction. Events receive this.
    pub fn detached(&self) -> Db {
        Db { pool: self.pool.clone(), tx: None }
    }

    pub fn is_transaction(&self) -> bool {
        self.tx.is_some()
    }

    pub fn backend(&self) -> Backend {
        self.pool.backend()
    }

    pub fn pool(&self) -> &Database {
        &self.pool
    }

    /// Renders a sea-query statement for this backend (`?` for SQLite, `$1` for Postgres).
    pub(crate) fn render<S: QueryStatementWriter>(&self, stmt: &S) -> (String, Values) {
        match self.backend() {
            Backend::Sqlite => stmt.build(SqliteQueryBuilder),
            Backend::Postgres => stmt.build(PostgresQueryBuilder),
        }
    }
}

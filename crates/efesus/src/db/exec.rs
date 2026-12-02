//! The only place that hands SQL text to sqlx. See the safety invariant in `db/mod.rs`.

use sea_query::{QueryStatementWriter, Values};
use sqlx::{AssertSqlSafe, Row};

use super::bind::{bind_pg, bind_sqlite};
use super::decode::{pg_row, sqlite_row};
use super::tx::Tx;
use super::{Database, Db};
use crate::error::Halt;
use crate::record::Record;
use crate::schema::Table;

impl Db {
    /// Runs a statement and decodes every row with `table`'s generated column types.
    pub(crate) async fn fetch_rows<S: QueryStatementWriter>(
        &self,
        stmt: &S,
        table: &Table,
    ) -> Result<Vec<Record>, Halt> {
        let (sql, values) = self.render(stmt);
        tracing::trace!(target: "efesus::sql", %sql);
        match &self.tx {
            None => match &self.pool {
                Database::Sqlite(pool) => {
                    let rows = sqlite_query(&sql, values)?.fetch_all(pool).await?;
                    rows.iter().map(|r| sqlite_row(r, table)).collect()
                }
                Database::Postgres(pool) => {
                    let rows = pg_query(&sql, values)?.fetch_all(pool).await?;
                    rows.iter().map(|r| pg_row(r, table)).collect()
                }
            },
            Some(handle) => {
                let mut guard = handle.0.lock().await;
                match guard.as_mut().ok_or_else(finished)? {
                    Tx::Sqlite(tx) => {
                        let rows = sqlite_query(&sql, values)?.fetch_all(&mut **tx).await?;
                        rows.iter().map(|r| sqlite_row(r, table)).collect()
                    }
                    Tx::Postgres(tx) => {
                        let rows = pg_query(&sql, values)?.fetch_all(&mut **tx).await?;
                        rows.iter().map(|r| pg_row(r, table)).collect()
                    }
                }
            }
        }
    }

    /// Runs a `SELECT COUNT(*)` statement.
    pub(crate) async fn fetch_count<S: QueryStatementWriter>(&self, stmt: &S) -> Result<i64, Halt> {
        let (sql, values) = self.render(stmt);
        tracing::trace!(target: "efesus::sql", %sql);
        let count = match &self.tx {
            None => match &self.pool {
                Database::Sqlite(pool) => sqlite_query(&sql, values)?.fetch_one(pool).await?.try_get::<i64, _>(0)?,
                Database::Postgres(pool) => pg_query(&sql, values)?.fetch_one(pool).await?.try_get::<i64, _>(0)?,
            },
            Some(handle) => {
                let mut guard = handle.0.lock().await;
                match guard.as_mut().ok_or_else(finished)? {
                    Tx::Sqlite(tx) => sqlite_query(&sql, values)?.fetch_one(&mut **tx).await?.try_get::<i64, _>(0)?,
                    Tx::Postgres(tx) => pg_query(&sql, values)?.fetch_one(&mut **tx).await?.try_get::<i64, _>(0)?,
                }
            }
        };
        Ok(count)
    }

    /// Runs a statement without rows. Returns the number of affected rows.
    pub(crate) async fn execute<S: QueryStatementWriter>(&self, stmt: &S) -> Result<u64, Halt> {
        let (sql, values) = self.render(stmt);
        tracing::trace!(target: "efesus::sql", %sql);
        let affected = match &self.tx {
            None => match &self.pool {
                Database::Sqlite(pool) => sqlite_query(&sql, values)?.execute(pool).await?.rows_affected(),
                Database::Postgres(pool) => pg_query(&sql, values)?.execute(pool).await?.rows_affected(),
            },
            Some(handle) => {
                let mut guard = handle.0.lock().await;
                match guard.as_mut().ok_or_else(finished)? {
                    Tx::Sqlite(tx) => sqlite_query(&sql, values)?.execute(&mut **tx).await?.rows_affected(),
                    Tx::Postgres(tx) => pg_query(&sql, values)?.execute(&mut **tx).await?.rows_affected(),
                }
            }
        };
        Ok(affected)
    }
}

type SqliteQuery = sqlx::query::Query<'static, sqlx::Sqlite, sqlx::sqlite::SqliteArguments>;
type PgQuery = sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments>;

// `sql` comes from `Db::render` (sea-query + schema identifiers), never from client input.
fn sqlite_query(sql: &str, values: Values) -> Result<SqliteQuery, Halt> {
    bind_sqlite(sqlx::query(AssertSqlSafe(sql.to_string())), values)
}

fn pg_query(sql: &str, values: Values) -> Result<PgQuery, Halt> {
    bind_pg(sqlx::query(AssertSqlSafe(sql.to_string())), values)
}

fn finished() -> Halt {
    Halt::internal(
        "the request transaction is already finished. A `Db` from a transactional request was used \
         after the response (for example, moved into tokio::spawn). Use an event \
         (`*_event` / `after_commit_event`), which gets a pool handle.",
    )
}

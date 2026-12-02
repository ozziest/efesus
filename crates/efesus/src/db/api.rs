//! What hooks and custom handlers call on `ctx.db`.

use serde_json::Value;

use super::Db;
use crate::error::Halt;
use crate::query::{SelectQuery, write};
use crate::record::Record;
use crate::schema::Table;
use crate::value::to_typed;

impl Db {
    /// All rows of the query.
    pub async fn all(&self, query: &SelectQuery) -> Result<Vec<Record>, Halt> {
        self.fetch_rows(&query.select_stmt(), query.table()).await
    }

    /// The first row, or `None`.
    pub async fn first(&self, query: &SelectQuery) -> Result<Option<Record>, Halt> {
        let mut query = query.clone();
        query.limit(1);
        Ok(self.all(&query).await?.into_iter().next())
    }

    /// True when the query matches at least one row.
    pub async fn exists(&self, query: &SelectQuery) -> Result<bool, Halt> {
        Ok(self.first(query).await?.is_some())
    }

    /// `COUNT(*)` of the query (ignores order, limit and offset).
    pub async fn count(&self, query: &SelectQuery) -> Result<u64, Halt> {
        let n = self.fetch_count(&query.count_stmt()).await?;
        u64::try_from(n).map_err(|_| Halt::internal(format!("COUNT(*) returned a negative number: {n}")))
    }

    /// `INSERT .. RETURNING *`: the stored row. Every key of `values` must be a column of
    /// `table`, and every value must fit its column type (500 otherwise: this is code, not client
    /// input; validate client data with `efesus::form` first).
    pub async fn insert(&self, table: &'static Table, values: &Record) -> Result<Record, Halt> {
        let stmt = write::insert(table, values)?;
        self.fetch_rows(&stmt, table)
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| Halt::internal("INSERT .. RETURNING returned no row"))
    }

    /// `UPDATE .. WHERE pk = id RETURNING *`: the stored row, or `None` when no row has that id.
    /// With no values, nothing runs and the current row is returned.
    pub async fn update(
        &self,
        table: &'static Table,
        id: impl Into<Value>,
        values: &Record,
    ) -> Result<Option<Record>, Halt> {
        let id = id.into();
        let pk = pk_value(table, &id)?;
        match write::update(table, &pk, values)? {
            Some(stmt) => Ok(self.fetch_rows(&stmt, table).await?.into_iter().next()),
            None => {
                let mut query = SelectQuery::new(table);
                query.where_eq(table.primary_key, id)?;
                self.first(&query).await
            }
        }
    }

    /// `DELETE .. WHERE pk = id`. Returns how many rows were deleted (0 or 1).
    pub async fn delete(&self, table: &'static Table, id: impl Into<Value>) -> Result<u64, Halt> {
        let pk = pk_value(table, &id.into())?;
        self.execute(&write::delete(table, &pk)).await
    }
}

fn pk_value(table: &Table, id: &Value) -> Result<crate::value::SqlValue, Halt> {
    to_typed(table.primary_key, id)
        .map_err(|e| Halt::internal(format!("id for {} is invalid: {}", table.primary_key.qualified(), e.message())))
}

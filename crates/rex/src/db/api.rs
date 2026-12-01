//! What hooks and custom handlers call on `ctx.db`.

use super::Db;
use crate::error::Halt;
use crate::query::SelectQuery;
use crate::record::Record;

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
}

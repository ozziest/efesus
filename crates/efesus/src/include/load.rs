use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

use serde_json::Value;

use super::{Include, WithRequest};
use crate::db::Db;
use crate::error::Halt;
use crate::http::Request;
use crate::query::{Order, SelectQuery};
use crate::record::Record;
use crate::schema::RelationKind;
use crate::value::to_typed;

/// Values per `IN (..)` query; well under the bind limits of SQLite and PostgreSQL.
const CHUNK: usize = 500;

type LoadFuture<'a> = Pin<Box<dyn Future<Output = Result<(), Halt>> + Send + 'a>>;

/// Adds every requested relation to `rows` (raw rows; the parent's view runs later).
pub(crate) fn load<'a>(
    db: &'a Db,
    req: &'a Request,
    includes: &'a [Include],
    requested: &'a [WithRequest],
    rows: &'a mut [Record],
) -> LoadFuture<'a> {
    Box::pin(async move {
        for request in requested {
            let Some(include) = includes.iter().find(|i| i.name() == request.name) else {
                // A hook removed or renamed an include of `ctx.conditions.with`: nothing to load.
                return Err(Halt::internal(format!("with: `{}` is not an include of this endpoint", request.name)));
            };
            load_one(db, req, include, request, rows).await?;
        }
        Ok(())
    })
}

async fn load_one(
    db: &Db,
    req: &Request,
    include: &Include,
    request: &WithRequest,
    rows: &mut [Record],
) -> Result<(), Halt> {
    let relation = include.relation;
    let mut keys: Vec<Value> = Vec::new();
    for row in rows.iter() {
        if let Some(value) = row.get(relation.local).filter(|v| !v.is_null())
            && !keys.contains(value)
        {
            keys.push(value.clone());
        }
    }

    let mut related: Vec<Record> = Vec::new();
    for chunk in keys.chunks(CHUNK) {
        let typed = chunk.iter().map(|v| to_typed(relation.remote, v)).collect::<Result<Vec<_>, _>>().map_err(|e| {
            Halt::internal(format!(
                "include {}: key does not fit {}: {}",
                relation.name,
                relation.remote.qualified(),
                e.message()
            ))
        })?;
        let mut query = SelectQuery::new(include.view.table);
        query.where_in(relation.remote, typed)?;
        if let Some(column) = include.soft_delete {
            query.where_null(column)?;
        }
        for (column, order) in &include.order {
            query.order_by(*column, *order)?;
        }
        let pk = include.view.table.primary_key;
        if !query.is_ordered_by(pk) {
            query.order_by(pk, Order::Asc)?;
        }
        related.extend(db.all(&query).await?);
    }

    // Children first, on the raw related rows (their link columns are still there).
    load(db, req, &include.children, &request.children, &mut related).await?;

    let mut grouped: HashMap<String, Vec<Value>> = HashMap::new();
    for row in related {
        let key = row.get(relation.remote).map(Value::to_string).unwrap_or_default();
        let shown = include.presenter.apply(row, req, request.fields.as_deref())?;
        grouped.entry(key).or_default().push(shown.into_json());
    }
    for row in rows.iter_mut() {
        let key = row.get(relation.local).filter(|v| !v.is_null()).map(Value::to_string);
        let found = key.and_then(|k| grouped.get(&k));
        let value = match relation.kind {
            RelationKind::HasOne => found.and_then(|list| list.first().cloned()).unwrap_or(Value::Null),
            RelationKind::HasMany => Value::Array(found.cloned().unwrap_or_default()),
        };
        row.set_extra(relation.name, value);
    }
    Ok(())
}

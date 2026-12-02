//! INSERT / UPDATE / DELETE statements built from a form. Internal: handlers use them.

use sea_query::{DeleteStatement, Expr, ExprTrait, InsertStatement, Query, UpdateStatement};

use crate::error::Halt;
use crate::record::Record;
use crate::schema::{Column, Table};
use crate::value::{SqlValue, to_typed};

/// Converts every form field to its column type. Keys that are not columns of `table` stop the
/// statement: only schema identifiers may become SQL. At this point the client data was already
/// checked (400) by `form::check_types`, so a failure here comes from a hook: 500.
fn typed_fields(table: &Table, form: &Record) -> Result<Vec<(Column, SqlValue)>, Halt> {
    form.as_map()
        .iter()
        .map(|(key, value)| {
            let column = table.find(key).ok_or_else(|| {
                Halt::internal(format!("form contains \"{key}\", which is not a column of {}", table.name))
            })?;
            let typed = to_typed(column, value).map_err(|e| {
                Halt::internal(format!("form value for {} set by code is invalid: {}", column.qualified(), e.message()))
            })?;
            Ok((column, typed))
        })
        .collect()
}

/// `INSERT INTO t (..) VALUES (..) RETURNING <all columns>`
pub(crate) fn insert(table: &'static Table, form: &Record) -> Result<InsertStatement, Halt> {
    let fields = typed_fields(table, form)?;
    let mut stmt = Query::insert();
    stmt.into_table(table.name);
    if fields.is_empty() {
        stmt.or_default_values();
    } else {
        stmt.columns(fields.iter().map(|(c, _)| c.name));
        stmt.values(fields.into_iter().map(|(_, v)| Expr::val(v)))
            .map_err(|e| Halt::internal(format!("cannot build INSERT: {e}")))?;
    }
    stmt.returning(Query::returning().columns(table.columns.iter().map(|c| c.name)));
    Ok(stmt)
}

/// `UPDATE t SET .. WHERE pk = id RETURNING <all columns>`. `None` when there is nothing to set.
pub(crate) fn update(table: &'static Table, id: &SqlValue, form: &Record) -> Result<Option<UpdateStatement>, Halt> {
    let fields = typed_fields(table, form)?;
    if fields.is_empty() {
        return Ok(None);
    }
    let pk = table.primary_key;
    let mut stmt = Query::update();
    stmt.table(table.name)
        .values(fields.into_iter().map(|(c, v)| (c.name, Expr::val(v))))
        .and_where(Expr::col((pk.table, pk.name)).eq(id.clone()))
        .returning(Query::returning().columns(table.columns.iter().map(|c| c.name)));
    Ok(Some(stmt))
}

/// `UPDATE t SET column = now WHERE pk = id AND column IS NULL RETURNING <all columns>`.
/// No row back means another request deleted it first.
pub(crate) fn soft_delete(
    table: &'static Table,
    id: &SqlValue,
    column: Column,
    now: &str,
) -> Result<UpdateStatement, Halt> {
    let typed = to_typed(column, &serde_json::Value::from(now)).map_err(|e| {
        Halt::internal(format!("soft delete time for {} is invalid: {}", column.qualified(), e.message()))
    })?;
    let pk = table.primary_key;
    let mut stmt = Query::update();
    stmt.table(table.name)
        .value(column.name, Expr::val(typed))
        .and_where(Expr::col((pk.table, pk.name)).eq(id.clone()))
        .and_where(Expr::col((column.table, column.name)).is_null())
        .returning(Query::returning().columns(table.columns.iter().map(|c| c.name)));
    Ok(stmt)
}

/// `DELETE FROM t WHERE pk = id`
pub(crate) fn delete(table: &'static Table, id: &SqlValue) -> DeleteStatement {
    let pk = table.primary_key;
    let mut stmt = Query::delete();
    stmt.from_table(table.name).and_where(Expr::col((pk.table, pk.name)).eq(id.clone()));
    stmt
}

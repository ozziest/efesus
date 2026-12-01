use sqlx::Row;
use sqlx::postgres::PgPoolOptions;

use super::{Introspection, assemble, pg_type};

const COLUMNS: &str = "
    SELECT c.table_name::text AS table_name, c.column_name::text AS column_name, c.udt_name::text AS udt_name,
           c.is_nullable::text AS is_nullable, c.character_maximum_length::int4 AS max_length
    FROM information_schema.columns c
    JOIN information_schema.tables t ON t.table_schema = c.table_schema AND t.table_name = c.table_name
    WHERE c.table_schema = current_schema() AND t.table_type = 'BASE TABLE'
    ORDER BY c.table_name, c.ordinal_position";

const PRIMARY_KEYS: &str = "
    SELECT kcu.table_name::text AS table_name, kcu.column_name::text AS column_name
    FROM information_schema.table_constraints tc
    JOIN information_schema.key_column_usage kcu
      ON tc.constraint_name = kcu.constraint_name AND tc.table_schema = kcu.table_schema AND tc.table_name = kcu.table_name
    WHERE tc.constraint_type = 'PRIMARY KEY' AND tc.table_schema = current_schema()
    ORDER BY kcu.table_name, kcu.ordinal_position";

pub(crate) async fn read(url: &str) -> Result<Introspection, String> {
    let pool =
        PgPoolOptions::new().max_connections(1).connect(url).await.map_err(|e| format!("cannot connect: {e}"))?;
    let columns = sqlx::query(COLUMNS).fetch_all(&pool).await.map_err(|e| format!("cannot read columns: {e}"))?;
    let keys =
        sqlx::query(PRIMARY_KEYS).fetch_all(&pool).await.map_err(|e| format!("cannot read primary keys: {e}"))?;
    pool.close().await;

    let mut primary_keys: Vec<(String, String)> = Vec::new();
    for row in keys {
        primary_keys.push((
            row.try_get("table_name").map_err(|e| e.to_string())?,
            row.try_get("column_name").map_err(|e| e.to_string())?,
        ));
    }

    let mut tables: Vec<(String, Vec<_>)> = Vec::new();
    for row in columns {
        let table: String = row.try_get("table_name").map_err(|e| e.to_string())?;
        let name: String = row.try_get("column_name").map_err(|e| e.to_string())?;
        let udt: String = row.try_get("udt_name").map_err(|e| e.to_string())?;
        let nullable: String = row.try_get("is_nullable").map_err(|e| e.to_string())?;
        let max_length: Option<i32> = row.try_get("max_length").map_err(|e| e.to_string())?;
        let entry = (name, pg_type(&udt, max_length), nullable == "YES");
        match tables.iter_mut().find(|(t, _)| *t == table) {
            Some((_, list)) => list.push(entry),
            None => tables.push((table, vec![entry])),
        }
    }

    let mut out = Introspection::default();
    for (table, raw) in tables {
        let keys: Vec<String> = primary_keys.iter().filter(|(t, _)| *t == table).map(|(_, c)| c.clone()).collect();
        assemble(&table, raw, &keys, &mut out);
    }
    Ok(out)
}

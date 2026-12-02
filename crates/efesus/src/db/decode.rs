//! Rows → `Record`, using the generated column types. Decoding is strict: a value that does not
//! match the schema is an error ("schema drift"), never a silently wrong JSON value.

use serde_json::{Map, Number, Value as Json};
use sqlx::postgres::PgRow;
use sqlx::sqlite::SqliteRow;
use sqlx::{Column as _, Row, TypeInfo, ValueRef};

use crate::error::Halt;
use crate::record::Record;
use crate::schema::{Column, ColumnType, Table};
use crate::value::{format_timestamp, parse_timestamp};

pub(crate) fn sqlite_row(row: &SqliteRow, table: &Table) -> Result<Record, Halt> {
    let mut map = Map::new();
    for (i, meta) in row.columns().iter().enumerate() {
        let column = known(table, meta.name())?;
        let raw = row.try_get_raw(i)?;
        let value = if raw.is_null() {
            Json::Null
        } else {
            let storage = raw.type_info().name().to_string();
            drop(raw);
            sqlite_value(row, i, column, &storage)?
        };
        map.insert(column.name.to_string(), value);
    }
    Ok(Record::from_map(map))
}

fn sqlite_value(row: &SqliteRow, i: usize, column: Column, storage: &str) -> Result<Json, Halt> {
    let text = || row.try_get::<String, _>(i);
    Ok(match (column.ty, storage) {
        (ColumnType::Integer | ColumnType::BigInt, "INTEGER") => Json::from(row.try_get::<i64, _>(i)?),
        (ColumnType::Boolean, "INTEGER") => match row.try_get::<i64, _>(i)? {
            0 => Json::Bool(false),
            1 => Json::Bool(true),
            other => return Err(drift_value(column, &other.to_string())),
        },
        (ColumnType::Real, "REAL" | "INTEGER") => float(column, row.try_get::<f64, _>(i)?)?,
        (ColumnType::Text | ColumnType::Varchar(_) | ColumnType::Uuid | ColumnType::Numeric, "TEXT") => {
            Json::from(text()?)
        }
        (ColumnType::Timestamp, "TEXT") => {
            let raw = text()?;
            let at = parse_timestamp(&raw).ok_or_else(|| drift_value(column, &raw))?;
            Json::from(format_timestamp(&at))
        }
        (ColumnType::Json, "TEXT") => {
            serde_json::from_str(&text()?).map_err(|e| drift_value(column, &e.to_string()))?
        }
        // A JSON-typed column with NUMERIC affinity stores `5` as an integer; same value.
        (ColumnType::Json, "INTEGER") => Json::from(row.try_get::<i64, _>(i)?),
        (ColumnType::Json, "REAL") => float(column, row.try_get::<f64, _>(i)?)?,
        (ColumnType::Blob, "BLOB") => Json::from(row.try_get::<Vec<u8>, _>(i)?),
        (_, storage) => return Err(drift(column, storage)),
    })
}

pub(crate) fn pg_row(row: &PgRow, table: &Table) -> Result<Record, Halt> {
    let mut map = Map::new();
    for (i, meta) in row.columns().iter().enumerate() {
        let column = known(table, meta.name())?;
        let raw = row.try_get_raw(i)?;
        let value = if raw.is_null() {
            Json::Null
        } else {
            let pg_type = raw.type_info().name().to_string();
            drop(raw);
            pg_value(row, i, column, &pg_type)?
        };
        map.insert(column.name.to_string(), value);
    }
    Ok(Record::from_map(map))
}

fn pg_value(row: &PgRow, i: usize, column: Column, pg_type: &str) -> Result<Json, Halt> {
    Ok(match (column.ty, pg_type) {
        (ColumnType::Integer, "INT2") => Json::from(row.try_get::<i16, _>(i)?),
        (ColumnType::Integer, "INT4") => Json::from(row.try_get::<i32, _>(i)?),
        (ColumnType::BigInt, "INT8") => Json::from(row.try_get::<i64, _>(i)?),
        (ColumnType::Real, "FLOAT4") => float(column, f64::from(row.try_get::<f32, _>(i)?))?,
        (ColumnType::Real, "FLOAT8") => float(column, row.try_get::<f64, _>(i)?)?,
        (ColumnType::Boolean, "BOOL") => Json::from(row.try_get::<bool, _>(i)?),
        (ColumnType::Text, "TEXT") | (ColumnType::Varchar(_), "VARCHAR" | "BPCHAR") => {
            Json::from(row.try_get::<String, _>(i)?)
        }
        (ColumnType::Timestamp, "TIMESTAMPTZ") => {
            Json::from(format_timestamp(&row.try_get::<chrono::DateTime<chrono::Utc>, _>(i)?))
        }
        (ColumnType::Uuid, "UUID") => Json::from(row.try_get::<uuid::Uuid, _>(i)?.to_string()),
        (ColumnType::Numeric, "NUMERIC") => Json::from(row.try_get::<rust_decimal::Decimal, _>(i)?.to_string()),
        (ColumnType::Json, "JSON" | "JSONB") => row.try_get::<Json, _>(i)?,
        (ColumnType::Blob, "BYTEA") => Json::from(row.try_get::<Vec<u8>, _>(i)?),
        (_, other) => return Err(drift(column, other)),
    })
}

fn known(table: &Table, name: &str) -> Result<Column, Halt> {
    table.find(name).ok_or_else(|| {
        Halt::internal(format!(
            "query returned column `{name}`, which is not in the generated schema of {}",
            table.name
        ))
    })
}

fn float(column: Column, f: f64) -> Result<Json, Halt> {
    Number::from_f64(f).map(Json::Number).ok_or_else(|| drift_value(column, &f.to_string()))
}

fn drift(column: Column, found: &str) -> Halt {
    Halt::internal(format!(
        "schema drift: {} is {:?} in the generated schema but {found} in the database. fix: run `efesus schema pull`",
        column.qualified(),
        column.ty
    ))
}

fn drift_value(column: Column, found: &str) -> Halt {
    Halt::internal(format!(
        "schema drift: {} holds `{found}`, which is not a valid {:?} value. fix: correct the data or run `efesus schema pull`",
        column.qualified(),
        column.ty
    ))
}

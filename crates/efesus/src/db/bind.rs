//! sea-query values → sqlx parameters. (sea-query-binder lags behind sqlx 0.9, so Efesus has its
//! own.) An unsupported value is an error, never a panic.

use sea_query::{Value as V, Values};
use sqlx::postgres::PgArguments;
use sqlx::sqlite::SqliteArguments;
use sqlx::{Postgres, Sqlite};

use crate::error::Halt;
use crate::value::format_timestamp;

type SqliteQuery<'q> = sqlx::query::Query<'q, Sqlite, SqliteArguments>;
type PgQuery<'q> = sqlx::query::Query<'q, Postgres, PgArguments>;

pub(crate) fn bind_sqlite(mut q: SqliteQuery<'_>, values: Values) -> Result<SqliteQuery<'_>, Halt> {
    for value in values.0 {
        q = match value {
            V::Bool(v) => q.bind(v),
            V::Int(v) => q.bind(v.map(i64::from)),
            V::BigInt(v) => q.bind(v),
            V::BigUnsigned(v) => q.bind(v.map(to_i64).transpose()?),
            V::Double(v) => q.bind(v),
            V::String(v) => q.bind(v),
            V::Bytes(v) => q.bind(v),
            // SQLite has no native type for these: canonical text.
            V::ChronoDateTimeUtc(v) => q.bind(v.map(|at| format_timestamp(&at))),
            V::Uuid(v) => q.bind(v.map(|u| u.to_string())),
            V::Decimal(v) => q.bind(v.map(|d| d.to_string())),
            V::Json(v) => q.bind(v.map(|j| j.to_string())),
            other => return Err(unsupported(&other)),
        };
    }
    Ok(q)
}

pub(crate) fn bind_pg(mut q: PgQuery<'_>, values: Values) -> Result<PgQuery<'_>, Halt> {
    for value in values.0 {
        q = match value {
            V::Bool(v) => q.bind(v),
            V::Int(v) => q.bind(v),
            V::BigInt(v) => q.bind(v),
            V::BigUnsigned(v) => q.bind(v.map(to_i64).transpose()?),
            V::Double(v) => q.bind(v),
            V::String(v) => q.bind(v),
            V::Bytes(v) => q.bind(v),
            V::ChronoDateTimeUtc(v) => q.bind(v),
            V::Uuid(v) => q.bind(v),
            V::Decimal(v) => q.bind(v),
            V::Json(v) => q.bind(v.map(|j| *j)),
            other => return Err(unsupported(&other)),
        };
    }
    Ok(q)
}

/// `LIMIT`/`OFFSET` arrive as unsigned. Checked, never truncated.
fn to_i64(v: u64) -> Result<i64, Halt> {
    i64::try_from(v).map_err(|_| Halt::internal(format!("value {v} does not fit into a 64-bit signed integer")))
}

fn unsupported(value: &V) -> Halt {
    Halt::internal(format!("value type not supported by this backend: {value:?}"))
}

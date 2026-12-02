/// The type of a column, as written by `efesus schema pull`.
///
/// It decides how client values are converted before they reach SQL (`efesus::value::to_typed`)
/// and how database values are turned into JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnType {
    /// 32-bit integer. Postgres `INT2`/`INT4`, SQLite `INT`.
    Integer,
    /// 64-bit integer. Postgres `INT8`, SQLite `INTEGER`.
    BigInt,
    /// Floating point. Postgres `FLOAT4`/`FLOAT8`, SQLite `REAL`.
    Real,
    /// `true`/`false`. SQLite stores 0/1.
    Boolean,
    /// Unbounded text.
    Text,
    /// Text with a maximum length in characters.
    Varchar(u32),
    /// A point in time. Postgres `TIMESTAMPTZ`; SQLite stores fixed-width UTC text.
    /// JSON form: RFC 3339 in UTC with microseconds (`2026-01-02T03:04:05.000000Z`).
    Timestamp,
    /// UUID. SQLite stores text.
    Uuid,
    /// Exact decimal. JSON form is a **string** so no precision is lost.
    Numeric,
    /// Any JSON value. SQLite stores text.
    Json,
    /// Binary data. Not accepted from JSON clients.
    Blob,
}

impl ColumnType {
    /// The Rust source form used by generated code, e.g. `ColumnType::Varchar(50)`.
    pub fn code(&self) -> String {
        match self {
            ColumnType::Varchar(n) => format!("ColumnType::Varchar({n})"),
            other => format!("ColumnType::{other:?}"),
        }
    }

    /// Short lowercase name for messages and `--explain`.
    pub fn label(&self) -> String {
        match self {
            ColumnType::Varchar(n) => format!("varchar({n})"),
            other => format!("{other:?}").to_lowercase(),
        }
    }

    pub fn is_text(&self) -> bool {
        matches!(self, ColumnType::Text | ColumnType::Varchar(_))
    }

    pub fn is_integer(&self) -> bool {
        matches!(self, ColumnType::Integer | ColumnType::BigInt)
    }
}

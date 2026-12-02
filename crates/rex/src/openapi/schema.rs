//! Column types → JSON Schema (OpenAPI 3.1 uses JSON Schema 2020-12).

use serde_json::{Map, Value, json};

use crate::schema::{Column, ColumnType, Table};

pub(crate) fn column(column: &Column) -> Value {
    let mut schema = match column.ty {
        ColumnType::Integer => json!({ "type": "integer", "format": "int32" }),
        ColumnType::BigInt => json!({ "type": "integer", "format": "int64" }),
        ColumnType::Real => json!({ "type": "number" }),
        ColumnType::Boolean => json!({ "type": "boolean" }),
        ColumnType::Text => json!({ "type": "string" }),
        ColumnType::Varchar(n) => json!({ "type": "string", "maxLength": n }),
        ColumnType::Timestamp => json!({ "type": "string", "format": "date-time" }),
        ColumnType::Uuid => json!({ "type": "string", "format": "uuid" }),
        ColumnType::Numeric => json!({ "type": "string", "format": "decimal" }),
        ColumnType::Json => json!({}),
        ColumnType::Blob => json!({ "type": "string", "contentEncoding": "base64" }),
    };
    if column.nullable
        && let Some(ty) = schema.get("type").cloned()
    {
        schema["type"] = json!([ty, "null"]);
    }
    schema
}

/// An object of `columns`; `required` lists the names that must be present.
pub(crate) fn object(columns: &[Column], required: &[&str], extra: bool) -> Value {
    let properties: Map<String, Value> = columns.iter().map(|c| (c.name.to_string(), column(c))).collect();
    let mut schema = json!({ "type": "object", "properties": properties });
    if !required.is_empty() {
        schema["required"] = json!(required);
    }
    // View maps and includes may add fields that are not columns.
    schema["additionalProperties"] = json!(extra);
    schema
}

/// The output row of `table` without `hidden` columns.
pub(crate) fn row(table: &Table, hidden: &[Column]) -> Value {
    let columns: Vec<Column> = table.columns.iter().copied().filter(|c| !hidden.contains(c)).collect();
    object(&columns, &[], true)
}

pub(crate) fn errors() -> Value {
    json!({
        "type": "object",
        "properties": { "errors": { "type": "object", "additionalProperties": { "type": "array", "items": { "type": "string" } } } }
    })
}

pub(crate) fn error() -> Value {
    json!({ "type": "object", "properties": { "error": { "type": "string" } } })
}

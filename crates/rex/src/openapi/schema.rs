//! Column types → JSON Schema of what the server writes (OpenAPI 3.1 uses JSON Schema
//! 2020-12), and the shared error and pagination shapes. What the server reads is in `input`.

use serde_json::{Value, json};

use crate::schema::{Column, ColumnType};

/// A column value in a response, as `db::decode` writes it.
pub(crate) fn output(column: &Column) -> Value {
    let mut schema = match column.ty {
        ColumnType::Integer => json!({ "type": "integer", "format": "int32" }),
        ColumnType::BigInt => json!({ "type": "integer", "format": "int64" }),
        ColumnType::Real => json!({ "type": "number" }),
        ColumnType::Boolean => json!({ "type": "boolean" }),
        ColumnType::Text => json!({ "type": "string" }),
        ColumnType::Varchar(n) => json!({ "type": "string", "maxLength": n }),
        // `format_timestamp`: RFC 3339, UTC, microseconds.
        ColumnType::Timestamp => json!({ "type": "string", "format": "date-time" }),
        ColumnType::Uuid => json!({ "type": "string", "format": "uuid" }),
        // A string, so no precision is lost.
        ColumnType::Numeric => json!({ "type": "string", "format": "decimal" }),
        ColumnType::Json => json!({}),
        // The bytes as a JSON array of numbers.
        ColumnType::Blob => json!({ "type": "array", "items": { "type": "integer", "minimum": 0, "maximum": 255 } }),
    };
    if column.nullable
        && let Some(ty) = schema.get("type").cloned()
    {
        schema["type"] = json!([ty, "null"]);
    }
    schema
}

/// `{ "error": "..." }`: every error but validation.
pub(crate) fn error() -> Value {
    json!({
        "type": "object",
        "properties": { "error": { "type": "string" } },
        "required": ["error"],
    })
}

/// `{ "errors": { "email": ["..."] } }`: validation, every failing field at once.
pub(crate) fn validation_errors() -> Value {
    json!({
        "type": "object",
        "properties": {
            "errors": { "type": "object", "additionalProperties": { "type": "array", "items": { "type": "string" } } }
        },
        "required": ["errors"],
    })
}

/// `pagination` of a paginate response (`query::Page::to_json`).
pub(crate) fn pagination() -> Value {
    let count = json!({ "type": "integer", "minimum": 0 });
    json!({
        "type": "object",
        "properties": {
            "total": count, "lastPage": count, "perPage": count,
            "currentPage": { "type": "integer", "minimum": 1 }, "from": count, "to": count,
        },
        "required": ["total", "lastPage", "perPage", "currentPage", "from", "to"],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_types() {
        let age = Column::new("users", "age", ColumnType::Integer).nullable();
        assert_eq!(output(&age), json!({ "type": ["integer", "null"], "format": "int32" }));
        let blob = Column::new("files", "data", ColumnType::Blob);
        assert_eq!(output(&blob)["type"], "array", "bytes are written as a number array");
        let price = Column::new("items", "price", ColumnType::Numeric);
        assert_eq!(output(&price)["type"], "string");
    }
}

use serde_json::Value;

use crate::error::Halt;
use crate::schema::{Column, Table};
use crate::value::{SqlValue, to_typed};

/// Converts a value that came from **code** (a hook or handler), not from the client. A mismatch
/// is a programmer error: 500 with an explanation in the log.
pub(crate) fn code_value(op: &str, table: &Table, column: Column, value: &Value) -> Result<SqlValue, Halt> {
    if !table.contains(&column) {
        return Err(Halt::internal(format!("{op}: {} is not a column of {}", column.qualified(), table.name)));
    }
    to_typed(column, value).map_err(|_| {
        Halt::internal(format!("{op}: {} is {:?}, got {value}", column.qualified(), column.ty))
    })
}

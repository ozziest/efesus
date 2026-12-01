use serde_json::Value;

use crate::error::{ApiError, Halt};
use crate::record::Record;
use crate::schema::Column;

/// Builds the form from the body: only `fillable` keys; everything else is dropped.
/// A body that is not a JSON object (or empty) is a 400.
pub fn pick(body: &Value, fillable: &[Column]) -> Result<Record, Halt> {
    let object = match body {
        Value::Null => return Ok(Record::new()),
        Value::Object(map) => map,
        _ => return Err(ApiError::bad_request("The request body must be a JSON object.").into()),
    };
    let mut form = Record::new();
    for column in fillable {
        if let Some(value) = object.get(column.name) {
            form.set(*column, value.clone());
        }
    }
    Ok(form)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::ColumnType;
    use serde_json::json;

    const NAME: Column = Column::new("users", "name", ColumnType::Text);

    #[test]
    fn drops_unknown_keys() {
        let form = pick(&json!({ "name": "Ada", "is_admin": true }), &[NAME]).ok().unwrap_or_default();
        assert_eq!(form.into_json(), json!({ "name": "Ada" }));
        assert!(pick(&json!([1]), &[NAME]).is_err());
        assert!(pick(&Value::Null, &[NAME]).is_ok_and(|f| f.is_empty()));
    }
}

use serde_json::{Map, Value};

use crate::error::ApiError;
use crate::record::Record;
use crate::rules::Rules;
use crate::schema::Table;
use crate::value::to_typed;

/// Runs the rules (if any) and the column type checks, and returns all problems at once as
/// `400 { "errors": { field: [..] } }`.
///
/// Type checks always run, even without rules: they protect data integrity (`The age must be an
/// integer.`, `The name must be at most 50 characters.`), while rules are business rules.
pub fn validate(table: &Table, rules: Option<&Rules>, form: &Record, language: &str) -> Result<(), ApiError> {
    validate_on(table, rules, form, form, language)
}

/// Like `validate`, but the rules see `subject` (for `patch`: the current row merged with the
/// form), while the type checks still run on the sent `form` only.
pub fn validate_on(
    table: &Table,
    rules: Option<&Rules>,
    subject: &Record,
    form: &Record,
    language: &str,
) -> Result<(), ApiError> {
    let mut errors: Map<String, Value> = rules.map(|r| r.check(subject, language)).unwrap_or_default();
    for (key, value) in form.as_map() {
        let Some(column) = table.find(key) else { continue };
        if let Err(type_error) = to_typed(column, value) {
            let list = errors.entry(key.clone()).or_insert_with(|| Value::Array(Vec::new()));
            if let Value::Array(messages) = list {
                let message = Value::from(type_error.msg.render(language));
                if !messages.contains(&message) {
                    messages.push(message);
                }
            }
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(ApiError::validation(errors)) }
}

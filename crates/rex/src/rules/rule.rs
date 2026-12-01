use std::sync::Arc;

use serde_json::Value;

use crate::record::Record;

type Check = dyn Fn(&str, &Value, &Record) -> Result<(), String> + Send + Sync;

/// One validation rule. Build it with the functions in `rex::rules` (`required()`, `min(3)`...).
#[derive(Clone)]
pub struct Rule {
    name: String,
    runs_on_missing: bool,
    check: Arc<Check>,
}

impl Rule {
    /// `check(field, value, whole_record)` returns the client-facing message on failure.
    pub fn new(
        name: impl Into<String>,
        check: impl Fn(&str, &Value, &Record) -> Result<(), String> + Send + Sync + 'static,
    ) -> Self {
        Self { name: name.into(), runs_on_missing: false, check: Arc::new(check) }
    }

    /// Like `new`, but also runs when the value is missing or `null` (only `required` needs it).
    pub(crate) fn on_missing(mut self) -> Self {
        self.runs_on_missing = true;
        self
    }

    /// Rule name with arguments, e.g. `max(50)`, for `--explain`.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn run(&self, field: &str, value: Option<&Value>, record: &Record) -> Result<(), String> {
        match value {
            None | Some(Value::Null) if !self.runs_on_missing => Ok(()),
            None => (self.check)(field, &Value::Null, record),
            Some(v) => (self.check)(field, v, record),
        }
    }
}

impl std::fmt::Debug for Rule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}

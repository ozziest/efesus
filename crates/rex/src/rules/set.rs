use serde_json::{Map, Value};

use super::Rule;
use crate::record::Record;
use crate::schema::Column;

/// Rules per column. `.field(..)` on a column that already has rules appends to them, so sets
/// can be extended: `user_update().field(EMAIL, [email()])`.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    fields: Vec<(Column, Vec<Rule>)>,
}

impl Rules {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn field(mut self, column: Column, rules: impl IntoIterator<Item = Rule>) -> Self {
        let rules: Vec<Rule> = rules.into_iter().collect();
        match self.fields.iter_mut().find(|(c, _)| *c == column) {
            Some((_, existing)) => existing.extend(rules),
            None => self.fields.push((column, rules)),
        }
        self
    }

    /// The columns that have rules, for build-time checks.
    pub fn columns(&self) -> impl Iterator<Item = Column> + '_ {
        self.fields.iter().map(|(c, _)| *c)
    }

    /// `email: required, email, max(255)` lines, for `--explain`.
    pub fn describe(&self) -> Vec<String> {
        self.fields
            .iter()
            .map(|(c, rules)| {
                format!("{}: {}", c.name, rules.iter().map(Rule::name).collect::<Vec<_>>().join(", "))
            })
            .collect()
    }

    /// Runs every rule of every field. Returns `{ field: [messages] }` for failures.
    pub fn check(&self, record: &Record) -> Map<String, Value> {
        let mut errors = Map::new();
        for (column, rules) in &self.fields {
            let messages: Vec<Value> = rules
                .iter()
                .filter_map(|rule| rule.run(column.name, record.get(*column), record).err())
                .map(Value::from)
                .collect();
            if !messages.is_empty() {
                errors.insert(column.name.to_string(), Value::Array(messages));
            }
        }
        errors
    }
}

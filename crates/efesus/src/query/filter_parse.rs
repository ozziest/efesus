//! `q` JSON → `Filter`. Syntax as in Axe API, with one deliberate change:
//! AND and OR may not be mixed at one level.
//!
//! - Object: each key is a condition, joined by AND (`$or.` prefix: OR).
//! - Array: each element is a group in parentheses; a group's first key prefix joins it to the
//!   one before.
//! - Key: `[$or.|$and.]<field>[.$op]`, field `column` or `relation.column`.

use serde_json::Value;

use super::filter::{Connector, Filter, FilterCond, FilterField, FilterValue};
use super::{Filters, Op};
use crate::error::{ApiError, Halt};
use crate::schema::{Column, ColumnType, Table};
use crate::value::{SqlValue, to_typed};

/// Nesting depth and size limits: a filter is a user input, so it must stay cheap to parse and
/// to run.
pub(crate) const MAX_DEPTH: usize = 6;
pub(crate) const MAX_CONDITIONS: usize = 40;
pub(crate) const MAX_IN_VALUES: usize = 100;

/// Parses `?q=` against the allowed `filters` of `table`.
pub(crate) fn parse_filter(raw: &str, table: &Table, filters: &Filters) -> Result<Filter, Halt> {
    let json: Value = serde_json::from_str(raw).map_err(|_| bad(format!("Unacceptable query string: {raw}")))?;
    let mut parser = Parser { table, filters, conditions: 0 };
    let (_, filter) = parser.node(&json, 1)?;
    Ok(filter)
}

struct Parser<'a> {
    table: &'a Table,
    filters: &'a Filters,
    conditions: usize,
}

impl Parser<'_> {
    /// A node and the prefix of its first key (which joins it to the node before it).
    fn node(&mut self, json: &Value, depth: usize) -> Result<(Option<Connector>, Filter), Halt> {
        if depth > MAX_DEPTH {
            return Err(bad(format!("The filter is nested too deeply (more than {MAX_DEPTH} levels).")));
        }
        let mut items: Vec<(Option<Connector>, Filter)> = Vec::new();
        match json {
            Value::Object(map) => {
                for (key, value) in map {
                    let (prefix, rest) = split_prefix(key);
                    items.push((prefix, Filter::Cond(Box::new(self.cond(rest, value)?))));
                }
            }
            Value::Array(list) => {
                for element in list {
                    items.push(self.node(element, depth + 1)?);
                }
            }
            _ => return Err(bad("The filter must be a JSON object or array.".to_string())),
        }
        let first = items.first().and_then(|(prefix, _)| *prefix);
        let connector = connector_of(&items)?;
        let mut filters: Vec<Filter> = items.into_iter().map(|(_, f)| f).collect();
        let filter = match (filters.len(), json) {
            (0, _) => return Err(bad("A filter group is empty.".to_string())),
            (1, Value::Object(_)) => filters.remove(0),
            _ => Filter::Group(connector, filters),
        };
        Ok((first, filter))
    }

    fn cond(&mut self, key: &str, value: &Value) -> Result<FilterCond, Halt> {
        self.conditions += 1;
        if self.conditions > MAX_CONDITIONS {
            return Err(bad(format!("The filter has too many conditions (more than {MAX_CONDITIONS}).")));
        }
        let (name, suffix) = match key.rsplit_once(".$") {
            Some((name, op)) => (name, Some(op)),
            None => (key, None),
        };
        check_name(key, name)?;
        let mut op = match suffix {
            None => Op::Eq,
            Some(s) => {
                Op::from_suffix(&format!("${s}")).ok_or_else(|| bad(format!("Unknown filter operator: ${s}")))?
            }
        };
        if value.is_null() {
            op = match op {
                Op::Eq => Op::Null,
                Op::NotEq => Op::NotNull,
                _ => return Err(bad(format!("null is only allowed with = and $not: {key}"))),
            };
        }
        let (field, allowed) = self.field(name)?;
        if !allowed.contains(&op) {
            let list = allowed.iter().map(Op::label).collect::<Vec<_>>().join(", ");
            return Err(bad(format!("The filter `{} {}` is not allowed. Allowed on {name}: {list}", name, op.label())));
        }
        let column = field.column();
        let value_of = |v: &Value| typed(column, name, v);
        let converted = match op {
            Op::Null | Op::NotNull => FilterValue::None,
            Op::In | Op::NotIn => {
                let list = value.as_array().ok_or_else(|| bad(format!("{key} needs an array of values.")))?;
                if list.is_empty() || list.len() > MAX_IN_VALUES {
                    return Err(bad(format!("{key} needs 1 to {MAX_IN_VALUES} values.")));
                }
                FilterValue::Many(list.iter().map(value_of).collect::<Result<_, _>>()?)
            }
            Op::Between | Op::NotBetween => match value.as_array().map(Vec::as_slice) {
                Some([a, b]) => FilterValue::Two(value_of(a)?, value_of(b)?),
                _ => return Err(bad(format!("{key} needs exactly two values: [from, to]."))),
            },
            op if op.is_like() => {
                let text = value.as_str().ok_or_else(|| bad(format!("{key} needs a text value.")))?;
                FilterValue::One(SqlValue::from(text.replace('*', "%")))
            }
            _ => FilterValue::One(value_of(value)?),
        };
        Ok(FilterCond { field, op, value: converted, shown: value.to_string() })
    }

    /// The allowed field for `name` (`age` or `role.title`) and its operators.
    fn field(&self, name: &str) -> Result<(FilterField, Vec<Op>), Halt> {
        let not_allowed = || bad(format!("Filtering on `{name}` is not allowed on this endpoint."));
        match name.split_once('.') {
            None => {
                if self.table.find(name).is_none() {
                    return Err(bad(format!("Undefined column names: {name}")));
                }
                let (column, ops) =
                    self.filters.columns.iter().find(|(c, _)| c.name == name).ok_or_else(not_allowed)?;
                Ok((FilterField::Column(*column), ops.clone()))
            }
            Some((relation, column)) => {
                let (r, c, ops) = self
                    .filters
                    .related
                    .iter()
                    .find(|(r, c, _)| r.name == relation && c.name == column)
                    .ok_or_else(not_allowed)?;
                Ok((FilterField::Related(*r, *c), ops.clone()))
            }
        }
    }
}

/// `$or.name` → (Or, "name"); `$and.name` → (And, "name"); `name` → (None, "name").
fn split_prefix(key: &str) -> (Option<Connector>, &str) {
    if let Some(rest) = key.strip_prefix("$or.") {
        (Some(Connector::Or), rest)
    } else if let Some(rest) = key.strip_prefix("$and.") {
        (Some(Connector::And), rest)
    } else {
        (None, key)
    }
}

/// The one connector of a level. Every item after the first joins with its own prefix (no
/// prefix = AND); they must all agree. `{"a":1,"$or.b":2,"c":3}` is refused: people read it as
/// `(a OR b) AND c`, SQL runs `a OR (b AND c)`.
fn connector_of(items: &[(Option<Connector>, Filter)]) -> Result<Connector, Halt> {
    let mut joins = items.iter().skip(1).map(|(prefix, _)| prefix.unwrap_or(Connector::And));
    let Some(first) = joins.next() else { return Ok(Connector::And) };
    if joins.all(|c| c == first) {
        Ok(first)
    } else {
        Err(bad(
            "Ambiguous filter: AND and OR are mixed at the same level. Group conditions with arrays, e.g. [{\"a\":1},[{\"$or.b\":2},{\"c\":3}]]"
                .to_string(),
        ))
    }
}

/// Field names: letters, digits, `_` and at most one `.` (for a relation), never at the edges.
fn check_name(key: &str, name: &str) -> Result<(), Halt> {
    let chars_ok = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
    if !chars_ok {
        return Err(bad(format!("Unacceptable field name: {key}")));
    }
    if name.starts_with('.') || name.ends_with('.') || name.matches('.').count() > 1 {
        return Err(bad(format!("You have to define the column specifically: {key}")));
    }
    Ok(())
}

/// The client's value converted to the column type. Numbers for integer columns may come as
/// JSON numbers only (`"18"` is not 18), like every other body or filter value.
fn typed(column: Column, name: &str, value: &Value) -> Result<SqlValue, Halt> {
    if column.ty == ColumnType::Blob {
        return Err(bad(format!("Filtering on binary column {name} is not supported.")));
    }
    to_typed(column, value).map_err(|e| bad(format!("Invalid filter value for {name}: {}", e.message())))
}

fn bad(message: String) -> Halt {
    ApiError::bad_request(message).into()
}

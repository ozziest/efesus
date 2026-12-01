//! Built-in rules. Messages follow validatorjs (English).

use serde_json::Value;

use super::Rule;
use crate::record::Record;

/// The value must be present, not `null`, not an empty string and not an empty array.
pub fn required() -> Rule {
    Rule::new("required", |field, value, _| {
        let empty = match value {
            Value::Null => true,
            Value::String(s) => s.trim().is_empty(),
            Value::Array(a) => a.is_empty(),
            _ => false,
        };
        if empty { Err(format!("The {field} field is required.")) } else { Ok(()) }
    })
    .on_missing()
}

pub fn string() -> Rule {
    Rule::new("string", |field, value, _| {
        if value.is_string() { Ok(()) } else { Err(format!("The {field} must be a string.")) }
    })
}

pub fn integer() -> Rule {
    Rule::new("integer", |field, value, _| {
        if value.is_i64() || value.is_u64() { Ok(()) } else { Err(format!("The {field} must be an integer.")) }
    })
}

pub fn numeric() -> Rule {
    Rule::new("numeric", |field, value, _| {
        if value.is_number() { Ok(()) } else { Err(format!("The {field} must be a number.")) }
    })
}

pub fn boolean() -> Rule {
    Rule::new("boolean", |field, value, _| {
        if value.is_boolean() { Ok(()) } else { Err(format!("The {field} field must be true or false.")) }
    })
}

/// A simple address check: one `@`, a non-empty local part, a dotted domain, no spaces.
pub fn email() -> Rule {
    Rule::new("email", |field, value, _| {
        let valid = value.as_str().is_some_and(|s| {
            let mut parts = s.split('@');
            match (parts.next(), parts.next(), parts.next()) {
                (Some(local), Some(domain), None) => {
                    !local.is_empty()
                        && !s.contains(char::is_whitespace)
                        && domain.split('.').count() >= 2
                        && domain.split('.').all(|label| !label.is_empty())
                }
                _ => false,
            }
        });
        if valid { Ok(()) } else { Err(format!("The {field} format is invalid.")) }
    })
}

/// Strings: at least `n` characters. Numbers: at least `n`. Arrays: at least `n` items.
pub fn min(n: i64) -> Rule {
    Rule::new(format!("min({n})"), move |field, value, _| match size(value) {
        Some(Size::Chars(len)) if (len as i128) < n as i128 => Err(format!("The {field} must be at least {n} characters.")),
        Some(Size::Number(v)) if v < n as f64 => Err(format!("The {field} must be at least {n}.")),
        Some(Size::Items(len)) if (len as i128) < n as i128 => Err(format!("The {field} must have at least {n} items.")),
        _ => Ok(()),
    })
}

/// Strings: at most `n` characters. Numbers: at most `n`. Arrays: at most `n` items.
pub fn max(n: i64) -> Rule {
    Rule::new(format!("max({n})"), move |field, value, _| match size(value) {
        Some(Size::Chars(len)) if (len as i128) > n as i128 => {
            Err(format!("The {field} may not be greater than {n} characters."))
        }
        Some(Size::Number(v)) if v > n as f64 => Err(format!("The {field} may not be greater than {n}.")),
        Some(Size::Items(len)) if (len as i128) > n as i128 => Err(format!("The {field} may not have more than {n} items.")),
        _ => Ok(()),
    })
}

/// `min(low)` and `max(high)` together, with one message.
pub fn between(low: i64, high: i64) -> Rule {
    Rule::new(format!("between({low}, {high})"), move |field, value, _| {
        let inside = match size(value) {
            Some(Size::Chars(len)) | Some(Size::Items(len)) => (low as i128..=high as i128).contains(&(len as i128)),
            Some(Size::Number(v)) => v >= low as f64 && v <= high as f64,
            None => true,
        };
        if inside { Ok(()) } else { Err(format!("The {field} field must be between {low} and {high}.")) }
    })
}

/// The value must equal one of `allowed`: `in_list(["admin", "user"])`.
pub fn in_list<V: Into<Value>>(allowed: impl IntoIterator<Item = V>) -> Rule {
    let allowed: Vec<Value> = allowed.into_iter().map(Into::into).collect();
    let name = format!("in_list({})", allowed.iter().map(Value::to_string).collect::<Vec<_>>().join(", "));
    Rule::new(name, move |field, value, _| {
        if allowed.contains(value) { Ok(()) } else { Err(format!("The selected {field} is invalid.")) }
    })
}

/// A project-specific rule: `custom("slug", |value, _record| ...)`. Return `Err(message)`.
pub fn custom(
    name: &'static str,
    check: impl Fn(&Value, &Record) -> Result<(), String> + Send + Sync + 'static,
) -> Rule {
    Rule::new(name, move |_, value, record| check(value, record))
}

enum Size {
    Chars(usize),
    Number(f64),
    Items(usize),
}

fn size(value: &Value) -> Option<Size> {
    match value {
        Value::String(s) => Some(Size::Chars(s.chars().count())),
        Value::Number(n) => n.as_f64().map(Size::Number),
        Value::Array(a) => Some(Size::Items(a.len())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Rules;
    use crate::schema::{Column, ColumnType};
    use serde_json::json;

    const NAME: Column = Column::new("users", "name", ColumnType::Text);
    const EMAIL: Column = Column::new("users", "email", ColumnType::Text);
    const AGE: Column = Column::new("users", "age", ColumnType::Integer);

    fn errors(rules: &Rules, record: Record) -> Value {
        Value::Object(rules.check(&record))
    }

    #[test]
    fn collects_all_errors() {
        let rules = Rules::new()
            .field(NAME, [required(), min(3)])
            .field(EMAIL, [required(), email()])
            .field(AGE, [integer(), between(18, 99)]);
        let got = errors(&rules, Record::new().with(NAME, "Al").with(EMAIL, "nope").with(AGE, 12));
        assert_eq!(
            got,
            json!({
                "name": ["The name must be at least 3 characters."],
                "email": ["The email format is invalid."],
                "age": ["The age field must be between 18 and 99."],
            })
        );
    }

    #[test]
    fn optional_fields_skip_rules() {
        let rules = Rules::new().field(AGE, [integer(), min(18)]).field(NAME, [required()]);
        assert_eq!(errors(&rules, Record::new().with(NAME, "Ada")), json!({}));
        assert_eq!(errors(&rules, Record::new()), json!({ "name": ["The name field is required."] }));
        assert_eq!(errors(&rules, Record::new().with(NAME, "  ")), json!({ "name": ["The name field is required."] }));
    }

    #[test]
    fn emails() {
        let rules = Rules::new().field(EMAIL, [email()]);
        for good in ["a@b.co", "first.last+tag@sub.example.org"] {
            assert_eq!(errors(&rules, Record::new().with(EMAIL, good)), json!({}), "{good}");
        }
        for bad in ["a@b", "@b.co", "a@@b.co", "a b@c.co", "a@b..co"] {
            assert_ne!(errors(&rules, Record::new().with(EMAIL, bad)), json!({}), "{bad}");
        }
    }

    #[test]
    fn in_list_and_custom() {
        let rules = Rules::new()
            .field(NAME, [in_list(["admin", "user"])])
            .field(EMAIL, [custom("lowercase", |v, _| {
                if v.as_str().is_some_and(|s| s == s.to_lowercase()) { Ok(()) } else { Err("The email must be lowercase.".into()) }
            })]);
        let got = errors(&rules, Record::new().with(NAME, "root").with(EMAIL, "A@b.co"));
        assert_eq!(got, json!({ "name": ["The selected name is invalid."], "email": ["The email must be lowercase."] }));
        assert_eq!(rules.describe(), vec!["name: in_list(\"admin\", \"user\")", "email: lowercase"]);
    }
}

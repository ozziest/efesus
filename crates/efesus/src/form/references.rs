use sea_query::{Expr, ExprTrait, Func, Query};
use serde_json::{Map, Value};

use crate::db::Db;
use crate::error::{ApiError, Halt};
use crate::i18n::Message;
use crate::record::Record;
use crate::schema::Relation;
use crate::value::to_typed;

/// `check_references`: for each `has_one` relation whose foreign key is set (not null) in the
/// form, the row it points at must exist. Missing ones are reported together:
/// `400 { "errors": { "user_id": ["Invalid value: user_id = 404"] } }`.
///
/// The queries run one after another (a transaction is one connection). Only schema
/// identifiers become SQL; the value is a bound parameter of the remote column's type.
pub async fn check_references(db: &Db, relations: &[Relation], form: &Record, language: &str) -> Result<(), Halt> {
    let mut errors = Map::new();
    for relation in relations {
        let Some(value) = form.get(relation.local).filter(|v| !v.is_null()) else { continue };
        let invalid = || {
            Message::new("reference").with("field", relation.local.name).with("value", display(value)).render(language)
        };
        // The form was type-checked against the local column; a value the remote column type
        // cannot hold cannot exist there either.
        let found = match to_typed(relation.remote, value) {
            Ok(typed) => {
                let remote = relation.remote;
                let mut stmt = Query::select();
                stmt.expr(Func::count(Expr::val(1)))
                    .from(remote.table)
                    .and_where(Expr::col((remote.table, remote.name)).eq(typed));
                db.fetch_count(&stmt).await? > 0
            }
            Err(_) => false,
        };
        if !found {
            errors.insert(relation.local.name.to_string(), Value::Array(vec![Value::from(invalid())]));
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(ApiError::validation(errors).into()) }
}

fn display(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

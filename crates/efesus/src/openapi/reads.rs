//! paginate, list_all and show.

use serde_json::{Value, json};

use super::operation::Op;
use super::params::{self, Pages};
use super::registry::Components;
use super::responses::{Errors, json_body};
use super::schema;
use crate::endpoints::{ListAll, Paginate, Show};
use crate::query::{FIXED_PER_PAGE, Order, QueryRules};

pub(crate) fn paginate<S>(op: &mut Op<'_>, components: &mut Components, errors: &Errors, e: &Paginate<S>, row: Value) {
    let pages = match e.per_page {
        Some(per_page) => Pages::Choice(per_page),
        None => Pages::Fixed(FIXED_PER_PAGE),
    };
    common(op, components, errors, &e.query, pages, true);
    let pagination = components.add("Pagination", schema::pagination());
    let page = json!({
        "type": "object",
        "properties": { "data": { "type": "array", "items": row }, "pagination": pagination },
        "required": ["data", "pagination"],
    });
    op.respond("200", json_body("A page of rows.", page));
}

pub(crate) fn list_all<S>(op: &mut Op<'_>, components: &mut Components, errors: &Errors, e: &ListAll<S>, row: Value) {
    common(op, components, errors, &e.query, Pages::None, true);
    op.line("Every row: no page and no row limit.");
    op.respond("200", json_body("Every row.", json!({ "type": "array", "items": row })));
}

pub(crate) fn show<S>(op: &mut Op<'_>, components: &mut Components, errors: &Errors, e: &Show<S>, row: Value) {
    common(op, components, errors, &e.query, Pages::None, false);
    op.respond("200", json_body("The item.", row));
    op.not_found(errors);
}

/// `lists`: the endpoint returns many rows, in an order.
fn common(
    op: &mut Op<'_>,
    components: &mut Components,
    errors: &Errors,
    rules: &QueryRules,
    pages: Pages,
    lists: bool,
) {
    let params = params::query(components, &op.name, op.info.table, rules, pages);
    op.params(params);
    if lists {
        op.line(order_line(rules, op.info.table.primary_key.name));
    }
    if op.info.soft_delete.is_some() {
        let unless = if rules.with_trashed { " unless `trashed` is true" } else { "" };
        op.line(format!("Soft-deleted items are left out{unless}."));
    }
    op.respond("400", errors.error("A query or path parameter is not accepted (the message says which)."));
}

/// `Rows are ordered by -created_at, then id.`
fn order_line(rules: &QueryRules, pk: &str) -> String {
    let order: Vec<String> = rules
        .default_sort
        .iter()
        .map(|(c, o)| match o {
            Order::Asc => c.name.to_string(),
            Order::Desc => format!("-{}", c.name),
        })
        .collect();
    if order.is_empty() {
        format!("Rows are ordered by {pk} unless `sort` says otherwise.")
    } else {
        format!("Rows are ordered by {}, then {pk}, unless `sort` says otherwise.", order.join(", "))
    }
}

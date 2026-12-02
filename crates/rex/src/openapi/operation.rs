//! One route → one OpenAPI operation.

use serde_json::{Value, json};

use super::schema;
use crate::app::Route;
use crate::context::EndpointKind;
use crate::endpoints::EndpointDef;
use crate::form::Form;
use crate::query::{FieldsRule, QueryRules};
use crate::schema::Column;

pub(crate) fn operation<S: 'static>(route: &Route<S>) -> Value {
    let mut op = json!({
        "operationId": format!("{}.{}.{}", route.version, if route.resource.is_empty() { "-" } else { route.resource }, route.endpoint.kind().as_str()),
        "parameters": path_parameters(&route.path),
        "responses": {},
    });
    if !route.resource.is_empty() {
        op["tags"] = json!([route.resource]);
    }
    if let EndpointDef::Custom(custom) = &route.endpoint {
        op["summary"] = json!(format!("Custom endpoint ({})", custom.handler_name()));
        op["responses"]["default"] = json!({ "description": "Defined by the handler." });
        return op;
    }
    let Some(info) = &route.info else { return op };
    let hidden: Vec<Column> =
        route.endpoint.presenter().and_then(|p| p.view.as_ref()).map(|v| v.hidden.clone()).unwrap_or_default();
    let row = schema::row(info.table, &hidden);
    let responses = &mut op["responses"];
    responses["400"] = json!({ "description": "Bad request or validation errors", "content": json_content(json!({ "oneOf": [schema::error(), schema::errors()] })) });
    match &route.endpoint {
        EndpointDef::Insert(e) => {
            op["requestBody"] = body(&e.form, true);
            op["responses"]["201"] = json!({ "description": "Created", "content": json_content(row) });
        }
        EndpointDef::Update(e) => {
            op["requestBody"] = body(&e.form, true);
            op["responses"]["200"] = json!({ "description": "Updated", "content": json_content(row) });
            op["responses"]["404"] = not_found();
        }
        EndpointDef::Patch(e) => {
            op["requestBody"] = body(&e.form, false);
            op["responses"]["200"] = json!({ "description": "Updated", "content": json_content(row) });
            op["responses"]["404"] = not_found();
        }
        EndpointDef::Paginate(e) => {
            push_query(&mut op, &e.query, true, e.per_page.is_some());
            let page = json!({
                "type": "object",
                "properties": {
                    "data": { "type": "array", "items": row },
                    "pagination": { "type": "object", "properties": {
                        "total": { "type": "integer" }, "lastPage": { "type": "integer" }, "perPage": { "type": "integer" },
                        "currentPage": { "type": "integer" }, "from": { "type": "integer" }, "to": { "type": "integer" }
                    } }
                }
            });
            op["responses"]["200"] = json!({ "description": "A page", "content": json_content(page) });
        }
        EndpointDef::ListAll(e) => {
            push_query(&mut op, &e.query, false, false);
            op["responses"]["200"] = json!({ "description": "Every row", "content": json_content(json!({ "type": "array", "items": row })) });
        }
        EndpointDef::Show(e) => {
            push_query(&mut op, &e.query, false, false);
            op["responses"]["200"] = json!({ "description": "The row", "content": json_content(row) });
            op["responses"]["404"] = not_found();
        }
        EndpointDef::Delete(_) | EndpointDef::ForceDelete(_) => {
            op["responses"]["204"] = json!({ "description": "Deleted" });
            op["responses"]["404"] = not_found();
        }
        EndpointDef::Custom(_) => {}
    }
    if info.kind == EndpointKind::Insert && route.endpoint.has_parents() {
        op["responses"]["404"] = not_found();
    }
    op
}

fn json_content(schema: Value) -> Value {
    json!({ "application/json": { "schema": schema } })
}

fn not_found() -> Value {
    json!({ "description": "Not found", "content": json_content(schema::error()) })
}

/// Fillable columns; `required` comes from `required()` rules (not on patch, which merges).
fn body(form: &Form, with_required: bool) -> Value {
    let required: Vec<&str> = match (with_required, form.rules()) {
        (true, Some(rules)) => rules.required_columns().iter().map(|c| c.name).collect(),
        _ => Vec::new(),
    };
    let schema = schema::object(form.fillable_columns(), &required, false);
    json!({ "required": true, "content": {
        "application/json": { "schema": schema },
        "application/x-www-form-urlencoded": { "schema": schema },
    } })
}

/// `{user_id}` segments become required path parameters.
fn path_parameters(path: &str) -> Value {
    let params: Vec<Value> = path
        .split('/')
        .filter_map(|s| s.strip_prefix('{').and_then(|s| s.strip_suffix('}')))
        .map(|name| json!({ "name": name, "in": "path", "required": true, "schema": { "type": "string" } }))
        .collect();
    Value::Array(params)
}

/// Only the features the endpoint opened.
fn push_query(op: &mut Value, rules: &QueryRules, pages: bool, per_page: bool) {
    let mut add = |name: &str, description: String, schema: Value| {
        if let Some(list) = op["parameters"].as_array_mut() {
            list.push(
                json!({ "name": name, "in": "query", "required": false, "description": description, "schema": schema }),
            );
        }
    };
    if pages {
        add("page", "Page number, from 1.".into(), json!({ "type": "integer", "minimum": 1 }));
        if per_page {
            add("per_page", "Rows per page.".into(), json!({ "type": "integer" }));
        }
    }
    match &rules.fields {
        FieldsRule::List(list) => {
            add("fields", format!("Comma-separated, from: {}", names(list)), json!({ "type": "string" }))
        }
        FieldsRule::Any => add("fields", "Comma-separated column names.".into(), json!({ "type": "string" })),
        FieldsRule::Closed => {}
    }
    if !rules.sort_by.is_empty() {
        add(
            "sort",
            format!("Comma-separated, `-` for descending, from: {}", names(&rules.sort_by)),
            json!({ "type": "string" }),
        );
    }
    if let Some(filters) = &rules.filters {
        add("q", format!("JSON filter. Allowed: {}", filters.describe()), json!({ "type": "string" }));
    }
    if !rules.includes.is_empty() {
        let list = rules.includes.iter().map(|i| i.name()).collect::<Vec<_>>().join(", ");
        add("with", format!("Related rows, from: {list}"), json!({ "type": "string" }));
    }
    if rules.with_trashed {
        add("trashed", "true to include soft-deleted rows.".into(), json!({ "type": "boolean" }));
    }
}

fn names(columns: &[Column]) -> String {
    columns.iter().map(|c| c.name).collect::<Vec<_>>().join(", ")
}

//! What `DocumentedMiddleware`s add to an operation: security requirements and the responses
//! they may send instead of the endpoint's. Plain middleware functions add nothing (Efesus cannot
//! see inside them).

use serde_json::{Map, Value, json};

use super::responses::Errors;
use crate::documentation::{MiddlewareDocumentation, SecurityScheme};

/// Adds the documented middlewares of a route to its operation.
pub(crate) fn apply(op: &mut Value, docs: &[&MiddlewareDocumentation], errors: &Errors) {
    let requirements = security(docs);
    if !requirements.is_empty() {
        op["security"] = Value::Array(requirements);
    }
    for doc in docs {
        for response in &doc.responses {
            let status = response.status.to_string();
            if let Some(existing) = op["responses"].get_mut(&status) {
                let text = existing["description"].as_str().unwrap_or("").to_string();
                existing["description"] = Value::from(format!("{text} {}", response.description).trim().to_string());
                continue;
            }
            let mut value = errors.error(&response.description);
            for (name, description, schema) in &response.headers {
                value["headers"][name] = json!({ "description": description, "schema": schema });
            }
            op["responses"][status] = value;
        }
    }
}

/// Each middleware's schemes are alternatives (OR); every documented middleware applies (AND).
/// OpenAPI says it as a list of alternatives, so this is their product.
fn security(docs: &[&MiddlewareDocumentation]) -> Vec<Value> {
    let mut combinations: Vec<Map<String, Value>> = vec![Map::new()];
    for doc in docs.iter().filter(|d| !d.security.is_empty()) {
        let mut next = Vec::new();
        for combination in &combinations {
            for scheme in &doc.security {
                let mut with = combination.clone();
                with.insert(scheme.name.to_string(), json!([]));
                next.push(with);
            }
        }
        combinations = next;
    }
    combinations.into_iter().filter(|c| !c.is_empty()).map(Value::Object).collect()
}

/// Every scheme the documented middlewares use, once, in order of first use.
pub(crate) fn schemes<'a>(docs: impl IntoIterator<Item = &'a MiddlewareDocumentation>) -> Vec<SecurityScheme> {
    let mut out: Vec<SecurityScheme> = Vec::new();
    for doc in docs {
        for scheme in &doc.security {
            if !out.contains(scheme) {
                out.push(scheme.clone());
            }
        }
    }
    out
}

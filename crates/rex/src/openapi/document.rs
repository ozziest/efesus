use serde_json::{Map, Value, json};

use super::operation::operation;
use crate::app::Route;

/// The whole document: `base` (your `info`, `servers`, ...) with the generated `paths` on top.
pub(crate) fn document<S: 'static>(routes: &[Route<S>], base: Option<&Value>) -> Value {
    let mut paths: Map<String, Value> = Map::new();
    for route in routes {
        let entry = paths.entry(route.path.clone()).or_insert_with(|| json!({}));
        entry[route.method.as_str().to_ascii_lowercase()] = operation(route);
    }
    let mut doc = base.cloned().unwrap_or_else(|| json!({}));
    if !doc.is_object() {
        doc = json!({});
    }
    doc["openapi"] = json!("3.1.0");
    if doc.get("info").is_none() {
        doc["info"] = json!({ "title": "Rex API", "version": "0.0.0" });
    }
    doc["paths"] = Value::Object(paths);
    doc
}

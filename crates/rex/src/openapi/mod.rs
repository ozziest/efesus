//! OpenAPI 3.1 from the builders. No reflection: every endpoint already
//! knows its table, fillable columns, rules, query features and view. Generated once, at build.
//!
//! `App::openapi("/openapi.json")` serves it; nothing is served unless asked.

mod document;
mod operation;
mod schema;

pub(crate) use document::document;

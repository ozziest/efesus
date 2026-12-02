//! Project presets: ordinary functions that return pre-configured builders. Read the body to
//! know what a preset does; override any setting by calling the method again.

use efesus::Endpoint;
use efesus::prelude::*;

use crate::app::{Paginate, Resource};
use crate::middlewares;

// docs:start standard_list
/// The project's list endpoint: 10 per page by default, up to 100.
pub fn standard_list() -> Paginate {
    paginate().per_page(PerPage { default: 10, min: 1, max: 100 })
}
// docs:end standard_list

// docs:start transactional
/// Works on every endpoint type (`E: Endpoint`).
pub fn transactional<E: Endpoint>(endpoint: E) -> E {
    endpoint.transaction()
}
// docs:end transactional

/// A whole resource in one call: insert, list, show, update, patch and an admin-only delete, with
/// one form. Plain code: copy and change it when a table needs more.
pub fn crud(path: &'static str, table: &'static Table, form: Form) -> Resource {
    Resource::new(path, table)
        .add(insert().form(form.clone()))
        .add(standard_list())
        .add(show())
        .add(update().form(form.clone()))
        .add(patch().form(form))
        .add(delete().middleware(middlewares::admin()))
}

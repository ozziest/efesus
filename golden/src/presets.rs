//! Project presets: ordinary functions that return pre-configured builders. Read the body to
//! know what a preset does; override any setting by calling the method again.

use rex::Endpoint;
use rex::prelude::*;

use crate::app::Paginate;

/// The project's list endpoint: 10 per page by default, up to 100.
pub fn standard_list() -> Paginate {
    paginate().per_page(PerPage { default: 10, min: 1, max: 100 })
}

/// Works on every endpoint type (`E: Endpoint`).
pub fn transactional<E: Endpoint>(endpoint: E) -> E {
    endpoint.transaction()
}

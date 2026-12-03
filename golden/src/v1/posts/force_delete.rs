//! `DELETE /api/v1/posts/{id}/force`: removes the row for real, admins only.

use efesus::prelude::*;

use crate::app::ForceDelete;
use crate::middlewares;

pub fn endpoint() -> ForceDelete {
    force_delete().middleware(middlewares::admin())
}

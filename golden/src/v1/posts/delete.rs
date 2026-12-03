//! `DELETE /api/v1/posts/{id}`: a soft delete (the resource has `soft_delete`), admins only.

use efesus::prelude::*;

use crate::app::Delete;
use crate::middlewares;

pub fn endpoint() -> Delete {
    delete().middleware(middlewares::admin())
}

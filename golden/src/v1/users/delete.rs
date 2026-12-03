//! `DELETE /api/v1/users/{id}`: admins only, and never a user who still has posts.

use efesus::prelude::*;

use crate::app::Delete;
use crate::v1::hooks;
use crate::{middlewares, presets};

pub fn endpoint() -> Delete {
    presets::transactional(delete())
        .middleware(middlewares::admin())
        .before_delete_hook(hooks::users::refuse_if_user_has_posts)
}

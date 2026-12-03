//! `POST /api/v1/users`: sign up.

use efesus::prelude::*;

use crate::app::Insert;
use crate::schema::users::{CREATED_AT, UPDATED_AT};
use crate::v1::hooks;
use crate::{forms, middlewares, presets};

// docs:start users_insert
pub fn endpoint() -> Insert {
    presets::transactional(insert())
        .middleware(middlewares::signup_limit())
        .form(forms::new_user())
        .timestamps(CREATED_AT, UPDATED_AT)
        .before_insert_hook(hooks::users::normalize_email)
        .before_insert_hook(hooks::users::email_must_be_unique)
        .after_commit_event(hooks::users::send_welcome_email)
}
// docs:end users_insert

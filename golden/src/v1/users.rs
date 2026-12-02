//! `/api/v1/users`. The declaration says WHAT the API offers; business rules live in hooks.

use efesus::prelude::*;

use super::hooks;
use crate::app::Resource;
use crate::schema::users::{self, CREATED_AT, UPDATED_AT};
use crate::{forms, middlewares, presets, views};

// docs:start users_resource
pub fn resource() -> Resource {
    Resource::new("users", &users::TABLE)
        .add(
            presets::transactional(insert())
                .middleware(middlewares::signup_limit())
                .form(forms::new_user())
                .timestamps(CREATED_AT, UPDATED_AT)
                .before_insert_hook(hooks::users::normalize_email)
                .before_insert_hook(hooks::users::email_must_be_unique)
                .after_commit_event(hooks::users::send_welcome_email),
        )
        .add(presets::standard_list().view(views::public_user())) // lists do not show emails
        .add(show())
        .add(update().form(forms::user_update()).touch(UPDATED_AT))
        .add(patch().form(forms::user_update()).touch(UPDATED_AT)) // rules see the row + the sent fields
        .add(
            presets::transactional(delete())
                .middleware(middlewares::admin())
                .before_delete_hook(hooks::users::refuse_if_user_has_posts),
        )
}
// docs:end users_resource

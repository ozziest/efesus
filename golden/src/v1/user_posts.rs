//! `/api/v1/users/{user_id}/posts`: one user's posts. The same table as `/posts`, published a
//! second time under its author. Efesus checks the user exists, filters on `posts.user_id`, and
//! sets it on insert.

use efesus::prelude::*;

use super::hooks;
use crate::app::Resource;
use crate::forms;
use crate::schema::posts::{self, CREATED_AT, DELETED_AT, UPDATED_AT};
use crate::schema::users;

pub fn resource() -> Resource {
    Resource::new("posts", &posts::TABLE)
        .under(Parent::new("users", users::ID).param("user_id").link(posts::USER_ID))
        .soft_delete(DELETED_AT)
        .add(insert().form(forms::user_post()).timestamps(CREATED_AT, UPDATED_AT))
        .add(paginate().before_query_hook(hooks::posts::only_published))
}

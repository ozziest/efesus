//! `/api/v1/users/{user_id}/posts`: one user's posts. The same table as `/posts`, published a
//! second time under its author. Efesus checks the user exists, filters on `posts.user_id`, and
//! sets it on insert.

mod insert;
mod paginate;

use efesus::prelude::*;

use crate::app::Resource;
use crate::schema::posts::{self, DELETED_AT};
use crate::schema::users;

pub fn resource() -> Resource {
    Resource::new("posts", &posts::TABLE)
        .under(Parent::new("users", users::ID).param("user_id").link(posts::USER_ID))
        .soft_delete(DELETED_AT)
        .add(insert::endpoint()) // POST /users/{user_id}/posts
        .add(paginate::endpoint()) // GET  /users/{user_id}/posts
}

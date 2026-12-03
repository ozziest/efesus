//! `/api/v1/users`. This file is the table of contents: one line per endpoint. Each endpoint lives
//! in its own file. The declarations say WHAT the API offers; business rules live in hooks.

mod delete;
mod insert;
mod paginate;
mod patch;
mod show;
mod update;

use crate::app::Resource;
use crate::schema::users;

// docs:start users_resource
pub fn resource() -> Resource {
    Resource::new("users", &users::TABLE)
        .add(insert::endpoint()) // POST   /users
        .add(paginate::endpoint()) // GET    /users
        .add(show::endpoint()) // GET    /users/{id}
        .add(update::endpoint()) // PUT    /users/{id}
        .add(patch::endpoint()) // PATCH  /users/{id}
        .add(delete::endpoint()) // DELETE /users/{id}
}
// docs:end users_resource

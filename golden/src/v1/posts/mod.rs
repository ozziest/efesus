//! `/api/v1/posts`. This file is the table of contents: the settings every endpoint shares, then
//! one line per endpoint. Each endpoint lives in its own file, named after its constructor.

mod delete;
mod force_delete;
mod insert;
mod paginate;
mod patch;
mod shared;
mod show;
mod update;

use crate::app::Resource;
use crate::schema::posts::{self, DELETED_AT};

pub fn resource() -> Resource {
    Resource::new("posts", &posts::TABLE)
        .soft_delete(DELETED_AT) // DELETE keeps the row; reads skip it
        .add(insert::endpoint()) // POST   /posts
        .add(paginate::endpoint()) // GET    /posts
        .add(show::endpoint()) // GET    /posts/{id}
        .add(update::endpoint()) // PUT    /posts/{id}
        .add(patch::endpoint()) // PATCH  /posts/{id}
        .add(delete::endpoint()) // DELETE /posts/{id}
        .add(force_delete::endpoint()) // DELETE /posts/{id}/force
}

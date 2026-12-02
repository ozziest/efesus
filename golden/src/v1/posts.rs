//! `/api/v1/posts`.

use rex::prelude::*;

use super::hooks;
use crate::app::Resource;
use crate::relations::POST_AUTHOR;
use crate::schema::posts::{self, CREATED_AT, DELETED_AT, UPDATED_AT};
use crate::{forms, middlewares, presets};

pub fn resource() -> Resource {
    Resource::new("posts", &posts::TABLE)
        .soft_delete(DELETED_AT) // DELETE keeps the row; reads skip it
        .add(
            insert()
                .form(forms::new_post())
                .check_references([POST_AUTHOR]) // the author must exist
                .timestamps(CREATED_AT, UPDATED_AT),
        )
        .add(
            presets::standard_list()
                .per_page(PerPage { default: 20, min: 1, max: 50 }) // overrides the preset
                .before_query_hook(hooks::posts::only_published),
        )
        .add(show().before_query_hook(hooks::posts::only_published_item))
        .add(update().form(forms::post_update()).touch(UPDATED_AT))
        .add(delete().middleware(middlewares::require_admin))
        .add(force_delete().middleware(middlewares::require_admin)) // DELETE /posts/{id}/force
}

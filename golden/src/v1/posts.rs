//! `/api/v1/posts`.

use rex::prelude::*;

use super::hooks;
use crate::app::Resource;
use crate::schema::posts::{self, CREATED_AT, UPDATED_AT};
use crate::{forms, middlewares, presets};

pub fn resource() -> Resource {
    Resource::new("posts", &posts::TABLE)
        .add(
            insert()
                .form(forms::new_post())
                .timestamps(CREATED_AT, UPDATED_AT)
                .before_insert_hook(hooks::posts::author_must_exist),
        )
        .add(
            presets::standard_list()
                .per_page(PerPage { default: 20, min: 1, max: 50 }) // overrides the preset
                .before_query_hook(hooks::posts::only_published),
        )
        .add(show().before_query_hook(hooks::posts::only_published_item))
        .add(update().form(forms::post_update()).touch(UPDATED_AT))
        .add(delete().middleware(middlewares::require_admin))
}
